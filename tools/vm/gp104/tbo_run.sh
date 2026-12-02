#!/bin/sh
# Guest: llama.cpp test-backend-ops perf for selected ops. Usage: tbo_run.sh <tag> [op] [params regex]
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 400 $B/test-backend-ops perf -b CUDA0 -o "${2:-MUL_MAT}" ${3:+-p "$3"} > /repo/target/gp104/tbo-$1.txt 2>&1
echo "TBO_RC=$?"
