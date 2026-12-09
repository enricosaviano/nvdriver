#!/usr/bin/env python3
"""Guest: dump every valid mapping of the channel on PBDMA0 (MMU v2) as merged runs:
VA range, page size, aperture, VOL, kind, privilege/RO flags. Quiet GPU only (PRAMIN)."""
import ctypes, mmap, os, sys
fd = os.open(f"/sys/bus/pci/devices/{sys.argv[1]}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, os.fstat(fd).st_size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
def rd(o): return ctypes.c_uint32.from_buffer(m, o).value
def wr(o, v): ctypes.c_uint32.from_buffer(m, o).value = v
SAVED = rd(0x1700)
def page(t, addr, n):  # n 64-bit words of the table at addr
    wr(0x1700, (addr >> 16) | (t << 24)); b = 0x700000 + (addr & 0xffff)
    return [rd(b + 8 * i) | (rd(b + 8 * i + 4) << 32) for i in range(n)]
def nxt(v):
    ap = (v >> 1) & 3
    if ap == 0: return None
    return ({1: 0, 2: 2, 3: 3}[ap], ((v >> 8) & (0x1ffffff if ap == 1 else 0x3fffffffffff)) << 12)
APN = {0: "vid", 1: "peer", 2: "sys", 3: "sysnc"}
runs = []
def leaf(va, size, pte):
    attr = (size, APN[(pte >> 1) & 3], (pte >> 3) & 1, pte >> 56, (pte >> 4) & 0xf)
    if runs and runs[-1][1] == va and runs[-1][2] == attr: runs[-1][1] = va + size
    else: runs.append([va, va + size, attr])
try:
    chid = rd(0x400e8) & 0xfff; ccsr = rd(0x800000 + 8 * chid)
    inst = (ccsr & 0x0fffffff) << 12; it = (ccsr >> 28) & 3
    lo, hi = page(it, inst + 0x200, 1)[0] & 0xffffffff, page(it, inst + 0x204, 1)[0] & 0xffffffff
    root = ({0: 0, 2: 2, 3: 3}[lo & 3], ((hi << 32) | lo) & ~0xfff)
    print(f"chid {chid} pdb {hi:08x}{lo:08x}")
    tables = {"vid": 0, "sys": 0}
    for i3, e3 in enumerate(page(*root, 4)):
        n3 = nxt(e3)
        if not n3: continue
        tables[APN[n3[0]]] += 1
        for i2, e2 in enumerate(page(*n3, 512)):
            n2 = nxt(e2)
            if not n2: continue
            tables[APN[n2[0]]] += 1
            for i1, e1 in enumerate(page(*n2, 512)):
                n1 = nxt(e1)
                if not n1: continue
                tables[APN[n1[0]]] += 1
                p0 = page(*n1, 512)
                for i0 in range(256):
                    lo0, hi0 = p0[2 * i0], p0[2 * i0 + 1]
                    va0 = (i3 << 47) | (i2 << 38) | (i1 << 29) | (i0 << 21)
                    if lo0 & 1: leaf(va0, 2 << 20, lo0); continue
                    if hi0 and nxt(hi0):
                        st = nxt(hi0); tables[APN[st[0]]] += 1
                        for ip, pte in enumerate(page(*st, 512)):
                            if pte & 1: leaf(va0 | (ip << 12), 4096, pte)
                    if lo0 and nxt(lo0):
                        bt = nxt(lo0); tables[APN[bt[0]]] += 1
                        for ip, pte in enumerate(page(*bt, 32)):
                            if pte & 1: leaf(va0 | (ip << 16), 65536, pte)
    print("TABLES", tables)
    for a, b, (sz, ap, vol, kind, fl) in runs:
        print(f"RUN {a:#014x}-{b:#014x} {(b - a) >> 10:9d}K pg{sz >> 10}K {ap} vol{vol} kind{kind:#x} fl{fl:#x}")
finally:
    wr(0x1700, SAVED)
