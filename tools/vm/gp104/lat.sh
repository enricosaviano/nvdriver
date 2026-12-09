#!/bin/sh
# Guest: BAR read latencies with a CUDA context resident: BAR0 (PMC_BOOT_0) and BAR1 at $OFFS.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
rm -f /tmp/l2p_ready /tmp/l2p_go
WAIT_FILE=/tmp/l2p_go timeout 120 /repo/target/gp104/launch2_probe > /tmp/l2p1.txt &
for i in $(seq 1 300); do [ -f /tmp/l2p_ready ] && break; sleep 0.1; done
/repo/target/gp104/bar_lat $D 0 0
for o in $OFFS; do /repo/target/gp104/bar_lat $D 1 $o; done
touch /tmp/l2p_go; wait
