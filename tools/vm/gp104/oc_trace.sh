#!/bin/sh
# Guest, stock driver under mmiotrace: PL / clock offsets via NVML, load, idle (P8), load again.
# Usage: oc_trace.sh <pl_mW> <gpc_MHz> <mem_MHz>
M=/sys/kernel/tracing/trace_marker
command -v nvidia-smi && timeout 20 nvidia-smi -pm 1
timeout 20 /repo/target/gp104/oc_set "$1" "$2" "$3"
sh /repo/tools/vm/gp104/boost_load.sh 15
echo "MARK idle-start" > $M; sleep 20; echo "MARK idle-end" > $M
timeout 20 nvidia-smi -q -d CLOCK,PERFORMANCE 2>&1 | grep -E 'Performance State|Graphics|Memory' | head -4
sh /repo/tools/vm/gp104/boost_load.sh 12
timeout 20 nvidia-smi -q -d CLOCK,PERFORMANCE 2>&1 | grep -E 'Performance State|Graphics|Memory' | head -4
