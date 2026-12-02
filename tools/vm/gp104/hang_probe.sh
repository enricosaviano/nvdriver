#!/bin/sh
# Guest: run the CUDA test in the background and snapshot GPU state while it waits.
B=$(ls -d /sys/bus/pci/drivers/nvidia_rs/0000:* 2>/dev/null | head -1 | xargs -n1 basename)
O=/repo/target/gp104/hang-probe.txt
NV_IOCTL_LOG=/repo/target/gp104/io-rust.txt LD_PRELOAD=/repo/target/gp104/ioctl_log.so timeout 40 /repo/target/gp104/cuda_vadd_ptx > /repo/target/gp104/cuda-rust.txt 2>&1 &
sleep 20
P=/repo/tools/vm/gp104/bar0_peek.py
{
  echo "bdf $B"
  python3 $P "$B" 100:1 2100:1 2140:1 2254:1 25a0:1 40108:1 40148:1 400c0:2 40120:1 40150:2 42108:1 42148:1 42120:1 42150:2 44108:1 44148:1 44120:1 44150:2 46108:1 46148:1 46120:1 46150:2 800040:10 40000:8 40014:4 40048:4 44000:8 44014:4 44048:4 46000:8 46014:4 46048:4
  for ch in 8 9 a b c d e f; do
    echo "-- chid $ch"
    python3 $P "$B" bar1:$(printf %x $((0x200000 + 0x$ch * 0x200))):80
  done
  for r in 800000 800040; do
    I=$(python3 $P "$B" $r:1 | awk '{print $2}')
    echo "== inst word at $r: $I"
    [ -n "$I" ] && python3 $P "$B" pramin:$(printf %x $(( (0x$I & 0xfffffff) << 12 ))):c0
  done
} > $O 2>&1
wait
cat /repo/target/gp104/cuda-rust.txt >> $O
