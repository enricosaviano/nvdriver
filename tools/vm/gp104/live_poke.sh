#!/bin/sh
# Guest: llama-bench decode (per-repetition samples) with $POKEFILE registers written mid-run (experiment).
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
timeout 150 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 256 -r 8 -o json > /tmp/lb.json 2>/dev/null &
sleep ${POKE_AT:-22}
python3 /repo/tools/vm/gp104/bar0_poke.py $D $(cat $POKEFILE)
wait
python3 -c "import json; d=json.load(open('/tmp/lb.json')); print('SAMPLES', [round(x,1) for x in d[0]['samples_ts']])"
