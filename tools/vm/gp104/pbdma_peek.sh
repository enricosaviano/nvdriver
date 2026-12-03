#!/bin/sh
# Guest: PFIFO + PBDMA register snapshot while launch_probe keeps a CUDA channel busy.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
(for i in 1 2 3 4 5 6; do timeout 60 /repo/target/gp104/launch_probe > /dev/null; done) &
sleep 1.5
python3 /repo/tools/vm/gp104/bar0_peek.py $D 2000:1c0 2a00:40 40000:80 42000:80 44000:80 46000:80 > /repo/target/gp104/pbdma-$1.txt
wait
echo PEEK_DONE $(wc -l < /repo/target/gp104/pbdma-$1.txt)
