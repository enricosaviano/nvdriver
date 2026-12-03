#!/bin/sh
# Guest: clock-domain registers (0x132000, 0x137000, 0x10a000-ish counters) while launch_probe runs.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
(for i in 1 2 3 4; do timeout 60 /repo/target/gp104/launch_probe > /dev/null; done) &
sleep 2
python3 /repo/tools/vm/gp104/bar0_peek.py $D ${CLK_SPEC:-132000:100 137000:180 136000:40} > /repo/target/gp104/clkdom-$1.txt
wait
echo CLK_DONE $(wc -l < /repo/target/gp104/clkdom-$1.txt)
