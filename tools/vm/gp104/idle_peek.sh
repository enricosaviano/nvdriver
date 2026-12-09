#!/bin/sh
# Guest: GR/FE idle-related registers after one CUDA process.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
echo IDLE_BEGIN
python3 /repo/tools/vm/gp104/bar0_peek.py $D 404154:1 404150:8 400700:4 40070c:1 400140:4 409c18:2 4041f0:2 419e10:1 404000:40 2a04:4 2630:4 2638:4 2504:1 2508:1 252c:4 2350:4 2390:4
echo IDLE_END
