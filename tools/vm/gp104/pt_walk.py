#!/usr/bin/env python3
"""Guest: walk the MMU v2 page tables of the channel loaded on PBDMA0 for its GPFIFO ring and
the pushbuffer segments of the last GP entries; prints every PDE/PTE word on the way.
Usage: pt_walk.py <bdf> [VA ...]. Moves the PRAMIN window and puts it back: quiet GPU only."""
import ctypes, mmap, os, sys
fd = os.open(f"/sys/bus/pci/devices/{sys.argv[1]}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, os.fstat(fd).st_size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
def rd(o): return ctypes.c_uint32.from_buffer(m, o).value
def wr(o, v): ctypes.c_uint32.from_buffer(m, o).value = v
SAVED = rd(0x1700)
def mem32(target, addr):  # target: 0 vid, 2 sys coh, 3 sys noncoh
    wr(0x1700, (addr >> 16) | (target << 24))
    return rd(0x700000 + (addr & 0xffff))
def mem64(target, addr): return mem32(target, addr) | (mem32(target, addr + 4) << 32)
PDE_T = {1: 0, 2: 2, 3: 3}
def pde_next(v):
    ap = (v >> 1) & 3
    if ap == 0: return None
    if ap == 1: return 0, ((v >> 8) & 0x1ffffff) << 12
    return PDE_T[ap], ((v >> 8) & 0x3fffffffffff) << 12
def walk(t, base, va, tag):
    out = [f"{tag} va {va:#x}"]
    for lvl, sh in ((3, 47), (2, 38), (1, 29)):
        idx = (va >> sh) & (3 if lvl == 3 else 0x1ff)
        v = mem64(t, base + idx * 8); out.append(f"pd{lvl}[{idx}]={v:016x}")
        n = pde_next(v)
        if not n: print(" ".join(out)); return None
        t, base = n
    idx = (va >> 21) & 0xff
    lo, hi = mem64(t, base + idx * 16), mem64(t, base + idx * 16 + 8)
    out.append(f"pd0[{idx}]={lo:016x}:{hi:016x}")
    if lo & 1:
        out.append("2M"); print(" ".join(out)); return lo
    res = None
    if hi:
        st, sb = pde_next(hi); p = mem64(st, sb + ((va >> 12) & 0x1ff) * 8); out.append(f"pte4k={p:016x}"); res = p
    if lo:
        bt, bb = pde_next(lo); p = mem64(bt, bb + ((va >> 16) & 0x1f) * 8); out.append(f"pte64k={p:016x}"); res = res or p
    print(" ".join(out)); return res
def phys(pte, va, big):
    ap = (pte >> 1) & 3
    a = ((pte >> 8) & (0x1ffffff if ap == 0 else 0x3fffffffffff)) << 12
    t = {0: 0, 2: 2, 3: 3}.get(ap, 0)
    return t, a + (va & (0xffff if big else 0xfff))
try:
    chid = rd(0x400e8) & 0xfff
    ccsr = rd(0x800000 + 8 * chid)
    inst = (ccsr & 0x0fffffff) << 12; it = (ccsr >> 28) & 3
    pdb_lo, pdb_hi = mem32(it, inst + 0x200), mem32(it, inst + 0x204)
    pt = {0: 0, 2: 2, 3: 3}[pdb_lo & 3]; pbase = ((pdb_hi << 32) | pdb_lo) & ~0xfff
    gp_lo, gp_hi = mem32(it, inst + 0x48), mem32(it, inst + 0x4c)
    gpva = ((gp_hi & 0xff) << 32) | (gp_lo & ~7)
    print(f"chid {chid} pdb {pdb_hi:08x}{pdb_lo:08x} gpbase {gpva:#x} gp_get_ramfc {mem32(it, inst + 0x54):08x}")
    pte = walk(pt, pbase, gpva, "GPFIFO")
    if pte and pte & 1:
        big = "pte64k" in "" 
        gt, ga = phys(pte, gpva, False)
        ents = []
        for i in range(16):
            e = mem64(gt, ga + i * 8)
            if e: ents.append((i, e))
        for i, e in ents[-3:]:
            pbva = ((e >> 32) & 0xff) << 32 | (e & 0xfffffffc)
            ln = (e >> 42) & 0x1fffff
            print(f"GP[{i}] {e:016x} pb {pbva:#x} len {ln}")
            walk(pt, pbase, pbva, f"PB{i}")
    for a in sys.argv[2:]:
        walk(pt, pbase, int(a, 16), "VA")
finally:
    wr(0x1700, SAVED)
