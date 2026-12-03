#!/bin/sh
# Guest: RM/UVM ioctl log of one perf_probe run. Usage: alloc_log.sh <tag>
rm -f /repo/target/gp104/alloc-$1.txt
NV_IOCTL_DUMP=0x80 NV_IOCTL_LOG=/repo/target/gp104/alloc-$1.txt LD_PRELOAD=/repo/target/gp104/ioctl_log.so timeout 60 /repo/target/gp104/perf_probe
