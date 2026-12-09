#!/usr/bin/env python3
"""Guest: dump the instance block (RAMFC + PDB words) of the channel loaded on PBDMA0.
Usage: ramfc_dump.py <bdf>. Moves the PRAMIN window (0x1700) and puts it back: quiet GPU only."""
import ctypes, mmap, os, sys
fd = os.open(f"/sys/bus/pci/devices/{sys.argv[1]}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, os.fstat(fd).st_size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
def rd(o): return ctypes.c_uint32.from_buffer(m, o).value
def wr(o, v): ctypes.c_uint32.from_buffer(m, o).value = v
chid = rd(0x400e8) & 0xfff
ccsr = rd(0x800000 + 8 * chid)
target = (ccsr >> 28) & 3
inst = (ccsr & 0x0fffffff) << 12
print(f"chid {chid} ccsr {ccsr:08x} ccsr4 {rd(0x800004 + 8 * chid):08x} inst {inst:#x} target {target}")
# NV_PBUS_BAR0_WINDOW: base in 64 KiB units, target in bits 25:24 (0 vid, 2 sys coh, 3 sys noncoh)
saved = rd(0x1700)
wr(0x1700, (inst >> 16) | (target << 24))
base = 0x700000 + (inst & 0xffff)
for i in range(0, 0x300, 4):
    v = rd(base + i)
    if v:
        print(f"RF {i:03x} {v:08x}")
wr(0x1700, saved)
