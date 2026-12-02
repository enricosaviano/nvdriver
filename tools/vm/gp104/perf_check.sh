#!/bin/sh
# Guest: PMU / clock / VRAM state, perf_probe, state again. Usage: perf_check.sh
B=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
P=/repo/tools/vm/gp104/bar0_peek.py
R="132000:1 1371d0:1 9a0400:1 10a008:1 10a0d8:1 10a040:2 10a4a0:2 10a4c8:2 100c80:1 pramin:100000:4"
echo "PRE $B"; python3 $P $B $R
timeout ${PROBE_TIMEOUT:-40} /repo/target/gp104/perf_probe
echo POST; python3 $P $B $R
