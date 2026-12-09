#!/usr/bin/env python3
"""Guest: sample PBDMA0 GP_PUT (0x40000), GP_GET (0x40014), GP_FETCH (0x40050), GET (0x40018)
for SECS seconds; prints the distribution of GP_FETCH - GP_GET and GP_PUT - GP_GET (ring 1024).
Usage: pbdma_sample.py <bdf> [secs]"""
import collections, ctypes, mmap, os, sys, time
fd = os.open(f"/sys/bus/pci/devices/{sys.argv[1]}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, os.fstat(fd).st_size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
def rd(o): return ctypes.c_uint32.from_buffer(m, o).value
end = time.time() + float(sys.argv[2] if len(sys.argv) > 2 else 8)
ahead = collections.Counter(); pend = collections.Counter(); n = 0
while time.time() < end:
    put, get, fetch = rd(0x40000), rd(0x40014), rd(0x40050)
    if put != get:
        ahead[min((fetch - get) & 0x3ff, 64)] += 1
        pend[min((put - get) & 0x3ff, 1024) // 64 * 64] += 1
        n += 1
print("SAMPLES", n)
print("FETCH_AHEAD", sorted(ahead.items()))
print("PUT_AHEAD", sorted(pend.items()))
