#!/bin/sh
# Guest: GR registers the golden commit programs, read after one CUDA process (last context).
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
timeout 40 /repo/target/gp104/perf_probe > /dev/null
python3 /repo/tools/vm/gp104/bar0_peek.py $D 405b60:4 405ba0:4 4064c8:1 4064d0:1 405830:1 418ea0:12 \
  41bfd0:1 41bfe4:1 4041c4:1 419a3c:1 41be10:1 418800:1 419b00:2 419e00:2 418bb8:1 418b08:6 50ce98:1 505698:1
