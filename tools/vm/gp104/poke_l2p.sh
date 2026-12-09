#!/bin/sh
# Guest: launch2_probe before and after poking $POKE (BAR0 OFF=VAL list); peeks $PEEK after each run.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
echo "L2P0 $(timeout 90 /repo/target/gp104/launch2_probe)"
python3 /repo/tools/vm/gp104/bar0_peek.py $D $PEEK | sed 's/^/PK0 /'
python3 /repo/tools/vm/gp104/bar0_poke.py $D $POKE
echo "L2P1 $(timeout 90 /repo/target/gp104/launch2_probe)"
python3 /repo/tools/vm/gp104/bar0_peek.py $D $PEEK | sed 's/^/PK1 /'
