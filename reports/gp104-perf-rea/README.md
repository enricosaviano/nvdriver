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

Not yet done: a governor. nvidia_rs stays at that P0 boost point (no idle downclock and no
thermal/power arbitration on the RM side; the PMU's PMGR/THERM policies are loaded). Observed
sustained temperature in the VM tests: 52–53 °C (0x20400).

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
