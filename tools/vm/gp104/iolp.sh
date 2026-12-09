#!/bin/sh
# Guest: one launch_probe run with RM ioctl replies logged, then launch3. Usage: iolp.sh <tag>
rm -f /repo/target/gp104/iolp-$1.txt
NV_IOCTL_LOG=/repo/target/gp104/iolp-$1.txt NV_IOCTL_DUMP=16384 LD_PRELOAD=/repo/target/gp104/ioctl_log.so timeout 60 /repo/target/gp104/launch_probe > /dev/null
echo IOLP_RC=$?
sh /repo/tools/vm/gp104/launch3.sh
