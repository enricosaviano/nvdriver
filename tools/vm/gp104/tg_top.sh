#!/bin/sh
# Guest: CPU usage during llama 3B decode (driver threads vs llama). Usage: tg_top.sh
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
$B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 256 -r 8 -o md > /tmp/tg.txt 2>&1 &
sleep 45
python3 /repo/tools/vm/gp104/cpu_sample.py 5
wait; grep tg256 /tmp/tg.txt
