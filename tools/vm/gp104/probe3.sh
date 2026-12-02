#!/bin/sh
# Guest: perf_probe three times (run-to-run spread), then MPLL / FBPA timing / VID / temperature.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
for i in 1 2 3; do timeout 40 /repo/target/gp104/perf_probe; done
python3 /repo/tools/vm/gp104/bar0_peek.py $D 132000:1 9a0400:1 20344:1 20460:1
