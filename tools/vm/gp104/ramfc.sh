#!/bin/sh
# Guest: dump the resident CUDA channel's instance block while launch2_probe holds it idle.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
rm -f /tmp/l2p_ready /tmp/l2p_go
WAIT_FILE=/tmp/l2p_go timeout 120 /repo/target/gp104/launch2_probe > /tmp/l2p1.txt &
for i in $(seq 1 300); do [ -f /tmp/l2p_ready ] && break; sleep 0.1; done
python3 /repo/tools/vm/gp104/ramfc_dump.py $D | head -3; python3 /repo/tools/vm/gp104/pt_walk.py $D
touch /tmp/l2p_go; wait
