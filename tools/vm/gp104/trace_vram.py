#!/usr/bin/env python3
"""Reconstruct the framebuffer contents a driver wrote, from an mmiotrace capture.

Writes reach VRAM through the PRAMIN window (BAR0 0x700000 + 64 KiB window selected by
0x1700) and through the BAR2 aperture (PCI BAR3), which the driver maps with its own Pascal/Volta
MMU v2 page tables. This tool replays the trace in order, keeps a sparse copy of the framebuffer,
reads the BAR2 instance block from 0x1714 and translates every BAR2 access through the page tables
as they stand at that moment.

Usage:
  trace_vram.py <trace> --dump <vram_lo> <bytes> <out.bin>   write a framebuffer range
  trace_vram.py <trace> --summary                             regions written, by first time
  trace_vram.py <trace> --find-u32 <hex>                      framebuffer addresses holding a word

MMU v2 layout (GP100+): 49-bit VA, PDE3 [48:47], PDE2 [46:38], PDE1 [37:29], PDE0 [28:21] (dual
16-byte entries: low = big page table, high = small page table), PTE [20:12] for 4 KiB pages or
[20:16] for 64 KiB pages. Entries: aperture bits 2:1 (0 invalid, 1 video, 2/3 system), address
bits 53:8 in 4 KiB units shifted by 8 (address = (entry >> 8) << 12) for PDEs; PTE bit 0 valid.
"""
import argparse
import collections
import struct
import sys


class Vram:
    def __init__(self):
        self.words = {}

    def write(self, addr, size, value):
        for i in range(size):
            self.words[addr + i] = (value >> (8 * i)) & 0xFF

    def read(self, addr, size):
        v = 0
        for i in range(size):
            v |= self.words.get(addr + i, 0) << (8 * i)
        return v

    def u64(self, addr):
        return self.read(addr, 8)


def walk(vram, pdb, va, big_page=0x10000):
    """Translate a BAR2 virtual address; returns (framebuffer address or None)."""
    def pde(entry):
        aperture = (entry >> 1) & 3
        if aperture == 0:
            return None, aperture
        return ((entry >> 8) & ((1 << 46) - 1)) << 12, aperture

    table = pdb
    for shift, bits in ((47, 2), (38, 9), (29, 9)):
        idx = (va >> shift) & ((1 << bits) - 1)
        nxt, ap = pde(vram.u64(table + 8 * idx))
        if nxt is None or ap != 1:
            return None
        table = nxt
    idx0 = (va >> 21) & 0xFF
    lo = vram.u64(table + 16 * idx0)
    hi = vram.u64(table + 16 * idx0 + 8)
    small, sap = pde(hi)
    if small is not None and sap == 1:
        pte = vram.u64(small + 8 * ((va >> 12) & 0x1FF))
        if pte & 1 and ((pte >> 1) & 3) == 0:
            return (((pte >> 8) & ((1 << 46) - 1)) << 12) | (va & 0xFFF)
    big, bap = pde(lo)
    if big is not None and bap == 1:
        pte = vram.u64(big + 8 * ((va >> 16) & 0x1F))
        if pte & 1 and ((pte >> 1) & 3) == 0:
            return (((pte >> 8) & ((1 << 46) - 1)) << 12) | (va & (big_page - 1))
    return None


def replay(path, want_reads=False):
    vram = Vram()
    bars = {}
    window = 0
    bar2_block = None
    pdb = None
    untranslated = 0
    events = []  # (time, kind, fb address, size, value)
    for line in open(path, errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "PCIDEV" and len(p) > 7 and p[2].startswith("10de"):
            bars = {"bar0": int(p[4], 16) & ~0xF,
                    "bar1": int(p[5], 16) & ~0xF, "bar3": int(p[7], 16) & ~0xF}
            continue
        if p[0] not in ("R", "W") or len(p) < 6 or not bars:
            continue
        size, t, addr, value = int(p[1]), float(p[2]), int(p[4], 16), int(p[5], 16)
        off0 = addr - bars["bar0"]
        if 0 <= off0 < 0x1000000:
            if p[0] != "W":
                continue
            if off0 == 0x1700:
                window = value
            elif off0 == 0x1714:
                bar2_block = (value & 0x0FFFFFFF) << 12
                lo = vram.read(bar2_block + 0x200, 4)
                hi = vram.read(bar2_block + 0x204, 4)
                pdb = ((lo >> 12) | (hi << 20)) << 12
            elif 0x700000 <= off0 < 0x800000:
                fb = (window << 16) + (off0 - 0x700000)
                vram.write(fb, size, value)
                events.append((t, "pramin", fb, size, value))
            continue
        off3 = addr - bars["bar3"]
        if 0 <= off3 < 0x1000000 and pdb is not None:
            if bar2_block is not None:
                lo = vram.read(bar2_block + 0x200, 4)
                hi = vram.read(bar2_block + 0x204, 4)
                pdb = ((lo >> 12) | (hi << 20)) << 12
            fb = walk(vram, pdb, off3)
            if fb is None:
                untranslated += 1
                continue
            if p[0] == "W":
                vram.write(fb, size, value)
                events.append((t, "bar2", fb, size, value))
            elif want_reads:
                events.append((t, "bar2r", fb, 4, value))
    return vram, events, untranslated, pdb, bar2_block


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("trace")
    ap.add_argument("--dump", nargs=3, metavar=("LO", "BYTES", "OUT"))
    ap.add_argument("--summary", action="store_true")
    ap.add_argument("--find-u32")
    a = ap.parse_args()
    vram, events, untranslated, pdb, block = replay(a.trace)
    print(f"# events {len(events)}, untranslated BAR2 accesses {untranslated}, "
          f"BAR2 block {block and hex(block)}, PDB {pdb and hex(pdb)}", file=sys.stderr)
    if a.summary:
        regions = collections.OrderedDict()
        for t, kind, fb, size, value in events:
            page = fb >> 16
            r = regions.setdefault((kind, page), [t, t, 0])
            r[1] = t
            r[2] += 1
        for (kind, page), (t0, t1, n) in regions.items():
            print(f"{kind:7s} {page << 16:#012x} writes {n:6d} t {t0:.3f}..{t1:.3f}")
    if a.dump:
        lo, n = int(a.dump[0], 16), int(a.dump[1], 16)
        data = bytes(vram.words.get(lo + i, 0) for i in range(n))
        open(a.dump[2], "wb").write(data)
        print(f"wrote {n:#x} bytes from {lo:#x}", file=sys.stderr)
    if a.find_u32:
        want = int(a.find_u32, 16)
        for addr in sorted(k for k in vram.words if k % 4 == 0):
            if vram.read(addr, 4) == want:
                print(hex(addr))


if __name__ == "__main__":
    main()
