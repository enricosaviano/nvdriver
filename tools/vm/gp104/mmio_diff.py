#!/usr/bin/env python3
"""Compare BAR0 register writes of two mmiotrace captures (stock nvidia.ko vs nvidia_rs.ko).

Usage: mmio_diff.py <stock.txt> <rust.txt> <lo> <hi> [--reads] [--context N] [--limit N]
  lo/hi: BAR0 offset range (hex), e.g. 0x2000 0x3000 for PFIFO.
  The BAR0 base of each trace comes from its NVIDIA PCIDEV line.
Prints a unified diff of the ordered (op, offset, value) sequences inside the range, plus
per-register summaries: registers only one side writes, and final values that differ.
"""
import argparse
import difflib
import sys


def load(path, lo, hi, reads):
    base = None
    seq = []
    for line in open(path, errors="replace"):
        p = line.split()
        if not p:
            continue
        if p[0] == "PCIDEV" and len(p) > 4 and p[2].startswith("10de"):
            base = int(p[4], 16) & ~0xF
        elif p[0] in ("R", "W") and len(p) >= 6 and base is not None:
            if p[0] == "R" and not reads:
                continue
            off = int(p[4], 16) - base
            if lo <= off < hi:
                seq.append((p[0], off, int(p[5], 16)))
    if base is None:
        sys.exit(f"{path}: no NVIDIA PCIDEV line")
    return seq


def fmt(entry):
    return f"{entry[0]} {entry[1]:#08x} = {entry[2]:#010x}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("stock")
    ap.add_argument("rust")
    ap.add_argument("lo", type=lambda v: int(v, 16))
    ap.add_argument("hi", type=lambda v: int(v, 16))
    ap.add_argument("--reads", action="store_true")
    ap.add_argument("--context", type=int, default=2)
    ap.add_argument("--limit", type=int, default=200)
    a = ap.parse_args()
    s = load(a.stock, a.lo, a.hi, a.reads)
    r = load(a.rust, a.lo, a.hi, a.reads)
    print(f"# stock {len(s)} accesses, rust {len(r)} accesses in [{a.lo:#x}, {a.hi:#x})")
    sw = {o for op, o, _ in s if op == "W"}
    rw = {o for op, o, _ in r if op == "W"}
    print("# written only by stock:", " ".join(f"{o:#x}" for o in sorted(sw - rw)) or "-")
    print("# written only by rust: ", " ".join(f"{o:#x}" for o in sorted(rw - sw)) or "-")
    last_s = {o: v for op, o, v in s if op == "W"}
    last_r = {o: v for op, o, v in r if op == "W"}
    diff_final = [o for o in sorted(sw & rw) if last_s[o] != last_r[o]]
    for o in diff_final:
        print(f"# final value differs {o:#x}: stock {last_s[o]:#010x} rust {last_r[o]:#010x}")
    lines = list(difflib.unified_diff([fmt(e) for e in s], [fmt(e) for e in r],
                                      "stock", "rust", n=a.context, lineterm=""))
    for line in lines[: a.limit]:
        print(line)
    if len(lines) > a.limit:
        print(f"... {len(lines) - a.limit} more diff lines")


if __name__ == "__main__":
    main()
