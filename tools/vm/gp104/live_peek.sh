#!/bin/sh
# Guest: hold a launch2_probe context resident and idle, peek $PEEK (bar0_peek specs), then let it run.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
rm -f /tmp/l2p_ready /tmp/l2p_go
WAIT_FILE=/tmp/l2p_go timeout 120 /repo/target/gp104/launch2_probe > /tmp/l2p1.txt &
for i in $(seq 1 300); do [ -f /tmp/l2p_ready ] && break; sleep 0.1; done
python3 /repo/tools/vm/gp104/bar0_peek.py $D $PEEK | sed 's/^/PK /'
touch /tmp/l2p_go; wait
echo "L2P1 $(cat /tmp/l2p1.txt)"
