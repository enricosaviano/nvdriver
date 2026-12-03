#!/bin/sh
# Guest: BLCG/SLCG register values (tools/vm/gp104/cg_regs.txt) idle and while launch_probe runs.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
R=$(cat /repo/tools/vm/gp104/cg_regs.txt)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
(for i in 1 2 3 4 5 6; do timeout 60 /repo/target/gp104/launch_probe > /dev/null; done) &
sleep 1.5
python3 /repo/tools/vm/gp104/bar0_peek.py $D $R > /repo/target/gp104/cg-$1.txt
wait
echo CG_DONE $(wc -l < /repo/target/gp104/cg-$1.txt)
