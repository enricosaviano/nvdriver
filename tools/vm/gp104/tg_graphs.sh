#!/bin/sh
# Guest: 3B decode with CUDA graphs on and off.
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
M=/repo/target/models/llama32-3b-q4_k_m.gguf
echo "graphs on  $($B/llama-bench -m $M -ngl 99 -p 0 -n 128 -r 4 -o md 2>&1 | grep tg128 | sed 's/.*tg128 |//')"
echo "graphs off $(GGML_CUDA_DISABLE_GRAPHS=1 $B/llama-bench -m $M -ngl 99 -p 0 -n 128 -r 4 -o md 2>&1 | grep tg128 | sed 's/.*tg128 |//')"
