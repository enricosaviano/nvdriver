#!/bin/sh
# Guest: sustained matmul load (to make the stock driver boost), with trace markers. Usage: boost_load.sh [seconds]
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
M=/sys/kernel/tracing/trace_marker
[ -w $M ] && echo "MARK load-start" > $M
timeout ${1:-30} sh -c "while :; do $B/test-backend-ops perf -b CUDA0 -o MUL_MAT -p 'type_a=q4_K,type_b=f32,m=4096,n=512,k=14336' >/dev/null 2>&1; done"
[ -w $M ] && echo "MARK load-end" > $M
timeout 30 /repo/target/gp104/perf_probe
