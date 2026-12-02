#!/bin/sh
# Guest: run a CUDA workload in the background, then snapshot clock/PLL/FB blocks while it runs.
# Usage: clk_snap.sh <tag>
B=$(ls -d /sys/bus/pci/devices/0000:0*:00.0 | while read d; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
P=/repo/tools/vm/gp104/bar0_peek.py
(timeout 30 sh -c 'while :; do /repo/target/gp104/perf_probe >/dev/null 2>&1; done') &
sleep 8
python3 $P "$B" 132000:400 137000:400 10a000:40 20340:4 20400:1 9a0000:40 > /repo/target/gp104/clk-$1.txt 2>&1
wait
