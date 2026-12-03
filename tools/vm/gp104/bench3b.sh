#!/bin/sh
# Guest: llama-bench on a bandwidth-bound model (Llama-3.2-3B Q4_K_M, 2 GB). Usage: bench3b.sh <tag>
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe
timeout 300 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 512 -n 128 -r 3 -o md \
  > /repo/target/gp104/bench3b-$1.txt 2>&1
echo "BENCH_RC=$?"; grep -E 'pp512|tg128' /repo/target/gp104/bench3b-$1.txt
