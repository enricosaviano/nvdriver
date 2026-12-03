#!/bin/sh
# Guest: PCI config space of the GPU (from sysfs) and the BAR0 XVE mirror, after one CUDA run.
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
python3 - $D <<'PY' > /repo/target/gp104/pcicfg-$1.txt
import sys
b = open(f"/sys/bus/pci/devices/{sys.argv[1]}/config", "rb").read()
for i in range(0, len(b), 4):
    v = int.from_bytes(b[i:i+4], "little")
    if v: print(f"cfg {i:03x} {v:08x}")
PY
python3 /repo/tools/vm/gp104/bar0_peek.py $D 88000:100 >> /repo/target/gp104/pcicfg-$1.txt
echo CFG_DONE
