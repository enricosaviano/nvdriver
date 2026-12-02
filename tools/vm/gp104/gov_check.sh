#!/bin/sh
# Guest: perf governor check (run with gp104_idle_s=3): load, idle -> P8, load again.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
P="python3 /repo/tools/vm/gp104/bar0_peek.py $D 132000:1 9a0400:1 9a0410:1 9a0420:1 9a0440:1 9a0444:1 9a0468:1 20344:1 20460:1"
timeout 40 /repo/target/gp104/perf_probe; $P
sleep 8; echo IDLE; $P
timeout 40 /repo/target/gp104/perf_probe; $P
timeout 40 /repo/target/gp104/perf_probe; $P
echo BUSY; $P
