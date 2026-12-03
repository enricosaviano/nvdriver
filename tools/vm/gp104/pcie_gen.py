#!/usr/bin/env python3
"""GP104 PCIe link-speed change from the endpoint, inside the disposable VFIO guest.

Sequence `[A]` from the original 580.178.04:
- `_nv017281rm` (BIF init), Gen2-enabled path: 0x2241c |= 0x81; 0x8841c = v & ~0x2000 | 0xc0000000;
  LnkCtl2 target speed 0x880a8[3:0] = 2; max speed 0x8c1c0[19:16] = 2; 0x8c2c0 |= 0x800000.
  Stock takes the Gen1 path on the P104-100 because 0x88610 bit 0 (Gen2 allowed) reads 0.
- `_nv017102rm` (speed change): 0x8b8c0 |= 4; wait 0x8c040[4:0] == 0; 0x8c040[19:18] = target
  (Gen1 0xc0000, Gen2 0x80000, Gen3 0x40000), [22:20] = width code (x1 7, x2 6, x4 5, x8 4);
  write until it reads back; then up to 11 tries: 0x8c040[3:0] = 1, poll [4:0] == 0, check
  LnkSta speed (0x88088[19:16]); on failure put the current speed back; restore 0x8b8c0.
Not reproduced: the BIF HAL hooks at bif+0x528 / +0x530 / +0x628 (ASPM is already off here).
Usage: pcie_gen.py <bdf> [show|<gen> [unlock]]
"""
import ctypes, mmap, os, sys, time

bdf = sys.argv[1]
fd = os.open(f"/sys/bus/pci/devices/{bdf}/resource0", os.O_RDWR | os.O_SYNC)
m = mmap.mmap(fd, 16 << 20, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)
rd = lambda o: ctypes.c_uint32.from_buffer(m, o).value
def wr(o, v):
    ctypes.c_uint32.from_buffer(m, o).value = v & 0xFFFFFFFF

def show(tag):
    print(tag, " ".join(f"{o:#x}={rd(o):#010x}" for o in (0x88084, 0x88088, 0x880a4, 0x880a8, 0x88610, 0x8c040, 0x8c1c0, 0x8c2c0, 0x8b8c0, 0x2241c, 0x8841c, 0x8d104, 0x8d110)))
    print(f"{tag} LnkSta speed {rd(0x88088) >> 16 & 0xf} width x{rd(0x88088) >> 20 & 0x3f}")

def poll(cond, ms=100):
    end = time.time() + ms / 1000
    while time.time() < end:
        v = rd(0x8c040)
        if v == 0xFFFFFFFF:
            return v
        if cond(v):
            return v
    return None

def unlock():
    """`_nv017711rm` [A] (HAL hook stock does not install for GP104): 0x8d104 &= 0x5fffffff,
    0x8d110 &= 0xffdf7fff, 0x88610 |= 0x1001 (the Gen2 / Gen3 allowed bits BIF init reads)."""
    wr(0x8d104, rd(0x8d104) & 0x5FFFFFFF)
    wr(0x8d110, rd(0x8d110) & 0xFFDF7FFF)
    wr(0x88610, rd(0x88610) | 0x1001)

def change(gen):
    target = {1: 0xC0000, 2: 0x80000, 3: 0x40000}[gen]
    # BIF init, gen2/3-enabled path
    v = rd(0x2241c); wr(0x2241c, v | 0x81)
    v = rd(0x8841c); wr(0x8841c, (v & 0xFFFFDFFF) | 0xC0000000)
    v = rd(0x880a8); wr(0x880a8, (v & 0xFFFFFFF0) | gen)
    v = rd(0x8c1c0); wr(0x8c1c0, (v & 0xFFF0FFFF) | (gen << 16))
    v = rd(0x8c2c0); wr(0x8c2c0, v | 0x800000)
    show("prepared")
    # speed change
    saved = rd(0x8b8c0); wr(0x8b8c0, saved | 4)
    if poll(lambda v: v & 0x1F == 0) is None:
        print("0x8c040 busy before change"); wr(0x8b8c0, saved); return
    v = (rd(0x8c040) & 0xFFF3FFFF) | target
    width = rd(0x88088) >> 20 & 0x3F
    v = (v & 0xFF8FFFFF) | {4: 0x500000, 1: 0x700000, 2: 0x600000, 8: 0x400000}.get(width, 0)
    for _ in range(100):
        wr(0x8c040, v)
        if rd(0x8c040) == v:
            break
    ok = False
    for attempt in range(11):
        v = (v & 0xFFFFFFF0) | 1
        wr(0x8c040, v)
        r = poll(lambda x: x & 0x1F == 0)
        if r == 0xFFFFFFFF:
            print("GPU fell off the bus (0xffffffff)"); return
        cur = rd(0x88088) >> 16 & 0xF
        print(f"attempt {attempt}: 0x8c040={r if r is None else hex(r)} speed {cur}")
        if cur == gen:
            ok = True
            break
    if not ok:
        cur = rd(0x88088) >> 16 & 0xF
        back = {1: 0xC0000, 2: 0x80000, 3: 0x40000}.get(cur, 0xC0000)
        wr(0x8c040, (rd(0x8c040) & 0xFFF3FFFF) | back)
        print("speed change failed")
    wr(0x8b8c0, saved)

show("before")
if len(sys.argv) > 2 and sys.argv[2] != "show":
    if "unlock" in sys.argv:
        unlock()
        show("unlocked")
    change(int(sys.argv[2]))
    time.sleep(0.2)
    show("after")
