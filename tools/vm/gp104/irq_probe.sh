#!/bin/sh
# Guest: interrupt counts around a launch2_probe run, plus interrupt status/enable registers.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
grep -v "^ *[0-9]*: *0 *0 *0 *0 *0 *0 " /proc/interrupts | sed 's/^/IRQ0 /'
python3 /repo/tools/vm/gp104/bar0_peek.py $D 100:4 140:4 160:4 180:4 2100:1 2140:1 2a00:1 2a10:1 400100:1 40013c:1 | sed 's/^/PK0 /'
echo "L2P $(timeout 90 /repo/target/gp104/launch2_probe)"
grep -v "^ *[0-9]*: *0 *0 *0 *0 *0 *0 " /proc/interrupts | sed 's/^/IRQ1 /'
python3 /repo/tools/vm/gp104/bar0_peek.py $D 100:4 140:4 2100:1 2140:1 2a00:1 | sed 's/^/PK1 /'
