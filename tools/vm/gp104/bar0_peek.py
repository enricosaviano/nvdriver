#!/usr/bin/env python3
"""BAR snapshot of the GPU in the disposable VFIO guest (sysfs resource mmap).

Usage: bar0_peek.py <bdf> SPEC [SPEC ...]
  START:COUNT          BAR0 registers (hex offset, word count), read only
  bar1:START:COUNT     BAR1 words at that offset, read only
  pramin:ADDR:COUNT    VRAM words through the PRAMIN window: moves BAR0 0x1700 and puts it
                       back, so only for a quiet GPU in a VM.
Prints non-zero words.
"""
import ctypes
import mmap
import os
import sys


def bar(bdf: str, index: int) -> mmap.mmap:
    fd = os.open(f"/sys/bus/pci/devices/{bdf}/resource{index}", os.O_RDWR | os.O_SYNC)
    size = os.fstat(fd).st_size
    return mmap.mmap(fd, size, mmap.MAP_SHARED, mmap.PROT_READ | mmap.PROT_WRITE)


def word(m: mmap.mmap, off: int) -> int:
    return ctypes.c_uint32.from_buffer(m, off).value


def main() -> int:
    bdf = sys.argv[1]
    b0 = bar(bdf, 0)
    b1 = None
    for spec in sys.argv[2:]:
        parts = spec.split(":")
        if parts[0] == "bar1":
            b1 = b1 or bar(bdf, 1)
            base, n = int(parts[1], 16), int(parts[2], 16)
            for i in range(n):
                v = word(b1, base + 4 * i)
                if v:
                    print(f"bar1 {base + 4 * i:08x} {v:08x}")
        elif parts[0] == "pramin":
            addr, n = int(parts[1], 16), int(parts[2], 16)
            saved = word(b0, 0x1700)
            ctypes.c_uint32.from_buffer(b0, 0x1700).value = addr >> 16
            for i in range(n):
                v = word(b0, 0x700000 + (addr & 0xffff) + 4 * i)
                if v:
                    print(f"vram {addr + 4 * i:010x} {v:08x}")
            ctypes.c_uint32.from_buffer(b0, 0x1700).value = saved
        else:
            base, n = int(parts[0], 16), int(parts[1] if len(parts) > 1 else "1", 16)
            for i in range(n):
                v = word(b0, base + 4 * i)
                if v:
                    print(f"{base + 4 * i:08x} {v:08x}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
