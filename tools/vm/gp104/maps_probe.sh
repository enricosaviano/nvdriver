#!/bin/sh
# Guest: memory maps of a resident CUDA process (launch2_probe held idle) and the PAT memtypes.
timeout 40 /repo/target/gp104/perf_probe > /dev/null
rm -f /tmp/l2p_ready /tmp/l2p_go
WAIT_FILE=/tmp/l2p_go timeout 120 /repo/target/gp104/launch2_probe > /tmp/l2p1.txt &
P=$!
for i in $(seq 1 300); do [ -f /tmp/l2p_ready ] && break; sleep 0.1; done
grep -E "nvidia|dev/" /proc/$P/maps | sed 's/^/MAP /'
mount -t debugfs none /sys/kernel/debug 2>/dev/null
sed 's/^/PAT /' /sys/kernel/debug/x86/pat_memtype_list 2>/dev/null | grep -v "write-back" | head -200
touch /tmp/l2p_go; wait
