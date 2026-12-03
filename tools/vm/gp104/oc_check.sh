#!/bin/sh
# Guest: overclock check (run with gp104_oc=1 gp104_idle_s=3): probes, idle -> P8, wake, probes.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
P="python3 /repo/tools/vm/gp104/bar0_peek.py $D 132000:1 9a0400:1 20344:1 20460:1"
for i in 1 2; do timeout 40 /repo/target/gp104/perf_probe; done; $P
sleep 8; echo IDLE; $P
timeout 40 /repo/target/gp104/perf_probe >/dev/null   # wake (the first tick of load brings P0 back)
for i in 1 2; do timeout 40 /repo/target/gp104/perf_probe; done; $P
