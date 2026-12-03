#!/bin/sh
# Guest: launch_probe (L2 latency) + 3B decode before and after poking $POKE (experiment).
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
bench() { timeout 100 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 64 -r 2 -o md 2>&1 | grep tg64; }
timeout 40 /repo/target/gp104/perf_probe > /dev/null
python3 /repo/tools/vm/gp104/bar0_peek.py $D ${PEEK:-1370a0:8}
echo "LP0 $(timeout 60 /repo/target/gp104/launch_probe | cut -c1-110)"; bench
python3 /repo/tools/vm/gp104/bar0_poke.py $D $POKE
python3 /repo/tools/vm/gp104/bar0_peek.py $D ${PEEK:-1370a0:8}
echo "LP1 $(timeout 60 /repo/target/gp104/launch_probe | cut -c1-110)"; bench
