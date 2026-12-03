#!/bin/sh
# Guest: per-kernel GPU time of the Llama-3.2-3B decode (CUPTI, kprof.so). Usage: kprof3b.sh <tag>
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/repo/target/gp104/cupti:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
# plain decode first (no profiler), then the same run profiled
timeout 120 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 64 -r 2 -o md 2>&1 | grep -E "tg64|KPROF"
CUDA_INJECTION64_PATH=/repo/target/gp104/kprof.so KPROF_OUT=/repo/target/gp104/kprof-$1.txt \
  timeout 120 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 64 -r 2 -o md 2>&1 | grep -E "tg64|KPROF"
echo "KPROF_RC=$?"; head -25 /repo/target/gp104/kprof-$1.txt
