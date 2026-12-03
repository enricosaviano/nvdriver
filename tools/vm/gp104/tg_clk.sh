#!/bin/sh
# Guest: clocks during llama 3B decode (stock: nvidia-smi; both: BAR0 GPCPLL / VID / temperature).
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
$B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 256 -r 12 -o md > /tmp/tg.txt 2>&1 &
sleep ${TG_WAIT:-52}
for i in 1 2 3; do
  command -v nvidia-smi >/dev/null && [ -e /dev/nvidiactl ] && timeout 10 nvidia-smi --query-gpu=clocks.sm,clocks.mem,power.draw,temperature.gpu,clocks_event_reasons.active --format=csv,noheader
  python3 /repo/tools/vm/gp104/bar0_peek.py $D 132000:3 132800:3 20344:1 20460:1 | tr '\n' ' '; echo
  sleep 3
done
wait; grep tg256 /tmp/tg.txt
