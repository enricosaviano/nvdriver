# GP104 performance state: evidence and plan

## Measured `[G]` vs `[O]`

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
