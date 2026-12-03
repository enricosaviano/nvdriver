#!/bin/sh
# Guest: write stock L2/FB-hub (phase A) then FBPA 0x9a0210 (phase B) values over nvidia_rs's and
# measure DRAM latency (launch_probe chase) and the 3B decode after each phase (experiment).
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
K=/repo/tools/vm/gp104/bar0_poke.py
bench() { timeout 100 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 64 -r 2 -o md 2>&1 | grep tg64; }
timeout 40 /repo/target/gp104/perf_probe > /dev/null
echo "LP0 $(timeout 60 /repo/target/gp104/launch_probe | cut -c1-140)"; bench
python3 $K $D 17e278=7fbf8 17e478=7fbf8 17e678=7fbf8 17e26c=0 17e46c=0 17e66c=0 100760=31003100 100764=3100 100768=31003100
echo "LPA $(timeout 60 /repo/target/gp104/launch_probe | cut -c1-140)"; bench
python3 $K $D 9a0210=80004a4a
echo "LPB $(timeout 60 /repo/target/gp104/launch_probe | cut -c1-140)"; bench
timeout 40 /repo/target/gp104/perf_probe
