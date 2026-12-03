#!/bin/sh
# Guest, stock driver: raise NVML clock offsets step by step (PL 217 W), load + perf_probe at each.
# Usage: oc_scan.sh "<gpc>:<mem> <gpc>:<mem> ..."
timeout 20 nvidia-smi -pm 1 >/dev/null
for p in $1; do
  g=${p%:*}; m=${p#*:}
  timeout 20 /repo/target/gp104/oc_set 217000 $g $m | grep -E "rc [^0]|now" | tr '\n' ' '; echo
  sh /repo/tools/vm/gp104/boost_load.sh 8 >/dev/null 2>&1
  echo "STEP $g $m $(timeout 40 /repo/target/gp104/perf_probe)"
  timeout 20 nvidia-smi --query-gpu=clocks.sm,clocks.mem,temperature.gpu,power.draw --format=csv,noheader
done
