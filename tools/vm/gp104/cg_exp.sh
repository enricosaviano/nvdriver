#!/bin/sh
# Guest: decode/launch with the stock GR + FIFO clock-gating values written over ours (experiment).
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
echo "LP0 $(timeout 60 /repo/target/gp104/launch_probe)"
python3 /repo/tools/vm/gp104/bar0_poke.py $D $(cat /repo/tools/vm/gp104/cg_stock_gr.txt)
echo "LP1 $(timeout 60 /repo/target/gp104/launch_probe)"
timeout 120 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 128 -r 2 -o md 2>&1 | grep tg128
echo "LP2 $(timeout 60 /repo/target/gp104/launch_probe)"
