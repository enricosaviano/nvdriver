#!/bin/sh
# Guest, stock driver: one clock axis at a time through NVML, stop at the first unstable step.
# Usage: oc_sweep.sh <pl_mW> "<gpc>:<mem> <gpc>:<mem> ..."
timeout 20 nvidia-smi -pm 1 >/dev/null
timeout 20 /repo/target/gp104/oc_set 0 0 0 | grep -E "constraints|range|max clock"
for p in $2; do
  g=${p%:*}; m=${p#*:}
  timeout 20 /repo/target/gp104/oc_set $1 $g $m | grep -E " rc [^0]|now" | tr '\n' ' '; echo
  sh /repo/tools/vm/gp104/boost_load.sh 8 >/dev/null 2>&1
  bad=0
  for r in 1 2; do
    out=$(timeout 40 /repo/target/gp104/perf_probe); rc=$?
    echo "STEP $g $m run $r rc $rc $out"
    [ $rc -ne 0 ] && bad=1
    echo "$out" | grep -q '"vram_errors":0' || bad=1
  done
  timeout 20 nvidia-smi --query-gpu=clocks.sm,clocks.mem,temperature.gpu,power.draw,clocks_throttle_reasons.active --format=csv,noheader
  if [ $bad -ne 0 ]; then echo "UNSTABLE $g $m"; break; fi
  echo "STABLE $g $m"
done
timeout 20 /repo/target/gp104/oc_set 0 0 0 >/dev/null 2>&1
echo SWEEP_DONE
