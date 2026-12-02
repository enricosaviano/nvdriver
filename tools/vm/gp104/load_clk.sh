#!/bin/sh
# Guest: heavy matmul load in the background (llama.cpp test-backend-ops), then the SM clock
# (perf_probe clk_probe), thermal and clock registers while it runs. Usage: load_clk.sh <tag>
B=/repo/target/llama.cpp/build/bin
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
(timeout 60 sh -c "while :; do $B/test-backend-ops perf -b CUDA0 -o MUL_MAT -p 'type_a=q4_K,type_b=f32,m=4096,n=512,k=14336' >/dev/null 2>&1; done") &
sleep 15
for i in 1 2 3; do
  timeout 30 /repo/target/gp104/perf_probe
  python3 /repo/tools/vm/gp104/bar0_peek.py $D 20460:1 20400:1 20344:1 206b8:1 20160:8 10a7c8:1 137450:1 132000:1 1371d0:1
done > /repo/target/gp104/loadclk-$1.txt 2>&1
wait
