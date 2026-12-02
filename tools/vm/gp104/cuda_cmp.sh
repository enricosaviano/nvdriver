#!/bin/sh
# usage: cuda_cmp.sh stock|rust|both   (runs on the test host in ~/nvdriver)
cd ~/nvdriver
cc -O2 -shared -fPIC -o target/gp104/ioctl_log.so tools/vm/gp104/ioctl_log.c -ldl || exit 1
for d in ${1:-both}; do
  [ "$d" = both ] && set -- stock rust || set -- $d
  for d in "$@"; do
    if [ $d = rust ]; then mp="legacy_staged=1 driver_version=580.196.11"; else mp=""; fi
    timeout 300 python3 tools/vm/run_vfio_guest.py --bdf 0000:01:00.0 --driver $d --timeout 200 --modparams "$mp" \
      --cmd "dmesg -n 1; rm -f /repo/target/gp104/io-$d.txt; NV_IOCTL_DUMP=0x4000 NV_IOCTL_LOG=/repo/target/gp104/io-$d.txt LD_PRELOAD=/repo/target/gp104/ioctl_log.so timeout 60 /repo/target/gp104/cuda_vadd_ptx > /repo/target/gp104/cuda-$d.txt 2>&1; echo RC=\$? >> /repo/target/gp104/cuda-$d.txt; dmesg | grep -E 'BUG|Oops|nvidia_rs.*(fault|fail|error)' | tail -20 >> /repo/target/gp104/cuda-$d.txt" 2>&1 | grep -E "timed_out|clean_unload"
    cat target/gp104/cuda-$d.txt; wc -l target/gp104/io-$d.txt
  done
done
