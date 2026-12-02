#!/bin/sh
# Guest: CUDA parity suite (sm_61 variant) on the first NVIDIA device. Usage: suite_run.sh <tag>
B=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
O=/repo/target/gp104/suite-$1.txt
LD_LIBRARY_PATH=/usr/local/cuda-12.8/lib64 timeout 300 /repo/target/gp104/cuda-parity-suite \
  /repo/target/gp104/native_hello.sm61.cubin "$B" > $O 2>&1
echo "SUITE_RC=$?"
grep -o '"passed": *[a-z]*' $O | tail -1
