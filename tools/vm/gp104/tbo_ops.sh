#!/bin/sh
# Guest: test-backend-ops perf over the non-matmul ops of a llama forward pass. Usage: tbo_ops.sh <tag>
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
O=/repo/target/gp104/tboops-$1.txt
: > $O
for op in SOFT_MAX ROPE RMS_NORM CPY ADD MUL GET_ROWS SCALE CONT GLU UNARY; do
  timeout 120 $B/test-backend-ops perf -b CUDA0 -o $op >> $O 2>&1
done
echo TBO_OPS_DONE
