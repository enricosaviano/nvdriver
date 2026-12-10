#!/bin/sh
# Guest, stock driver: soak one NVML setting (llama 3B bench, SmolLM digest, perf_probe x5) while
# sampling clocks, power and temperature. Usage: oc_soak.sh <pl_mW> <gpc> <mem> <tag>
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 20 nvidia-smi -pm 1 >/dev/null
timeout 20 /repo/target/gp104/oc_set $1 $2 $3 | grep -E " rc [^0]|now" | tr '\n' ' '; echo
S=/repo/target/gp104/soak-$4.csv
(while :; do nvidia-smi --query-gpu=clocks.sm,clocks.mem,temperature.gpu,power.draw,clocks_throttle_reasons.active --format=csv,noheader >> $S; sleep 1; done) &
W=$!
timeout 300 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 512 -n 128 -r 5 -o md 2>&1 | grep -E "pp512|tg128"
sh /repo/tools/vm/gp104/llama_run.sh soak-$4 >/dev/null 2>&1; cat /repo/target/gp104/llama-soak-$4.sum | head -1
grep -E "pp512|tg128" /repo/target/gp104/llama-soak-$4.bench
for r in 1 2 3 4 5; do echo "PROBE $r $(timeout 40 /repo/target/gp104/perf_probe | sed -E 's/,"h2d.*//')"; done
kill $W
echo "MAXPOWER $(cut -d, -f4 $S | tr -d ' W' | sort -n | tail -1) MAXTEMP $(cut -d, -f3 $S | sort -n | tail -1) THROTTLE $(cut -d, -f5 $S | sort | uniq -c | tr '\n' ' ')"
echo SOAK_DONE
