#!/bin/sh
# Guest: test-backend-ops perf on the Llama-3.2-3B decode mat-vec shapes (cases added to the local
# llama.cpp make_test_cases_perf). Usage: tbo3b.sh <tag>
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
timeout 150 $B/test-backend-ops perf -b CUDA0 -o MUL_MAT -p 'type_b=f32,m=(3072|1024|8192|128256),n=1,k=(3072|8192),' \
  > /repo/target/gp104/tbo3b-$1.txt 2>&1
echo "TBO_RC=$?"; grep -a 'MUL_MAT' /repo/target/gp104/tbo3b-$1.txt
