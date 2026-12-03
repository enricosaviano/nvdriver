#!/bin/sh
# Guest: three launch_probe runs (after one perf_probe to wake the clocks).
timeout 40 /repo/target/gp104/perf_probe > /dev/null
for i in 1 2 3; do echo "LP $(timeout 60 /repo/target/gp104/launch_probe)"; done
