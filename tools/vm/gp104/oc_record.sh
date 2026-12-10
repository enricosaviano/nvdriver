#!/bin/sh
# Host (test host): record stock 580.196.11 under NVML at one GPC / memory offset (PL 217 W) with
# mmiotrace in a disposable VFIO VM, split the trace, pick the overclock sections and build
# target/gp104/oc/gp104-oc-c<core>-m<mem>.fw (the base profile plus sections 5-9) ([O]).
# Usage: sudo -v; sh tools/vm/gp104/oc_record.sh <core_MHz> <mem_MHz>
set -e
C=$1 M=$2 BDF=${BDF:-0000:01:00.0}
cd "$(dirname "$0")/../../.."
G=target/gp104 TAG=stock-oc-c$C-m$M
OUT=$G/oc/gp104-oc-c$C-m$M.fw
mkdir -p $G/oc
[ "$(cat /proc/sys/kernel/tainted)" = 12289 ] || { echo "tainted changed"; exit 1; }
ps -eo stat,comm | grep -qE '^D.*(nv_open_q|nvidia)' && { echo "D-state nvidia task"; exit 1; }
timeout 300 sudo python3 tools/vm/run_vfio_guest.py --bdf $BDF --driver stock --smp 6 --ram-mb 6144 \
    --timeout 240 --pre-cmd "TRACE_TAG=$TAG; . /repo/tools/vm/gp104/trace_start_repo.sh" \
    --cmd "sh /repo/tools/vm/gp104/oc_trace.sh 217000 $C $M; . /repo/tools/vm/gp104/trace_stop.sh" \
    > $G/oc/vm-$TAG.json 2>&1 || true
T=$G/mmiotrace-$TAG.txt
sudo chown "$(id -u)" $T
grep -E 'Performance State|Graphics|Memory|now' reports/vfio-guest-${BDF%%:*}_$(echo $BDF | cut -d: -f2)_00_0-stock.log 2>/dev/null | tail -10 || true
t0=$(grep -m1 "MARK set-pl$" $T | cut -d' ' -f2)
[ -n "$t0" ] || { echo "no set-pl marker"; exit 1; }
python3 tools/vm/gp104/pmu_cmd_stream.py $T 0 200 --json $G/oc/pmu-stream-$TAG.json > /dev/null
ARGS=$(python3 tools/vm/gp104/oc_sections.py $G/oc/pmu-stream-$TAG.json $t0)
echo "$ARGS" > $G/oc/args-$TAG.txt
# The base sections (load, boost, cool, P8, P0) are the default-clock recordings.
BASE="--pre-trace=$G/mmiotrace-stock-cuda.txt --boost=$G/pmu-stream-boost.json:105-128 \
--boost=$G/pmu-stream-boost.json:314-321 --cool=$G/pmu-stream-boost.json:306-313 \
--down=$G/pmu-stream-boost.json:176-188 --up=$G/pmu-stream-boost.json:273-285 \
--up=$G/pmu-stream-boost.json:289-302"
# --skip-cmds applies to every stream: it must not hit a base command.
for n in $(echo "$ARGS" | sed 's/.*--skip-cmds=//' | tr , ' '); do
    for r in 105-128 314-321 306-313 176-188 273-285 289-302; do
        [ "$n" -ge "${r%-*}" ] && [ "$n" -le "${r#*-}" ] && { echo "skip $n hits base range $r"; exit 1; }
    done
done
python3 tools/vm/gp104/make_perf_profile.py $G/pmu-stream.json $G/gp104.fw.orig $OUT $BASE $ARGS
gzip -f $G/oc/pmu-stream-$TAG.json
rm -f $T
echo "OK $OUT"
