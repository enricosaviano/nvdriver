#!/bin/sh
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
timeout 90 /repo/target/gp104/launch2_probe > /tmp/l2p.txt &
python3 /repo/tools/vm/gp104/pbdma_sample.py $D 12
wait
