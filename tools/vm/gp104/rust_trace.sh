#!/bin/sh
# Host (test host): mmiotrace nvidia_rs (insmod + first open) on the P104 at a bring-up level.
# Usage: tools/vm/gp104/rust_trace.sh <level> <tag> [extra modparams]
set -eu
cd "$(dirname "$0")/../../.."
LEVEL=$1; TAG=$2; shift 2
timeout 600 python3 tools/vm/run_vfio_guest.py --bdf "${BDF:-0000:01:00.0}" --driver rust --timeout 520 --smp 2 --ram-mb 6144 \
    --modparams "runtime_engines=0 legacy_staged=1 bringup=$LEVEL $*" \
    --pre-cmd "export TRACE_TAG=$TAG; . /repo/tools/vm/gp104/trace_start_repo.sh" \
    --cmd ". /repo/tools/vm/gp104/first_open.sh; . /repo/tools/vm/gp104/trace_stop.sh" > /tmp/nvrs-trace.json 2>&1 || true
ls -la "target/gp104/mmiotrace-$TAG.txt"
