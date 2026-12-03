#!/bin/sh
# Guest: PCIe gen experiment. Usage: pcie_check.sh <gen|show>
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe
timeout 20 python3 /repo/tools/vm/gp104/pcie_gen.py $D ${1:-show} $2
timeout 40 /repo/target/gp104/perf_probe
