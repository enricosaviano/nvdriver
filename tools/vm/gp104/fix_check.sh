#!/bin/sh
# Guest: launch_probe twice, then Llama-3.2-3B decode (tg128) and prompt (pp512).
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
for i in 1 2; do echo "LP $(timeout 60 /repo/target/gp104/launch_probe)"; done
timeout 200 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 512 -n 128 -r 3 -o md 2>&1 | grep -E 'pp512|tg128'
