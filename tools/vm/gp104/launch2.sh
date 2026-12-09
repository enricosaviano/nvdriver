#!/bin/sh
# Guest: two launch2_probe runs (after one perf_probe to wake the clocks).
timeout 40 /repo/target/gp104/perf_probe > /dev/null
for i in 1 2; do echo "L2P $(timeout 90 /repo/target/gp104/launch2_probe)"; done
