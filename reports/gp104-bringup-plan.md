# GP104 (P104-100) live bring-up plan

Written 2026-12-01. Target: make `nvidia_rs.ko` drive a real GP104 (P104-100 8 GB, `10de:1b87`) far enough to run CUDA, then add driver-native GDDR5X tuning. This is step 0 of the Pascal mining-card unlock work. Everything runs on the dedicated test host the test host (the test host) inside disposable VFIO VMs. Never run it on geodd03.

Evidence labels follow AGENTS.md:
- `[O]` is observed original behaviour.
- `[A]`/`[D]` is static or emulated analysis.
- `[G]` is a guest VM run of `nvidia_rs.ko`.

## 1. Where we start

### Test host
- AMD FX-6300, ASRock 970M Pro3 (BIOS P1.60), kernel `7.0.0-44-generic`.
- IOMMU is on. The P104 is alone in IOMMU group 14 at `0000:01:00.0` and is bound to `vfio-pci` at boot (`/etc/modprobe.d/vfio-p104.conf`).
- The host is headless (`multi-user.target`).

### Run commands
```sh
# Stock baseline
python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver stock --cmd 'nvidia-smi -q'

# Replacement driver (the host userspace is 580.196.11, so pass the matching version string)
python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver rust \
    --modparams driver_version=580.196.11 --cmd 'nvidia-smi -L'

# Original-driver mmiotrace (safe here: only the VM is at risk)
python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver stock --smp 2 --ram-mb 6144 --timeout 520 \
    --pre-cmd 'export TRACE_TAG=<tag>; . /repo/target/gp104/trace_start.sh' \
    --cmd '<workload>; . /repo/target/gp104/trace_stop.sh'
```
One VM cycle takes about 30 s. After a `nvidia_rs.ko` run, a fresh VM brings the GPU back up under the stock driver `[O]`, with no host reboot.

### Facts from the stock baseline `[O]` (580.196.11)
- 8192 MiB VRAM, 83 MiB reserved.
- PCIe `LnkCap` Gen1 x4, set by the capability itself.
- Power limit 180 W (max 217 W).
- Max clocks: SM 1911 MHz, memory 5005 MHz.
- VBIOS `86.04.7A.00.19`, part number `1B87-100-A1`.
- BAR0 16 MiB, BAR1 256 MiB, BAR3 32 MiB.

### `nvidia_rs.ko` today `[G]`
| Note | Value | Meaning |
|---|---|---|
| `4c470001` | `0x1f` | GP104 profile found |
| `4c470003` | `0x87000` | SEC2 picked as the ACR falcon, but nothing is loaded |
| `4c470004` | `0xbadf1201` | FECS not running |
| stage 3 | — | Runtime activated on a GPU that was never initialised |

After that, `RM_ESC 0xd1` returns `-95` and nvidia-smi reports "No devices found". This matches the code reading of `boot_maxwell_pascal_pre_gsp` (`src/nvidia/kernel/adapter_start.rs`).

## 2. What the original driver does on GP104 `[O]`

Source: `target/gp104/mmiotrace-stock-init.txt`. It is a full mmiotrace of `insmod nvidia.ko` plus `nvidia-smi`. It contains 830,532 writes, 135,934 reads and no lost events. Most of the writes are BAR1/BAR3 and PRAMIN data uploads.

BAR0 order of first writes:
`PMC → PBUS → PMU → PFB/MMU (0x100cd4) → PRAMIN window → GR (FECS/GPCCS mailboxes at 6.92 s) → SEC2 (9.90 s)`

| Falcon | Load and start `[O]` | Reading |
|---|---|---|
| SEC2 (`0x87000`) | Reset (`0x873c0`). 42 DMEM words (`0x871c0/4`) of bootloader descriptor, 128 IMEM words (512 B) of HS bootloader (`0x87180/4`). `CPUCTL` start at 9.926 s, again at 11.172 s. | ACR HS runs on SEC2 and DMAs the rest from FB. Then it starts the LS SEC2 RTOS. |
| PMU (`0x10a000`) | 512 IMEM + 96 DMEM words. Halted twice (`0x12`), started at 9.978 s (`0x52`/`0x2`). | LS PMU, bootstrapped through ACR |
| FECS / GPCCS | Only `CPUCTL_ALIAS` (`0x130`) start at 11.291/11.294 s | LS images placed by ACR; RM only kicks them |
| Devinit | No large PMU/SEC2 devinit upload | The card is already POSTed by the host firmware; RM does not run devinit here |

Caveat: the trace comes from 580.196.11, not the parity reference 580.178.04. The register sequence should be identical across the 580 branch, but every derived constant still has to be checked against 580.178.04 (see §5).

## 3. Gap list: stub path compared with what GP104 needs

| # | Area | Today (`[A]` code reading) | Required | Reusable from GV100 |
|---|---|---|---|---|
| G1 | Arch dispatch | Pascal never enters `run_first_open_stages`; it uses a 4-step stub | Route GP104 through the staged `pre_init → init → load` pipeline (`src/nvidia/src/gpu/stage.rs`) with a GP10x HAL table | Stage framework, `StageOwner`, bring-up levels |
| G2 | FB size | `VideoRegion { last: 0x3_dfff_ffff }` hardcoded (`kernel/rmapi_node.rs`); `vram_cursor 0x3_fd00_0000` (`kernel/rmapi_engine.rs`) | Read `LOCAL_MEMORY_RANGE` (`0x100ce0`) and the FBP/LTC fuses; carve RM-reserved regions like the stock driver (83 MiB) | `kernel/vram.rs` placement logic |
| G3 | MMU / BAR1 / BAR2 | Pascal V2 PTE encodings exist (`legacy_hal`, `uvm/mmu_v2.rs`); live BAR setup is GV100-only | GP10x BAR1/BAR2 instance blocks, PDB, TLB invalidate (`0x100cb8/cbc`) | `bar1_bringup.rs`, `bar2_tables.rs`, `mmu_init.rs` (Volta MMU V2 is close to Pascal) |
| G4 | Firmware pack | Only `nvidia-rs/580.178.04/gv100.fw` | `gp104.fw`: ACR HS (load/unload) + BL, LS SEC2, LS PMU, FECS/GPCCS inst/data/sig, GR netlist. Extract from the 580.178.04 blob (`acr_bundle_offset 0x01143150` is known), using the `analysis/acr-580` / `firmware-candidates` method | `firmware_pack.rs`, `firmware_unpack.rs`, `tools/analyze_acr_bootstrap.py` |
| G5 | ACR on SEC2 | `acr_bootstrap_plan` returns a plan; nothing executes | WPR region in FB, LSF headers/LSB, HS BL DMEM descriptor (42 words `[O]`), IMEM load, start, poll mailbox, then LS PMU/FECS/GPCCS bootstrap | `acr_*`, `lsf_*`, `wpr_*`, `falcon_boot.rs`, `falcon_ls_start.rs` (GV100 ACR is SEC2-hosted too) |
| G6 | GR | FECS size read is done before FECS runs (`0xbadf1201`) | GP104 netlist (sw_ctx / sw_nonctx / bundle / method init), floorsweeping from fuses (GPC/TPC masks), golden context, ZBC; no Volta VEID/subcontexts | `gr_init`, `gr_load*`, `gr_golden`, `gr_zbc`, `gr_fecs_start` |
| G7 | FIFO | 8-byte runlist marker exists (`is_legacy_8b_runlist`); RAMFC/USERD/PBDMA for Pascal not validated | GP10x runlist entry/TSG format, PBDMA count from PTOP, RAMFC layout (`0xc06f` GPFIFO class), doorbell (no usermode `0xc361` on Pascal) | `fifo_*`, `channels.rs` |
| G8 | Interrupts | GV100 stall/nonstall trees | Pascal `PMC_INTR` tree, replayable fault buffer `0xb069` (already modelled) | `gv100_irq_service.rs` structure |
| G9 | UVM | `UvmGpuDescriptor::tesla_v100` for every GPU | Per-arch descriptor: sm_61, Pascal fault buffer, no ATS, page-size set | `uvm_interface_ffi.rs` |
| G10 | RM controls / identity | Product name and IDs OK; `RM_ESC 0xd1` gives `-95` | Return real GP104 info (SM count 15, FB 8 GB, PCIe gen) so NVML/CUDA accept the GPU | `rmapi/gpu.rs` |
| G11 | Clocks / perf | GV100-only (`gv100_p0_boost`, `hbm_clock`) | Phase 2 (§6) | Thermal-guard pattern |

## 4. Bring-up levels and pass criteria

Each level ends with a VM run plus an mmiotrace of `nvidia_rs.ko`. That trace is diffed block by block against the stock trace with `tools/analyze_mmiotrace.py`. Do not start the next level until the current one matches.

| Level | Content | Pass criterion |
|---|---|---|
| L1 | G1 dispatch + identity + PMC engine enable + PTOP engine table | Note trail reaches stage pre_init OK; PMC enable mask equals the stock first write (`0x200 = 0x40002020` `[O]`) |
| L2 | G2 + G3: FB size, PRAMIN, BAR1/BAR2 | VRAM 8192 MiB reported; BAR2 page-table walk readback OK; no PRI errors (`0xbadf…`) |
| L3 | G4 firmware pack + G5 ACR on SEC2 | SEC2 mailbox returns ACR success; WPR registers set; PMU, FECS and GPCCS report LS boot |
| L4 | G6 GR | FECS `DISCOVER_IMAGE_SIZE` returns a sane size; golden context saved; ZBC OK |
| L5 | G7 + G8 FIFO and interrupts | Copy-engine (`0xc1b5`) memset/memcpy through a channel; nonstall interrupt delivered |
| L6 | G9 + G10 | `nvidia-smi` lists the P104 with 8 GB; CUDA driver API PTX-JIT vector add (sm_61) gives correct results |
| L7 | Parity | CUDA parity subset + llama.cpp (CUDA 12.x, sm_61) digest matches the stock VM run |

## 5. REA tooling (resolved 2026-12-01)

- **Ghidra project.** The REA MCP server is not available in this workspace, so a local Ghidra 12.2 headless project stands in for it. It runs on a separate analysis host (`~/rea/proj/nv580`) over the public 580.178.04 `nv-kernel.o_binary`, sha256 `5269a23f…6f4b`, the same hash the repo records. Full auto-analysis takes 22 min.
- **Query tool.** `rea.sh <queries> [out]` (local Ghidra helper, not in the repository) runs `Rea.java` read-only on that project, about 12 s per batch. Commands: `decomp`, `asm`, `callees`, `callers`, `xrefs`, `find`, `strings`, `bytes`, `dwords`, `scalar`, `nvoc`, `nvocdump`, `nvocdiff`.
- **NVOC emulation.** `nvoc*` emulates NVOC funcTable/halspec init functions with Ghidra's emulator. Arguments are (obj, GpuHalspecOwner{+0x10 chip idx}, RmHalspecOwner{+0x10 RM variant}); RM variant index 2 is PF monolithic, as used for GV100. Chip indices: GP104 `0x1f`, GV100 `0x23`. These match `CHIPS` in `hardware/generated.rs`.
- **Emulator validated against existing repo REA:** `_nv006045rm` chip `0x23` gives `+0x198 = _nv057325rm`, the value cited in `src/nvidia/src/gpu/rom.rs`.
- **Cross-check sources:**
  - the 580.196.11 blob on the test host (`/usr/src/nvidia-580.196.11/nvidia/nv-kernel.o_binary`);
  - linux-firmware GP104 images (`/lib/firmware/nvidia/gp104/`, nouveau packaging, cross-check only).

## 5a. GV100 → GP104 HAL delta `[D]` (emulated NVOC tables)

Artifacts in `analysis/gp104-580/`:

| File | Content |
|---|---|
| `nvocdump-gv100.txt.gz`, `nvocdump-gp104.txt.gz` | Full slot tables of all 184 NVOC init functions |
| `nvocdiff-gv100-gp104.txt` | 1279 slot differences |
| `hal-delta-repo-functions.json` | Every repo-referenced GV100 RM function that GP104 replaces, with its slot and the repo files that implement it |

Results:
- 619 RM functions that the GV100 path implements are HAL-slotted.
- **478 (77%) are the same on GP104**; their code can be reused as is.
- **141 differ**. That is the porting worklist, grouped by owning object (init function):

| Init | Changed slots used by repo | Repo areas |
|---|---|---|
| `_nv005883rm` | 32 | GR: `gr_load_sequence`, `gr_golden`, `gr_bringup`, `gr_fecs_start`, `gr_init` |
| `_nv005899rm` / `_nv005898rm` / `_nv005900rm` / `_nv005866rm` | 25 | NVLink (absent on GP104; skip with a capability gate) |
| `_nv005971rm` / `_nv005970rm` | 13 | FIFO: `channel`, `preempt`, `engine_discovery`, `gv100_channel` |
| `_nv005945rm` / `_nv005947rm` / `_nv006035rm` / `_nv006032rm` / `_nv006025rm` | 18 | ACR/PMU/falcon: `acr_load`, `acr_unload`, `acr_inputs`, `pmu_ls_start` |
| `_nv005914rm` / `_nv005912rm` / `_nv005902rm` / `_nv006017rm` / `_nv005954rm` | 16 | MMU/placement/CE: `placement`, `replayable_faults`, `kernel_ce` |
| `_nv005953rm` | 4 | Bus: `bus_stage` |
| `_nv005896rm` / `_nv006001rm` | 5 | MC reset/interrupt routing |
| `_nv006018rm` | 3 | VBIOS/ROM firmware |
| others | 25 | NVDEC HS, stall routing, thermal, misc |

Example `[D]+[O]`: FB size comes from the same `_nv041679rm` on both chips (`_nv005925rm +0x108`). It decodes `0x100ce0` as `mag[9:4] << (scale[3:0] + 20)`, minus 1/16 when bit 30 (ECC) is set. The stock trace reads `0x100ce0 = 0x208` on the P104, which gives 8 GiB. So G2 is a removal of the hardcode, not new logic.

## 6. Phase 2: unlock work (after L6)

1. **GDDR5X timings.** Driver-owned FBPA broadcast writes to `0x9A0290..0x9A02A4` (CONFIG0–5, layout from `gp100-fbpa.txt`), applied only to fuse-active FBPs (`0x21C14`/`0x21D70`). They are re-applied right after every memory-clock or pstate change, which userspace tools cannot do race-free. Measure llama.cpp `tg128` against stock.
2. **Memory clock and GPC clock / power override.** VBIOS perf/power tables are overridden in RAM, with a thermal guard modelled on `gv100_p0_boost`. PL headroom: 180 W stock, 217 W VBIOS max, 225 W board (8-pin + slot).
3. **3D via PRIME offload.** There is no mining device-ID graphics block in this driver; it needs GR class `0xc197` working (L4).
4. **PCIe.** `LnkCap` is Gen1 x4 `[O]`. A Gen3 retrain is only worth trying if a strap override in XVE can raise the advertised speed. Low priority.

## 7. Next actions

1. Done: REA tooling (§5) and HAL delta (§5a).
2. Done 2026-12-01: `target/gp104/mmiotrace-stock-cuda.txt` (stock: `cuda_vadd_ptx`, sm_61, 15 SMs, 8109 MiB, 1M-element vadd PASS) is the `[O]` reference for L5–L6. Source: `target/gp104/cuda_vadd_ptx.c`.
3. L1–L2 implementation: REA the GP104-side functions of the `_nv005914rm`/`_nv005912rm`/`_nv005902rm`/`_nv006017rm`/`_nv005954rm` (MMU/placement) and `_nv005953rm` (bus) deltas, then wire GP104 into the staged pipeline.

## 8. Status log

### 2026-12-01: levels 1–5 pass in the VM, level 6 under analysis

Run: `tools/vm/gp104/run_level.sh <level>` on the test host, with `legacy_staged=1`. P104-100 at `0000:01:00.0`.

| Level | Result `[G]` | What made it work |
|---|---|---|
| prelude | OK | GP104 GPU constructor trace (`pf_constructor_metadata_gp104.rs`, emulated `_nv005722rm`+`_nv005825rm`; the same emulation reproduces GV100 381/381), GpuArch chip index `0x1f`, factory slot 31 |
| L1 MC | OK (`4d430001=0`) | — |
| devinit | OK (`44490004=0`, `0x2240c=2`, `0x100ce0=0x208`) | GP104 firmware pack (`tools/extract_gp104_firmware.py`, 53 records) loaded from L1; shared PMU HS boot loader `0x11432e0` |
| L2 timer | OK | — |
| L3 engine reset | OK | — |
| L4 BAR2 | OK, same notes as the V100 baseline (`42320005 50000056` is the known diagnostic) | GP104 placement: hidden BAR2 = Pascal replayable fault buffer `0x2a78` (`_nv039315rm`), comptag granularity `0x800/0x10000` (`_nv045238rm`) |
| L5 NVDEC HS | OK, not run (`4e440005=0`, stage `ffff0003`) | GP104 scrub predicate: `+cc0` is `_nv045386rm` (true only below 0xa00 MiB FB). `[O]` the stock driver makes no NVDEC access |
| L6 PFIFO | OK (`46490001=0x60000`), FIFO 0x2000-0x3000 and PBDMA writes match the stock mmiotrace except runlist buffer addresses (heap layout) | GP104 clock-gating tables (`tools/gen_gp104_clock_gating_tables.py`: GPU+740/748/750 = `_nv030421rm`/`_nv030726rm`/`_nv030518rm`), KernelFifo+1d0 `_nv027976rm` (`0x2258=0x30`) and +500 `_nv027656rm` (`0x2a0c\|=0x7fffffff`) |

Caveat: `nvocdump` misses some NVOC init functions, for example `_nv005936rm` (MemorySystem). Its halspec read pattern escaped the scan heuristic. Check the owning init with `nvoc <init> <chip>` directly before relying on `hal-delta-repo-functions.json`.

Tooling added 2026-12-02: `tools/vm/gp104/rust_trace.sh <level> <tag>` mmiotraces nvidia_rs in the VM. `tools/vm/gp104/mmio_diff.py <stock> <rust> <lo> <hi>` diffs BAR0 writes in a register range against `target/gp104/mmiotrace-stock-init.txt`. The remaining 0xbad reads at L6 (0x26e0, 0x26ec, 0x5a12c) come from the GV100 diagnostic readback list only.

### 2026-12-02: level 7 completes in the VM

- L7 GR InitLocked/StateLoad/StateUnload reaches stage `0x70000` with status 0. TPCs per GPC are read as 4,4,4,3 (15 SMs, as nvidia-smi reports).
  - GP104 netlist: `wpr_blob::gp104::NETLIST = 0x11484f8`, manager660 slot 3 (`_nv033300rm` → Graphics+12b8 `_nv032828rm`).
  - PROM selection admits GP104: `_nv006045rm +198` is `_nv057325rm` on both chips.
  - `kernel/chip.rs` gives GrIo/FifoIo the GP104 clock-gating tables.
- GR writes compared with stock (`mmio_diff.py 0x400000 0x420000`):
  - Every register both drivers write ends with the same value, except 0x404170, 0x404488/0x40448c (gr_golden), 0x418828 and 0x419cc0.
  - nvidia_rs alone writes 0x4188a4, 0x418990/0x418994, 0x419b54 and 0x419e20, which are GV100 GR HAL bodies.
  - Stock makes about 3.7k more GR accesses: the netlist bundle loads, the FECS/GPCCS boot and the golden context. This repo does those at levels 8-9.
- Next: work through the 32 GR HAL deltas (`hal-delta-repo-functions.json`, init `_nv005883rm`) against these divergences, then levels 8 (ACR on SEC2) and 9 (LS PMU/SEC2/FECS/GPCCS + golden context).
- Update: GP104 Graphics bodies implemented in `gr_load_sequence`:
  - +e80: mask `0xf000187f`.
  - +270: `TPC+430=0xc0000000`.
  - +bc8/+ef8: a single `TPC+64c=0x105`.
  - +d90: `TPC+69c`.
  - +ea8: four tile words.
  - Empty bodies: the features block and +1230.

  `gr_init::GP104` chip constants (GPU+420 `_nv030622rm` table, GraphicsManager/Lpwr initializers emulated). nvidia_rs no longer writes any GR register that stock does not write. The few final values still different (0x404170, 0x404488/0x40448c, 0x418828, 0x419cc0) are rewritten later by stock during the FECS boot and golden-context steps, which are levels 8-9 here.

### 2026-12-02: level 8 (ACR on SEC2) completes on the P104-100

`bringup=8` reaches stage `0x80000`:
- The HS ACR image (GP104 bundle 0x1143150) runs on SEC2 with mailbox 0.
- Region 1 reads set after the load (`41430032=1`).
- The unload on the PMU (bundles 0x11413c0/0x11410e8) returns 0 and clears it.

The work behind it:
- GP104 WPR composition: 4 clients. It is byte-identical to the region the stock driver wrote, except the version-specific PMU/SEC2 RTOS images and signatures. `tools/vm/gp104/trace_vram.py` reconstructs the stock framebuffer from the mmiotrace.
- `acr_load::hs_bundle` and `acr_unload::bundles` pick the loaded container's chip; GP104 has one image per bundle (0x23/0x18).
- `placement::WPR_REQUEST_GP104` (0xa0000). The PMU super surface is the same `_nv052177rm` body as GV100.
- The ACR level admits GP104 BOOT0.
- `compose_gv100_into` and `compose_gp104_into` are `#[inline(never)]` to keep the kernel's 1 KiB frame limit.

### 2026-12-02: level 9 in progress (PMU LS RTOS boots on the P104)

`bringup=9` now gets past every refusal:
- LSFM mask: GP104 path with the PMU as the only listed Falcon and `lsfm::GP104_CHIP`; result `504d0007=0`, every Falcon managed.
- Loader records come from `wpr_blob::loaders(pack)`.
- **PMU Load status 0, and the PMU RTOS INIT message arrives with status 0** (`504d0020=0`, `504d0025=0`).
- The graphics sub-level returns 0.

Open:
- The bootstrap request for SEC2 (and then FECS/GPCCS) through the PMU command queue fails with provider status 0x40 (`504d0037=0x80000040`) before any command is posted. nvidia_rs never reads the command-queue head 0x10a4a4.
- Stock, right after acking INIT (0x10a4cc=1 at 9.979 s), posts a series of PMU commands (0x10a4a4 = 1, 2, 3...). It also programs 0x10a534/0x10a53c/0x10a544/0x10a54c/0x10a57c before the Falcon bootstrap requests.

Next:
1. Add notes inside `pmu_fbq::execute_with_scratch` to find which `INVALID_STATE` branch fires. Candidates: the INIT message's command-memory window or the element count, which GP104's PMU RTOS reports differently.
2. Decode the stock commands from the reconstructed framebuffer: `trace_vram.py` events between 9.979 s and 10.012 s, command queue surface near 0x1fee48000.

### 2026-12-02: level 9 completes; the full staged first open runs on the P104-100

`bringup=9` reaches stage `0x90000` with every step done (`504d0004=0x1ff`):
- The PMU LS RTOS boots (INIT status 0).
- The ACR region request succeeds, and the PMU's bootstrap requests for SEC2, FECS and GPCCS return 0.
- OBJSEC2 Load succeeds and the golden-context sizes are read back.
- Graphics, SEC2/PMU unload and cleanup all return 0.

The last blocker was the PMU command queue: GP104 binds `_nv052160rm`, with command-queue heads at 0x10a4a0 + 4 n and tails at 0x10a4b0 + 4 n. GV100 binds `_nv052162rm` (0x10a800/0x10a820). `pmu_fbq::Transport::heads` now carries the chip's registers.

Upstream v0.2.0 is merged (Wave 7B Pascal runtime pieces).

Next: the runtime (`runtime_engines=1`), then nvidia-smi and the CUDA PTX vadd in the VM.

### 2026-12-02: runtime, cuInit and the first CUDA kernel pass on the P104-100

Commits `f9ae6c8`, `11ca7b6`, `37e5fc1`, `4e7cc0f`, `d049a4d`. Modparams: `legacy_staged=1 driver_version=580.196.11`, `runtime_engines=1`.

- Runtime hold: nvidia-smi lists the GPU. `cuInit` succeeds (ECC/NVLink/bus/FB/GR info, GP104 class list of 96 classes = stock).
- Pascal live engine mode: no GV100 CE scrubber, IRQ chain or BAR1 extension; internal USERD channels.
- Host `[O]`/`[A]`:
  - CCSR enable `|0x400` (`_nv040207rm`).
  - 8-byte runlist entries.
  - PTOP runlists: GR/LCE0/LCE1 → 0, LCE2 → 5, SEC2 → 3, LCE3 → 6.
  - `NV_PFIFO_BAR1_BASE` (0x2254) = `0x10000000 | BAR1 VA >> 12` of the USERD window.
- RAMFC on GP10x: FORMATS 0x9c = 0x100 (`_nv028000rm`, Pascal HAL slot) `[A]`. There is no Volta CONFIG bit 12, TARGET CE-valid, VEID or method buffer; HCE_CTRL 0x20 and CONFIG 0x100 match the stock trace `[O]`. Before this fix PBDMA0 stopped with PBENTRY (intr_0 bit 18) on the GR channel and libcuda spun on 0x20801702.
- **`cuda_vadd_ptx`: n=1048576, mismatches=0, PASS**, clean unload `[G]`.

Known differences still open:
- Stock RAMFC also writes 0x000 = 0x24 and 0x014 = 0x14 (GP_PUT/GP_GET slots); the source function is not yet found in REA. Ours writes 0.
- Global SM order slots 7+, client handle numbering, 0x1f0 bit 3, sliStatus.
- BAR1 identity covers 128 MiB.
- No VRAM scrubbing on Pascal.
- Replayable fault buffer (0x2a70..0x2a80) not programmed.

Follow-up the same day (commit `01de961`):
- Teardown: GP10x runlist 5 is LCE2. The GV100 rule that skips TSG preempt on runlists 1..=5 (video engines) left the CE channel loaded in PBDMA1, so the next process hung on stale GP_GET. Pascal now preempts every runlist except SEC2 (3), as stock does `[O]`.
- PERF_GET_CAPS = 0 and VIRTUAL_PSTATE_INFO (VPState 2, GPC2CLK 3467 MHz, MCLK 5005 MHz) as stock `[O]`.
- **`cuda_parity_suite` (sm_61 variant from `tools/vm/gp104/make_suite_sm61.py`): output identical to stock**, including every digest and attribute.
  - With `LD_LIBRARY_PATH=/usr/local/cuda-12.8/lib64` and NVRTC set to `compute_61`, the suite passes completely (**`passed:true`**) on both drivers, with identical output. It covers cuBLAS, cuBLASLt, cuFFT, cuRAND, NVRTC, graphs, IPC, VMM and UVM managed memory.
  - WMMA is skipped, since sm_61 does not have it.

- llama.cpp (ggml-org master `18264f8`, CUDA 12.6, sm_61; `tools/vm/gp104/llama_run.sh`), SmolLM2-135M Q4_K_M, greedy: **output identical to stock** (sha256 prefix `c95e5b2a34ccf290`).
  - Speed is held back by the boot clocks:

    | test | stock | nvidia_rs |
    |---|---|---|
    | pp512 | 13421 t/s | 3259 t/s |
    | tg128 | 188.2 t/s | 74.6 t/s |

  - See `reports/gp104-perf-rea/README.md`.

Next: Pascal perf/clk/volt state load through the PMU (`reports/gp104-perf-rea/`), then phase 2 (§6).

Testing note: `make modules` must run on the test host after each rsync. A module built on the dev box (another kernel) fails in the VM with "disagrees about version of symbol module_layout".

### 2026-12-02: the P104-100 leaves its boot clocks (perf-state replay)

Commit `4279a95` and the one after it. Details and tables: `reports/gp104-perf-rea/README.md`.

- `gpu::perf_profile` + `pmu_fbq::Transport::execute_raw` + `pmu_bringup::runtime_gp104_perf`: once the PMU runs, the 'PERF' record of gp104.fw is replayed. It holds RM's pre-PMU FB pad/VREF bank and clock/therm writes, the stock PMU command stream of the first open (#1–#56, #71–#101), and RM's GPU-Boost steps recorded under load `[O]`. Modparam `gp104_perf` (0 off, 1 on, 2 log every PMU reply).
- Built with `tools/vm/gp104/make_perf_profile.py target/gp104/pmu-stream.json <gp104.fw> <out> --pre-trace=target/gp104/mmiotrace-stock-cuda.txt --boost=target/gp104/pmu-stream-boost.json:105-128 --boost=target/gp104/pmu-stream-boost.json:314-321`, installed over `/usr/lib/firmware/nvidia-rs/580.178.04/gp104.fw` on the test host (the original pack is kept as `target/gp104/gp104.fw.orig`).
- All 119 PMU commands return status 0. MPLL 0x132000 = 0x98030001 and FBPA timings 0x9a0400 = 0x171f as stock; SM clock 1873 MHz, VID PWM 0x7a.
- `[G]`: D2D 286–288 GB/s (stock 277–287), FMA 6.46 TFLOPS, CUDA parity suite passed and identical to stock, llama.cpp output identical, tg128 197–202 t/s (stock 188–198.5), pp512 12757–12809 (stock 13045, −2 %), MUL_MAT 1–3 % faster than stock.
- Debug path that found the FB failure: `tools/vm/gp104/perf_bisect.sh <tag> <gp104_perf> --skip-cmds=...` (guest side `perf_check.sh`: PMU state and a PRAMIN read of VRAM before and after `perf_probe`).

Open:
- Governor done (next commit): thermal boost/cool steps and P8 when idle, see `reports/gp104-perf-rea/README.md`. Modparams `gp104_hot_c` (83), `gp104_idle_s` (10).
- The profile is a board recording. The REA-derived builders (VBIOS perf/clk/volt tables → BOARDOBJ payloads, SEQ script generation) replace it per AGENTS §1.
- pp512 remains ~2 % below stock with the same SM clock.

### 2026-12-03: opt-in overclock and power limit

`gp104_oc=1` replays stock's NVML overclock (power limit 217 W, GPC +100 MHz, memory +500 MHz,
`[O]` `mmiotrace-stock-oc2.txt`) as profile sections 5–9. P104-100 `[G]`: D2D 302 GB/s, SM
1974 MHz, llama pp512 13332 vs stock 13045, VRAM check clean. Details:
`reports/gp104-perf-rea/README.md`.
