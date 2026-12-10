# GP104 performance state: evidence and plan

## Result (2026-12-02, commit after `4279a95`)

nvidia_rs now replays the stock perf-state load (`gpu::perf_profile`, the 'PERF' record of
gp104.fw built by `tools/vm/gp104/make_perf_profile.py`) once the PMU runs. VFIO VM, P104-100:

| | stock 580.196.11 | nvidia_rs before | nvidia_rs now |
|---|---|---|---|
| D2D copy | 277–287 GB/s | 22 GB/s | **286–288 GB/s** |
| streaming kernel r+w | 273 GB/s | 22 GB/s | **271–273 GB/s** |
| FP32 FMA loop | 5.2–6.5 TFLOPS | 2.1 TFLOPS | **6.46 TFLOPS** |
| SM clock under load (`clk_probe`) | 1356–1400 MHz at start, 1880 MHz once boosted | ~550 MHz (from FMA) | **1873 MHz from the start** |
| random 4-byte loads | 2249 M/s | – | 2247 M/s |
| llama.cpp SmolLM2-135M Q4_K_M pp512 | 13045 ± 40 (13421 ± 399 earlier) | 3259 | 12757–12809 |
| llama.cpp tg128 | 188–198.5 t/s | 74.6 | **197–202 t/s** |
| test-backend-ops MUL_MAT (m=4096 k=14336) | 1.00 | – | 0.97–0.99 of stock time (n=512 and n=1) |
| CUDA parity suite (sm_61, math libs) | passed | passed | **passed, output identical** |
| llama.cpp greedy output | sha c95e5b2a34ccf290 | same | same |

How the profile is built `[O]`:
1. Commands #1–#56 and #71–#101 of the stock first-open stream (`pmu-stream.json`, from
   `mmiotrace-stock-cuda.txt`): BOARDOBJGRP loads of PERF/PMGR/LPWR/VOLT/THERM/CLK, then the
   perf changes and the two memory-clock switches (SEQ scripts at super-surface 0x206f60). Unit
   0x0a (ACR) and #57–#70 (GR/FECS start) are left out: nvidia_rs does those itself.
2. Before them, RM's own writes from its state load before the PMU boots: the FBIO pad / VREF
   per-pstate banks (0x9a08e0 / 0x9a065c select bank 0x10 and 0x20; 0x9006a0.., 0x984dxx..,
   0x9a070c, 0x9a0584) and 0x1371c8, 0x137c00, 0x137450, 0x206b8, 0x10ecc0. **Without the pad
   banks the switch to 5005 MHz trains GDDR5X with nvidia_rs's boot pad settings and VRAM reads
   back 0xffffffff** (found by bisecting the stream: #92 fine, #93 = SEQ to P0 kills the FB).
3. After them, RM's GPU-Boost steps recorded under sustained matmul load
   (`mmiotrace-stock-boost.txt`, `pmu-stream-boost.json` #105–#128 and #314–#321): CLK f0a lock,
   VOLT f05/f02 (881 → 1062.5 mV), CLK f0b (GPC2CLK 3234 → 3796 MHz), unit 0x11 f02 ×2, CLK f0a,
   PERF f0a. Stock raises clocks this way only while it sees load and drops to P8 when idle; the
   profile leaves the board at the highest step stock used (VID PWM 0x7a, GPC2CLK 3796000 kHz).

Runtime governor (`perf_profile::PerfGovernor`, 1 Hz tick in the runtime hold). The profile
carries four recorded perf steps as sections (stock `mmiotrace-stock-boost.txt` `[O]`):

| section | commands | what |
|---|---|---|
| 1 boost | #105–#128, #314–#321 | top GPU-Boost step: GPC2CLK 3796 MHz, 1062.5 mV |
| 2 cool | #306–#313 | GPC2CLK 3542 MHz, 950 mV |
| 3 P8 | #176–#188 | memory 405 MHz (SEQ), GPC2CLK 1215 MHz, boot FBPA timings |
| 4 P0 | #273–#285, #289–#302 | back to memory 5005 MHz with P0 timings; boost follows |

- Thermal: boost → cool at `gp104_hot_c` (default 83 °C, clamped 60–90), back at hot − 8.
  Sensor 0x20460 (bit 29 valid, °C in 16:8, nouveau `gp100_temp_get`); unreadable = hot.
- Idle: P8 after `gp104_idle_s` (default 10, 0 = never) consecutive samples with 0 % on PMU
  idle counter 1, whose mask is set to stock's GP104 busy mask 0x380001 (GR + copy engines);
  the first busy sample goes back to P0 and the thermal step. Wake costs one tick (≤ 1 s).
- `[G]`: idle → P8 (MPLL 0x98010002, VID 0x3b, 40 → 38 °C); load → P0 + boost in ~10 ms, then
  286 GB/s and SM 1886 MHz; CUDA suite identical to stock; llama pp512 12879, tg128 206.5.
- #286–#288 (CLK f0a, PMGR f02, THERM f02) are left out of P0: they belong to stock's state
  reload after a reopen, and PMGR f02 makes the transport fail when sent at runtime.

## Overclock and power limit (`gp104_oc=1`, 2026-12-03)

Stock under NVML in the VM (`tools/vm/gp104/oc_set.c`, `oc_trace.sh`, trace
`target/gp104/mmiotrace-stock-oc2.txt`, split `pmu-stream-oc2.json`) `[O]`:
`nvmlDeviceSetPowerManagementLimit(217000)`, `SetGpcClkVfOffset(+100)`, `SetMemClkVfOffset(+500)`.
- Power limit: one PMGR BOARDOBJGRP set (#105, unit 0x18). The policy payload at
  super-surface 0x1c158: min 90000, max 217000, rated 180000, limits at 0x1c170/74/7c.
- GPC offset: CLK/PERF BOARDOBJGRP sets plus a perf change (#106–#126). Memory offset: same plus
  a SEQ switch to MCLK 5255 MHz (#127–#149). Top boost step becomes GPC2CLK 3974 MHz
  (SM 1987) at 1062.5 mV.
- Editing the clock in the boost request alone does nothing (`--gpc2clk`): the PMU clamps to
  the VF curve. The offsets live in the CLK boardobj tables.
- Stock right after the offset: D2D 282 GB/s. After a P8 → P0 cycle: 302.8 GB/s. The
  direct switch keeps the 5005 MHz training; the SEQ switch from P8 retrains.

Profile sections 5–9 (tune, OC boost, OC cool, OC P8, OC P0) from `pmu-stream-oc2.json`:

| section | commands |
|---|---|
| 5 tune | #105–#149 |
| 6 OC boost | #150–#173, #279–#286 |
| 7 OC cool | #158–#165 (GPC2CLK 3898 MHz at 1012.5 mV) |
| 8 OC P8 | #197–#209 |
| 9 OC P0 | #247–#262 without #248–#249 (unit 3 func 5 returns 0x56 at runtime) |

With `gp104_oc=1` the driver runs, after the load: tune, OC P8, OC P0, OC boost; the governor
then uses sections 6–9. `[G]`, P104-100 VM:

| | stock | nvidia_rs default | nvidia_rs `gp104_oc=1` |
|---|---|---|---|
| D2D | 277–287 GB/s | 286–288 | **301–302** |
| kernel r+w | 273 | 271 | **285** |
| SM clock | 1880 boosted | 1886 | **1974** |
| FMA | 5.2–6.5 TFLOPS | 6.5 | **6.8–6.9** |
| random loads | 2249 M/s | 2247 | **2371** |
| llama pp512 | 13045 | 12879 | **13332** |
| llama tg128 | 188–198.5 | 191–206 | 195.7 (run-to-run spread ±8) |

VRAM pattern check (`perf_probe` `vram_errors`) 0 in every run, through a P8 cycle; llama
greedy output identical (sha c95e5b2a34ccf290). Default stays `gp104_oc=0`.

Build command (installed on the test host as gp104.fw, sha256 8828bd9f…):
```
O=target/gp104/pmu-stream-oc2.json; B=target/gp104/pmu-stream-boost.json
python3 tools/vm/gp104/make_perf_profile.py target/gp104/pmu-stream.json target/gp104/gp104.fw.orig out.fw \
  --pre-trace=target/gp104/mmiotrace-stock-cuda.txt --boost=$B:105-128 --boost=$B:314-321 \
  --cool=$B:306-313 --down=$B:176-188 --up=$B:273-285 --up=$B:289-302 --tune=$O:105-149 \
  --oc-boost=$O:150-173 --oc-boost=$O:279-286 --oc-cool=$O:158-165 --oc-down=$O:197-209 \
  --oc-up=$O:247-262 --skip-cmds=248,249
```
Bandwidth-bound check (Llama-3.2-3B-Instruct Q4_K_M, 1.87 GiB, `tools/vm/gp104/bench3b.sh`) `[G]`:
default pp512 1327.97 ± 2.45, tg128 67.11 ± 0.02; `gp104_oc=1` pp512 1382.89 ± 4.18 (+4.1 %),
tg128 69.62 ± 0.01 (+3.7 % for +5.2 % D2D and +4 % SM). tg128 streams the weights at about
1.87 GiB × 67/s ≈ 135 GB/s, 47 % of the measured D2D: the Q4_K mat-vec kernels, not DRAM
row timings, set the token rate. Tighter GDDR5X timings would gain at most a few percent on
LLM decode, so they are not pursued (they would help random-access loads, `rand_Mloads_s`).

Open: other offsets need either another stock recording or REA of the CLK_DOMAIN / VF
offset fields and of the SEQ script builder; GDDR5X timing tightening not started.

## Headless 3D (EGL device platform, GLES 3.2), 2026-12-03

`tools/vm/gp104/egl_bench.c` (pbuffer 2048², 400 blended full-screen quads, 256-step ALU shader,
image digest), `egl_check.sh`, `egl_io.sh` (RM ioctl log through `ioctl_log.so`):
- stock `[O]`: renderer "NVIDIA P104-100/PCIe/SSE2", OpenGL ES 3.2 580.196.11, fill 88.2 Gpix/s,
  ALU 502 Giter/s, image b6edaa0f859d0383.
- nvidia_rs `[G]`: NVIDIA EGL finds no device; glvnd falls back to Mesa llvmpipe (0.44 Gpix/s).
  Forced onto the NVIDIA vendor library, the first divergence (`egl-io-rust.txt` vs
  `egl-io-stock.txt`) is `NV_ESC_RM_VID_HEAP_CONTROL` (0x4a, NVOS32 function 2) returning status
  0x56; nvidia_rs does not implement the NVOS32 heap escape. Smaller differences before it:
  NV0000 0x205/0x202 report sliStatus 0 and gpuFlags 0 where stock reports 1 and 1.
- nvidia_rs `[G]` 2026-12-09 (`egl-io-rust22.txt`): **the NVIDIA EGL context is created and
  current** (renderer "NVIDIA P104-100/PCIe", OpenGL ES 3.2 NVIDIA 580.196.11). Fixed on the way,
  each from REA plus the stock reply: NVOS32 ALLOC_SIZE/FREE, device caps tables, FB info v1,
  zcull, FB regions, NV0000 0x204/0x301/0xd02, class 0x3f, ALLOC_MEMORY 0x40 -> 0xc2 (a
  descriptor that takes no frames), shared virtual heap for a duplicated 0x90f1, ALLOC_CONTEXT_DMA2,
  0x9096, graphics classes 0x902d/0xa140/0xc197, CE caps/PCE mask, partner list, 0x9072 refused.
  egl_bench then crashes in libnvidia-eglcore (read at address 4). Remaining divergences:
  0x801707, NV0000 0x102 (CPU info), 0x20810107, 0x202/0x205 flags, compressed kind 0xdb
  (no comptags yet). Details in HANDOFF.
- nvidia_rs `[G]` 2026-12-10: **renders**: renderer "NVIDIA P104-100/PCIe", fill 104.2 Gpix/s,
  ALU 597 Giter/s, image b6edaa0f859d0383 (same digest as stock), without forcing the vendor
  library. The missing pieces were the RM-owned GR context of a non-UVM channel (golden copy
  mapped in the channel's space, WFI_PTR virtual), ZCULL bind, the semaphore surface bind, the
  memory mapper object and real CPU/GPU time samples.

## PCIe link speed (2026-12-03): Gen1 is locked in the link capability

P104-100 link: Gen1 x4 (LnkCap 0x453c41, LnkCap2 0x2); host root port 00:04.0 (AMD RD890) is
Gen2 x4. Baseline `[G]` (`perf_probe` pinned 32 MiB copies): H2D 0.74 GB/s, D2H 0.84 GB/s.
REA `[A]`:
- `_nv017281rm` (BIF init) chooses the maximum gen: 0x88610 bit 0 = Gen2 allowed, bit 12 = Gen3;
  Gen2/3 path sets LnkCtl2 target 0x880a8[3:0], max speed 0x8c1c0[19:16], 0x8841c, 0x2241c,
  0x8c2c0. On the P104 0x88610 reads 0 and stock writes 0x8c1c0[19:16] = 1 `[O]`.
- `_nv017102rm` (speed change, endpoint-initiated): 0x8b8c0 |= 4; 0x8c040[19:18] target gen
  (Gen1 0xc0000, Gen2 0x80000, Gen3 0x40000), [22:20] width code, bit 0 trigger, poll [4:0],
  check LnkSta, 11 tries.
- `_nv017711rm` (HAL hook stock does not install for GP104): 0x88610 |= 0x1001.
`tools/vm/gp104/pcie_gen.py` `[G]`: with and without the 0x88610 unlock the trigger completes but
the link stays at 2.5 GT/s; LnkCap/LnkCap2 stay Gen1-only and the 0x880a8 target stays 1. The
limit is in the read-only link capability (board strap / fuse), not in software. GPU healthy
throughout (no bus loss, perf unchanged). Not pursued further.

## OC +250/+1100 and smp-6 benchmarks (2026-12-03)

Stock NVML scan (`tools/vm/gp104/oc_scan.sh`, load + perf_probe per step) `[O]`: +250/+1100 and
+300/+1300 stable (SM 2138 / 2176 MHz, MCLK 5556 / 5643 MHz, VRAM check clean); +350/+1500
CUDA error 700; +400/+1700 hung the VM. The profile now carries +250/+1100 (one step of margin),
recorded as `mmiotrace-stock-oc3.txt` / `pmu-stream-oc3.json`; build args in
`target/gp104/oc3-args.txt` on the test host (tune 105-150, OC boost 151-174 = GPC2CLK 4252 MHz at
1050 mV, OC cool 159-166 = 3898 MHz at 912.5 mV, OC P8 190-202, OC P0 205-220 without 206/207).
nvidia_rs `gp104_oc=1` `[G]`: D2D 318 GB/s, SM 2101 MHz, FMA 7.2-7.3 TFLOPS, VRAM check clean,
P8 cycle fine.

Benchmarks with `--smp 6` (all six FX-6300 cores; earlier runs used 2):

| | stock | nvidia_rs default | nvidia_rs `gp104_oc=1` |
|---|---|---|---|
| SmolLM2-135M pp512 | 13387 ± 361 | 12824 | **14082** |
| SmolLM2-135M tg128 | 193.9 | 198.7 | **204.5** |
| Llama-3.2-3B Q4_K_M pp512 | 1337 | 1331 | **1482** |
| Llama-3.2-3B Q4_K_M tg128 | **75.2** | 66.4–66.9 | 72.8 |

Rerun 2026-12-10 `[G]` (nvidia_rs default, after the EGL work and Pascal non-stall events, `--smp 6`):
SmolLM2 pp512 13794 ± 152, tg128 204.9 ± 0.5, output sha c95e5b2a34ccf290; Llama-3.2-3B pp512
1375.8, tg128 75.59.

The tg128 gap was closed on 2026-12-09: 75.68 vs 75.67, and 83.55 with `gp104_oc=1`. See
"3B decode gap closed" below.

Closed later (2026-12-09, GPU-cacheable sysmem; see below). Was: 3B decode is 12 % slower than stock at identical clocks (GPCPLL, VID 0x7a, MCLK 5005 read
from BAR0 during decode; stock draws 176 W). Ruled out: CPU (one spinning llama thread on both,
no driver thread busy), governor/thermal steps, CUDA graphs (same gap on and off), the pageable
logits copy (716 vs 721-741 µs), UVM mapping page size (weights 960 x 2 MiB PTEs), allocation
attributes and kind (identical requests and results), PCIe. Isolated q4_K mat-vec
(test-backend-ops n=1) was at parity. Next: per-op timing of the 3B decode graph, stock vs ours.

## 3B decode gap: where the time goes (2026-12-03)

All `[G]` vs `[O]` in the P104 VFIO VM, `--smp 6`, default clocks. Evidence in `decode-gap/`.

- **Mat-vec shapes** (`tools/vm/gp104/tbo3b.sh`; the 3B decode shapes were added to the local
  llama.cpp `make_test_cases_perf` on the test host): large shapes at parity (q6_K 128256x3072 1562 vs
  1572 us, q4_K 8192x3072 77.2 vs 77.3 us); small shapes 1.3-2.5 us slower per kernel (q4_K
  1024x3072 14.2 vs 11.7 us). Summed per token: 11.4 vs 11.2 ms of mat-vec, token 14.9 vs 13.3 ms,
  so ~1.4 ms is spread over the ~400 small kernels.
- **CUPTI** refuses the card (`CUPTI_ERROR_CMP_DEVICE_NOT_SUPPORTED`, mining SKU): no per-kernel trace.
- **Launch probe** (`tools/vm/gp104/launch_probe.c`), us per kernel, stock vs rust: empty launch
  CPU 3.0 vs 2.9, launch+sync 9.2 vs 8.7, graph of empty kernels 0.69 vs 0.91, graph of a 1.75 MiB
  read kernel 3.91 vs 3.71, **same kernel on a stream 4.0 vs 5.0**. ggml disables CUDA graphs below
  Ampere, so decode is stream launches.
- **Memory latency**: single-thread pointer chase, all L2 hits, SM clock 1900-1910 MHz on both:
  **134 vs 145-150 ns** (+11 %). L2 bandwidth (1 MiB resident) 1373 vs 1340 GB/s (-2.5 %); 2 MiB
  TLB misses cost nothing on either; DRAM random gather 2236 vs 2235 Mloads/s.

Ruled out by experiment (no change in decode, stream launch or latency):
- USERD mapping write-combined vs stock uncached (fixed anyway, see below).
- `NV0080_CTRL_CMD_GPU_GET_VIRTUALIZATION_MODE` 0 vs stock 1 in the VM (fixed anyway).
- Clock gating: stock leaves GR BLCG at 0 and GR/FIFO SLCG at the disable column, nvidia_rs
  loads the production values (and never loads the non-GR tables); writing stock's GR/FIFO values
  changed nothing. Still a parity gap (`decode-gap/cg-*.txt`).
- PCIe DevCtl (stock RlxdOrd+/NoSnoop-, ours the reverse), L2/FB-hub registers (0x17e278,
  0x100760), FBPA 0x9a0210, clock registers 0x132000/0x136000/0x137000 (equal apart from counters).
- Page-table placement (UVM page tables in sysmem): TLB-miss chase equal to hit chase.
- RM ioctl sequence of a CUDA process: identical after the two fixes.

Left: the GR context. 103 GR registers differ while a CUDA context is resident
(`decode-gap/gr-diff-stock-rust.txt`), among them per-TPC 0x419a3c (0x8000180a vs 0x8000181e),
the CWD SM-id tables 0x405b60-0x405bac, 0x418c10-0x418c48, the global context buffers
(`NV2080_CTRL_CMD_GR_GET_CTX_BUFFER_SIZE` 0x9b6000 vs 0x6f000; bundle CB / pagepool bases and
sizes) and 0x400504/0x404008/0x4041c4. Most are context-switched, so writing them before a CUDA
process changes nothing, and writing 31 of them under a running decode hung GR. Next: REA the
stock golden-context and global-buffer setup for GP104 and compare the context images.

GR golden commit, done (2026-12-03 evening): `gr_golden.rs` ran the GV100 bodies on GP104. REA of
the GP104 HAL deltas (`_nv005886rm`/`_nv005887rm`/`_nv005888rm`/`_nv005889rm` in
`analysis/gp104-580/nvocdiff-gv100-gp104.txt`) gave the GP104 bodies: attribute CB at TPCS
+0x300/+0x304 (`_nv031691rm`, GV100 uses +0x600/+0x604), per-PES beta/alpha CBs with GP104 GRinfo
sizes (`_nv031685rm` + `_nv033379rm`), token limit 0x900 (`_nv031694rm`), SM ids through the PES
position (`_nv033407rm` + `_nv032985rm`, TPC +0x698), SM order from the `_nv033219rm` greedy
(`_nv033477rm` score; InitLocked's order, which the golden commit ignored), map tiles
(`_nv033637rm`, shift table .rodata 0x5e05d80), 0x4064d0 (`_nv033149rm`), 0x4041c4
(`_nv033312rm`) and post-init 0x419a3c &= ~0x14 (`_nv031800rm`; no 0x418800/0x41be10).
`gp104_golden_commit_matches_stock_trace` replays all 208 writes of the stock commit `[O]`
(mmiotrace-stock-cuda 927286-927499) bit for bit, and a live peek after a CUDA process shows the
stock values. Speed unchanged: tg128 65.9 (stock 75.2), chase_l2 141-142 ns (was 145-150,
stock 134), L2 1360 GB/s, stream_rsum 5.0 us. The GR context layout is not the decode gap.

Stream-launch probe, later the same evening (`launch_probe.c` extended, `[O]` stock vs `[G]` rust):
- CPU submit per parametrised launch equal: `rsum_cpu_us` 3.08 vs 2.91. Not a CPU-side cost.
- GPU-bound stream launches (queue kept full behind a 0.6 ms chase kernel): `stream_rsum_busy_us`
  **3.90 vs 4.95**. The same kernels in a graph: 3.86 vs 3.63. So the extra ~1 us per kernel is
  GPU-side and only for stream launches (inline QMD/params in the sysmem pushbuffer, I2M).
- GPU reads of pinned host memory: ~1.02 us per hop on both, and a new 4 KiB page per hop adds
  nothing on either (`sys_hit_ns`/`sys_miss_ns`). Rust's all-sysmem UVM page tables are not it.
- PBDMA0 registers with a CUDA channel loaded (`decode-gap/pbdma-*.txt`): identical apart from
  the USERD address (stock VRAM 0x1_fe20_1200 chid 9, rust 0x200 chid 1; both inside their 0x2254
  window) and dynamic state.
- Stock-only init writes 0x100d10/0x100d30/0x100d48 = 0xc242, 0x100c98 = 0x4242, 0x100cf8 = 3,
  0x17e030.. = 0x44, 0x9a0000 = 0x43 (mmiotrace-stock-init 441900-441914, 442112): interrupt/ECC
  enables, probably not speed. XVE (0x88xxx) private registers also differ (0x8883c, 0x8884c,
  0x88a20, 0x88808/0x88810); not yet tested.
- RM ioctl replies for one launch_probe run captured on both (`decode-gap/iolp-*.txt`,
  `tools/vm/gp104/ioctl_log.c`, NV_IOCTL_DUMP=0x4000): same 437 calls. Next: diff the reply
  payloads with handles/pointers masked (first hits: ctrl 0x1f0 returns 9 vs 1, ctrl 0x205) to
  find a capability that makes libcuda build a heavier stream-launch pushbuffer.

Reply diff done (2026-12-09). Masked for handles, VAs and offsets, the only differing replies are:
- `0x2080121b` GET_GLOBAL_SM_ORDER: stock reports the `_nv032985rm` PES position as localTpcId and
  the logical TPC in word 8. Fixed, now byte-equal (`decode-gap/iolp-rust-smfix.txt`).
- 0x1f0 featuresMask 9 vs 1, 0x205/0x202 sliStatus 1 vs 0 and gpuFlags bit 0: client caps, not fixed.
- 0x20801218 / UVM_REGISTER_CHANNEL context size 0x9b6000 vs 0x6f000 (stock adds preemption buffers).
- The UVM/ESC/ALLOC calls differ only in VAs, handles and VRAM offsets. libcuda gets the same
  answers, so it builds the same launches. The +1 us is hardware or context state.
- `stream_rsum_busy` after the SM-order fix is 4.88-4.94 us, unchanged.

Context GR registers read again after the golden fix (`tools/vm/gp104/gr_all_peek.sh`, the 150
registers of `gr_stock_all.txt`): 43 still differ, down from 103.
- Most are VA-derived buffer bases: CB/pagepool/bundle 0x408004, 0x418810, 0x419848, 0x419b00,
  0x419d44 and the 0x4046xx FE addresses.
- The rest: 0x400504 (08080001 vs 0e0e0001), 0x404008 (0x900000 vs 0), 0x404630, 0x40462c,
  0x4046c0.
  - REA: no RM writer. `_nv032418rm`/`_nv032419rm` only dump 0x400504.
  - The GP104 netlist (`0x11484f8`, regions 5/8) lists them as context registers with value 0.
- Per-TPC 0x419dc4/0x419dc8: e528310d on stock, varying on rust. Not in the netlist, no RM scalar.
- PFIFO: 0x2a70 bit 0 is the Pascal replayable fault buffer enable (`_nv040692rm`). Stock UVM
  turns it on; we do not implement it yet. GR runlist has 11 entries on stock, 9 on rust.

Upstream review (QuixiAI master `980e5454`, 1215 commits after our merge base, 2026-12-09):
- Nothing there addresses the GP104 decode gap. Upstream's P104 bring-up is still stuck before
  GO_IDLE.
- #727: our Pascal and Maxwell TLB invalidate polled bit 15 of 0x100c80 for clear. Stock
  `_nv040663rm` waits for it set, and `_nv040639rm` waits for FIFO space first. So every
  invalidate ran out its 10000 reads. Fixed from REA in `885c4e5f`; decode unchanged at 66.06.
- #569 (slab slot reuse) does not apply: our `Slab` has no free hint.

Fixes kept (parity, no measurable speed change):
- `NV_ESC_RM_MAP_MEMORY` of a `0xc06f` channel (USERD): uncached, flags 0x03000000 as stock `[O]`
  (was write-combined and reflected).
- `facts.props.passthru` from `X86_FEATURE_HYPERVISOR` (GPU+0x4de6), so 0x800289 reports mode 1
  in a VM as stock does `[O]`.

## 3B decode gap closed: GPU-cacheable sysmem (2026-12-09)

Root cause: libcuda allocates one 2 MiB host buffer GPU-cacheable and reads it on every GPFIFO
submission. Stock maps it with VOL=0 (L2-cached). We mapped it VOL=1, so each submission paid
a PCIe round trip.
- Evidence `[O]`: the stock `ALLOC 0x3e` has attr2=5 (`NVOS32_ATTR2_GPU_CACHEABLE_YES`). The
  2 MiB `NV_ESC_RM_ALLOC_MEMORY` 0x71 pinned range has flags 0x40041010 (bit 18
  `NVOS02_FLAGS_GPU_CACHEABLE`).
- `tools/vm/gp104/pt_dump.py` dumps every mapping of the resident channel as runs. Output:
  `decode-gap/ptdump-stock.txt` and `decode-gap/ptdump-rust-cacheable.txt`. Stock has both
  mappings of this buffer at VOL=0; every other sysmem run is VOL=1 on both drivers.
- Fix: a UVM external map with `UvmGpuCachingTypeDefault` now takes the allocation's
  GPU-cacheable attribute. This covers `Backing::System` and the new
  `Backing::UserPages::gpu_cacheable` (`decode_external_attrs_cacheable`).

Pure GPU cost per submission (`launch2_probe`, 500 single memops queued behind ~12 ms of busy
work):

| | stock `[O]` | before `[G]` | after `[G]` |
|---|---|---|---|
| `wv32_gpu_us` (per memop) | 1.469 | 2.423 | 1.477 |
| `waitv_gpu_us` (per memop) | 1.274 | 2.146 | 1.229 |
| `empty_graph` | 0.67 | 0.92 | 0.63 |

Llama-3.2-3B Q4_K_M, `--smp 6`, same session:

| | stock | nvidia_rs default | nvidia_rs `gp104_oc=1` |
|---|---|---|---|
| tg128 | 75.67 ± 0.11 | **75.68 ± 0.01** | **83.55** |
| pp512 | 1347 ± 22 | **1376** | **1533** |

Ruled out on the way, each measured with no speed change:
- Page tables in vidmem. It is now implemented as a 32 MiB BAR1 pool (`nv_rs_uvm_vid_pool_*`,
  `GP104_PT_POOL_*`) and kept for parity. The `a2ff1393` title "page tables are the gap" was
  wrong, and `ptwalk-rust.txt` came from an experimental no-VOL build.
- Stock XVE values (0x8814c, 0x88144, 0x88a20, 0x88080 DevCtl).
- PBDMA GP fetch-ahead (`pbdma_sample.py`): same distribution on both drivers.
- USERD/BAR1 read latency (`bar_lat.c`), user mapping PAT types, clock gating, go-idle, SW
  methods.

## Measured before the replay `[G]` vs `[O]`

`tools/vm/gp104/perf_probe.c` in the VFIO VM, P104-100, 2026-12-02:

| | stock 580.196.11 | nvidia_rs |
|---|---|---|
| D2D copy | 277 GB/s | 22 GB/s |
| streaming kernel r+w | 273 GB/s | 22 GB/s |
| FP32 FMA | 5.5–6.1 TFLOPS | 2.1 TFLOPS |

nvidia_rs leaves the GPU at its VBIOS boot clocks. There is no Pascal perf/clk/volt load.

## Clock tree `[O]`

`clk-stock.txt` and `clk-rust.txt` are `tools/vm/gp104/clk_snap.sh` dumps taken under load. Differences:
- GPCPLL 0x132000/04/08: stock `98030001/00011201/10400000`, rust `18010000/00010801/00400000`.
- Memory PLL block 0x132a40..0x132aa4 is programmed only by stock.
- LDIV 0x1371d0/d8: stock `0x87100202`, rust `0x87100001`.
- VID PWM 0x20344 (core voltage duty): stock `0x58`, rust `0x41`.

Stock changes clocks almost entirely through the PMU. During the whole CUDA run the CPU writes 0x137xxx only 14 times and 0x132000 once.

## Stock RM → PMU command stream `[O]`

File: `stock-pmu-command-stream.txt` (from `tools/vm/gp104/pmu_cmd_stream.py` over `target/gp104/mmiotrace-stock-cuda.txt`, 9.9–12.0 s).
- There are about 100 commands, all during the first open's state load. Q0 = HPQ head 0x10a4a0, Q1 = LPQ head 0x10a4a4.
- Element layout: `[0x08]` unit, `[0x04..6]` size, `[0x0b]` sequence, request at +0x14 (`pmu_fbq`).
- A row that says "boardobj" is a BOARDOBJGRP_CMD (func 0) whose payload goes through the super-surface (BAR2 writes before the head write). `hdr=XXYYZZ` gives the class ID in its last byte, for example `01ff13`.

Units seen:
- 0x13
- 0x18
- 0x0c
- 0x06
- 0x03
- 0x04
- 0x11
- 0x0e: VOLT. Same order as GV100 `pmu_volt.rs`: device 0x13, rail 0x12, policy 0x14, then VOLT_LOAD func 3.
- 0x14
- 0x12
- 0x0d: CLK. Boardobj classes 1..6, func 0x0a (load), func 0x0b (freq request, #77 and #91).
- 0x0a
- 0x02

## Plan

1. REA the GP10x HAL of each unit's load path. Start from `_nv060700rm` (VOLT, shared with GV100) and the CLK/PERF equivalents. Check every payload against this stream byte for byte; they are built from VBIOS tables (BIT 'P' perf/clk/volt).
2. Implement the GP104 state-load sequence after level 9 (PMU running), in stock order.
3. Then the perf change (CLK func 0x0b / PERF), and measure with `perf_probe`.
4. Phase 2 overrides (clock and power limits, GDDR5X timings) build on the same objects.

## Safe clock / power limits (2026-12-10)

Stock 580.196.11 in the VFIO VM, NVML offsets one axis at a time (`tools/vm/gp104/oc_sweep.sh`:
boost load, then two `perf_probe` runs per step, stop at the first error), PL 217 W `[O]`.

- **Power limit:** NVML range 90–217 W. 217 W is the board maximum (VBIOS); not raised.
- **Memory alone:** stable up to +2000, MCLK 6003 MHz (12 Gbps, D2D 346 GB/s vs 287 at
  default). Correction: NVML refuses more than +2000 (`nvmlDeviceSetMemClkVfOffset` status 999,
  offset stays where it was), so the sweep's "+2100 / +2200" steps were still +2000. Odd offsets (+1300/1500/1700/1900) give 5–8 % less bandwidth than
  their even neighbours (likely a timing-table step).
- **Core alone:** +200 2075 MHz, +250 2126, +300 2176 stable in the short sweep; **+325 fails**
  (one probe hung, the other counted 19 wrong results). Under the recording load +300 with a
  memory offset raised Xid 13 (SM warp exception, out-of-range address) on stock: limit +250.
- **Soak at +250 / +2000** (`tools/vm/gp104/oc_soak.sh`): Llama-3.2-3B pp512 1524.7 ± 3.3,
  tg128 **87.16** (default 75.6, +15 %); SmolLM2 output sha c95e5b2a34ccf290; five `perf_probe`
  runs D2D 344–346 GB/s, SM 2114 MHz, 0 VRAM errors; peak 208 W (two samples at the SW power cap),
  peak 53 °C.

Recommended setting: core +250, memory +2000, PL 217 W. The `gp104_oc=1` profile of nvidia_rs
still carries +250 / +1100; it needs a new stock recording at +2000 to follow.

## Selectable overclock (`gp104_oc` / `gp104_oc_mem`, 2026-12-10)

`gp104_oc` = GPC offset 0 / 200 / 250, `gp104_oc_mem` = memory offset 0 or 1000..2000 in steps
of 200; anything else is refused (log line, no overclock). A selection loads
`nvidia-rs/580.178.04/gp104-oc-c<core>-m<mem>.fw`: the base container plus sections 5-9
recorded from stock under NVML at that setting (`tools/vm/gp104/oc_record.sh`, all variants
`oc_matrix.sh`). A missing pack falls back to `gp104.fw` without overclock. `gp104_oc=1` alone
still runs the tune sections of `gp104.fw` (+250 / +1100). 20 variants, 3.5-4.4 MB each.

Section rule (`oc_sections.py`): tune = commands from MARK set-pl to the first gap over 1 s;
OC boost = first load cluster through the first perf change at its highest GPC2CLK, OC cool =
the change before it (same relation as the base profile); OC P8 / P0 = the perf change of the
first cluster with an LPQ unit 0x02 command / of the next one that also switches the memory
clock, P0 without its 2nd and 3rd commands (`--oc-skip`, scoped to sections 5-9). It reproduces
the hand-picked oc2/oc3 ranges; the oc3 pack rebuilds bit-identical.

`tools/vm/gp104/oc_verify.sh`, every variant on nvidia_rs `[G]`: all steps 0 failed commands,
0 VRAM errors; second `perf_probe` D2D by memory offset 0: 287, +1000: 317, +1200: 322,
+1400: 328, +1600: 333, +1800: 339, +2000: 346 GB/s; SM 1877 / 2050-2063 / 2088-2114 MHz for
core 0 / +200 / +250. The first probe right after the load is sometimes lower (112-230 GB/s)
on both drivers: it starts while the clocks change step.

nvidia_rs `gp104_oc=250 gp104_oc_mem=2000` `[G]`: Llama-3.2-3B pp512 1540.95 ± 25.76, tg128
**87.53** ± 0.01 (stock at the same setting 1524.7 / 87.16; default 1375.8 / 75.59); SmolLM2
sha c95e5b2a34ccf290; D2D 344-346 GB/s, SM 2126 MHz, 0 VRAM errors.
