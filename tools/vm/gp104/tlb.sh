#!/bin/sh
# Guest: rand gather at growing buffer sizes (TLB reach check). TLB_MB overrides the sizes.
for mb in ${TLB_MB:-1024 2048 3072}; do echo "MB $mb $(PROBE_MB=$mb timeout 60 /repo/target/gp104/perf_probe)"; done
