#!/bin/sh
# Host (test host): rebuild nvidia_rs.ko and run one GP104 staged first open in a disposable VFIO VM.
# Usage: tools/vm/gp104/run_level.sh <bringup level> [extra modparams...]
# Env: BDF (default 0000:01:00.0), BUILD=0 to skip the build, TIMEOUT (default 120).
set -eu
cd "$(dirname "$0")/../../.."
LEVEL=$1; shift
BDF=${BDF:-0000:01:00.0}
if [ "${BUILD:-1}" = 1 ]; then
    . "$HOME/.cargo/env"
    make -j"$(nproc)" modules > /tmp/nvrs-build.log 2>&1 || { grep -E "^error" -A7 /tmp/nvrs-build.log | head -40; exit 1; }
fi
timeout $(( ${TIMEOUT:-120} + 60 )) python3 tools/vm/run_vfio_guest.py --bdf "$BDF" --driver rust --timeout "${TIMEOUT:-120}" \
    --modparams "runtime_engines=0 legacy_staged=1 bringup=$LEVEL $*" \
    --cmd ". /repo/tools/vm/gp104/first_open.sh" > /tmp/nvrs-vm.json 2>&1 || true
grep -E '"timed_out"|"rmmod_ok"' /tmp/nvrs-vm.json | tr -d ' ,' | tr '\n' ' '; echo
sed -n "/NV_RS_VFIO_RUN_START/,/NV_RS_VFIO_RUN_END/p" "reports/vfio-guest-$(echo "$BDF" | tr ':.' '__')-rust.log" \
    | grep -vE "crng|PCI/DMA preparation|rsctl protocol" | grep -E "FIRST_OPEN|note|BUG|Oops|WARNING|RIP" | awk '!seen[$0]++'
echo "host taint: $(cat /proc/sys/kernel/tainted)"
