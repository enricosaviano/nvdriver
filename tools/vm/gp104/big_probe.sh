#!/bin/sh
# Guest: perf_probe at 256 MiB and 896 MiB per buffer (TLB / large-allocation mapping check).
for mb in 256 896; do echo "MB $mb $(PROBE_MB=$mb timeout 60 /repo/target/gp104/perf_probe)"; done
