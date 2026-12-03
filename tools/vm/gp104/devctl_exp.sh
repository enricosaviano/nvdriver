#!/bin/sh
# Guest: launch_probe + 3B decode before/after writing the stock PCIe DevCtl (0x211f) into the GPU config.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
B=/repo/target/llama.cpp/build/bin
export LD_LIBRARY_PATH=$B:/usr/local/cuda-12.6/lib64
timeout 40 /repo/target/gp104/perf_probe > /dev/null
echo "LP0 $(timeout 60 /repo/target/gp104/launch_probe)"
python3 - $D ${DEVCTL:-0x211f} <<'PY'
import sys
p = f"/sys/bus/pci/devices/{sys.argv[1]}/config"
with open(p, "r+b") as f:
    f.seek(0x80); old = int.from_bytes(f.read(2), "little")
    f.seek(0x80); f.write(int(sys.argv[2], 16).to_bytes(2, "little"))
    f.seek(0x80); new = int.from_bytes(f.read(2), "little")
print(f"DEVCTL {old:#x} -> {new:#x}")
PY
echo "LP1 $(timeout 60 /repo/target/gp104/launch_probe)"
timeout 120 $B/llama-bench -m /repo/target/models/llama32-3b-q4_k_m.gguf -ngl 99 -p 0 -n 128 -r 2 -o md 2>&1 | grep tg128
