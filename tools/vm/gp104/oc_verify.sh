#!/bin/sh
# Host: every recorded variant on nvidia_rs in a VFIO VM: load, steps, two perf_probe runs.
cd "$(dirname "$0")/../../.."
for f in target/gp104/oc/gp104-oc-c*-m*.fw; do
  b=$(basename $f .fw); c=${b#gp104-oc-c}; m=${c#*-m}; c=${c%-m*}
  [ "$(cat /proc/sys/kernel/tainted)" = 12289 ] || { echo "tainted changed"; exit 1; }
  sudo install -m644 $f /lib/firmware/nvidia-rs/580.178.04/
  timeout 200 sudo python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver rust --smp 6 --ram-mb 6144 --timeout 160 \
    --modparams "legacy_staged=1 driver_version=580.196.11 runtime_engines=1 gp104_perf=1 gp104_oc=$c gp104_oc_mem=$m" \
    --cmd "sh /repo/tools/vm/gp104/boost_load.sh 6 >/dev/null 2>&1; for r in 1 2; do timeout 40 /repo/target/gp104/perf_probe; done" >/dev/null 2>&1
  L=reports/vfio-guest-0000_01_00_0-rust.log
  fail=$(grep -o "OC [a-zP0-9 ]* at [0-9]* C: [0-9]* commands, [1-9][0-9]* failed" $L | head -1)
  oc=$(grep -c "GP104 overclock GPC" $L)
  p=$(grep -o '"d2d_GBps":[0-9.]*\|"sm_MHz":[0-9]*\|"vram_errors":[0-9]*' $L | cut -d: -f2 | tr '\n' ' ')
  echo "c$c m$m oc=$oc fail=[$fail] d2d/sm/err: $p"
done
echo VERIFY_DONE
