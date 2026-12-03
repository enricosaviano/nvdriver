#!/bin/sh
# Guest: BLCG/SLCG register values before any CUDA use, and 10 s after one perf_probe.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
R=$(cat /repo/tools/vm/gp104/cg_regs.txt)
python3 /repo/tools/vm/gp104/bar0_peek.py $D $R > /repo/target/gp104/cg0-$1.txt
timeout 40 /repo/target/gp104/perf_probe > /dev/null
sleep 10
python3 /repo/tools/vm/gp104/bar0_peek.py $D $R > /repo/target/gp104/cgidle-$1.txt
echo CG_DONE
