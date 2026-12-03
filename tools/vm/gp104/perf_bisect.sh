#!/bin/sh
# test host: perf_bisect.sh <tag> <gp104_perf> [make_perf_profile args...]
cd ~/nvdriver
TAG=$1; MODE=$2; shift 2
python3 tools/vm/gp104/make_perf_profile.py target/gp104/pmu-stream.json target/gp104/gp104.fw.orig target/gp104/gp104-$TAG.fw "$@" | tail -1
sudo -n install -m644 target/gp104/gp104-$TAG.fw /usr/lib/firmware/nvidia-rs/580.178.04/gp104.fw
timeout 300 python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver rust --smp ${SMP:-2} --timeout 150 \
  --modparams "legacy_staged=1 driver_version=580.196.11 runtime_engines=1 gp104_perf=$MODE $EXTRA" \
  --cmd "sh /repo/tools/vm/gp104/${CHECK:-perf_check.sh}" > target/gp104/vm-$TAG.json 2>&1
L=reports/vfio-guest-0000_01_00_0-rust.log
cp $L target/gp104/vm-$TAG.log
sed -n '/NV_RS_VFIO_RUN_START/,/NV_RS_VFIO_RUN_END/p' $L | grep -vE 'bringup note|rt UVM|rt RM_CONTROL|DMA mask|crng|PMGR'
