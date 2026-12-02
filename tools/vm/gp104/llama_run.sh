#!/bin/sh
# Guest: llama.cpp greedy completion (output digest) + llama-bench on the GPU. Usage: llama_run.sh <tag>
B=/repo/target/llama.cpp/build/bin
M=/repo/target/models/smollm2-135m-instruct-q4_k_m.gguf
O=/repo/target/gp104/llama-$1
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 180 $B/llama-completion -m $M -p "Explain why GPUs accelerate matrix multiplication in two sentences:" \
  -n 64 -ngl 99 --temp 0 --seed 42 -no-cnv --no-display-prompt --simple-io < /dev/null > $O.out 2> $O.err
echo "RC=$? sha=$(sha256sum < $O.out | cut -c1-16)" > $O.sum
timeout 240 $B/llama-bench -m $M -ngl 99 -p 512 -n 128 -r 3 -o md > $O.bench 2>&1
echo "BENCH_RC=$?" >> $O.sum
