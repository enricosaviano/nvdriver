#!/usr/bin/env python3
"""Split the stock mmiotrace into RM->PMU commands (P104-100, 580.196.11).

Each command ends with a write of a PMU command-queue head (0x10a4a0 HPQ, 0x10a4a4 LPQ).
Writes since the previous head write are attributed to it:
  - BAR2-window writes inside the PMU surface (BAR2 VA SURF .. SURF+SURF_SIZE) as surface offsets,
  - other BAR2-window writes (other buffers),
  - BAR0 writes (other than queue heads / message tail).
Usage: pmu_cmd_stream.py <mmiotrace> <t0> <t1> [--json out.json]
"""
import json
import sys

BAR0 = 0xFD000000
BAR2 = 0x380010000000
SURF = BAR2 + 0x8000
SURF_SIZE = 0x400000


def main():
    path, t0, t1 = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
    out_json = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    cmds = []
    cur = {"surf": {}, "other": {}, "bar0": []}
    for line in open(path):
        p = line.split()
        if not p or p[0] != "W":
            continue
        t = float(p[2])
        if t < t0 or t > t1:
            continue
        w = int(p[1]); a = int(p[4], 16); v = int(p[5], 16)
        if BAR0 <= a < BAR0 + 0x1000000:
            off = a - BAR0
            if off in (0x10A4A0, 0x10A4A4):
                cur.update(t=t, q=(off - 0x10A4A0) // 4, head=v)
                cmds.append(cur)
                cur = {"surf": {}, "other": {}, "bar0": []}
            elif off != 0x10A4CC:
                cur["bar0"].append((off, v))
            continue
        tgt, base = (cur["surf"], SURF) if SURF <= a < SURF + SURF_SIZE else (cur["other"], BAR2)
        for i in range(w):
            tgt[a - base + i] = (v >> (8 * i)) & 0xFF
    def runs(d):
        r = []
        for k in sorted(d):
            if r and k == r[-1][0] + len(r[-1][1]):
                r[-1][1].append(d[k])
            else:
                r.append([k, [d[k]]])
        return [(k, bytes(b).hex()) for k, b in r]
    res = []
    for i, c in enumerate(cmds):
        res.append({"n": i + 1, "t": c["t"], "q": c["q"], "head": c["head"],
                    "surf": runs(c["surf"]), "other": runs(c["other"]), "bar0": c["bar0"]})
    if out_json:
        json.dump(res, open(out_json, "w"))
    for c in res:
        print(f"#{c['n']} t={c['t']:.4f} Q{c['q']} head={c['head']:#x} bar0={[(hex(o), hex(v)) for o, v in c['bar0']][:6]}")
        for k, h in c["surf"]:
            print(f"   S {k:#08x} +{len(h)//2:#x} {h[:64]}")
        for k, h in c["other"]:
            print(f"   O {k:#010x} +{len(h)//2:#x} {h[:64]}")


main()
