#!/bin/sh
# Guest, read only: GPU power/thermal state every 10 s, for the state a previous VM left behind
# (run as --pre-cmd, before any driver loads) or at the end of a run.
# Registers: 0x20460 THERM TSENSE (bit 29 valid, degC in 16:8), 0x20340/4 VID PWM period/duty,
# 0x137000.. GPCPLL, 0x10a100 PMU CPUCTL, 0x200 PMC_ENABLE.
# Usage: post_exit.sh <tag> [samples]
B=$(ls -d /sys/bus/pci/devices/0000:0*:00.0 | while read d; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
N=${2:-12}
OUT=/repo/target/gp104/postexit-$1.txt
: > "$OUT"
i=0
while [ $i -lt $N ]; do
    L="t=$((i * 10)) $(python3 /repo/tools/vm/gp104/bar0_peek.py "$B" 20460:1 20340:2 137000:4 10a100:1 200:1 2>&1 | tr '\n' ' ')"
    echo "POSTEXIT $L"
    echo "$L" >> "$OUT"
    sync
    i=$((i + 1))
    [ $i -lt $N ] && sleep 10
done
