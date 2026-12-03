#!/usr/bin/env python3
"""Write BAR0 registers of the GPU in the disposable VFIO guest. Usage: bar0_poke.py <bdf> OFF=VAL ..."""
import ctypes
import mmap
import os
import sys

fd = os.open(f"/sys/bus/pci/devices/{sys.argv[1]}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, os.fstat(fd).st_size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
for spec in sys.argv[2:]:
    off, val = (int(x, 16) for x in spec.split("="))
    ctypes.c_uint32.from_buffer(m, off).value = val
print(f"poked {len(sys.argv) - 2}")
