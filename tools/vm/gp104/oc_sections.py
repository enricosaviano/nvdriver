#!/usr/bin/env python3
"""Pick the overclock profile sections (tune, OC boost, OC cool, OC P8, OC P0) from a stock
NVML recording split by pmu_cmd_stream.py (oc_trace.sh: settings, load, idle, load).

Rule, from the hand-picked oc2/oc3 recordings ([O] P104-100, 580.196.11):
- tune: the commands from the first one after the time of MARK set-pl up to the last before
  the first gap of more than 1 s;
- the following commands fall in clusters separated by gaps of more than 0.5 s;
  OC boost = the first cluster (three perf changes), OC cool = its second perf change;
- a perf change starts with a unit 0x0d request of 0x34 bytes (flags 0) and ends with the
  first unit 0x13 request of 0xe8 bytes (PERF f0a, GPC2CLK in word 5); the load ramps up
  through the boost steps: OC boost = the first cluster through the first change at its
  highest GPC2CLK, OC cool = the change before that one (the base profile: cool 3543 MHz
  below top 3796 MHz, pmu-stream-boost.json #306-#321);
- OC P8 = the perf change of the first cluster with an LPQ unit 0x02 command;
- OC P0 = the perf change of the next such cluster that also switches the memory clock (unit
  0x11, flags 0x40), without its 2nd and 3rd commands (LPQ unit 3; func 5 returns 0x56 at
  runtime).
Usage: oc_sections.py <stream.json> <t_set_pl>   -> make_perf_profile.py arguments
"""
import json
import struct
import sys


def head(c):
    h = c["surf"][0][1] if c["surf"] else ""
    if len(h) < 24:
        return None
    b = bytes.fromhex(h[:24])
    return b[8], b[4] | b[5] << 8, b[6] | b[7] << 8  # unit, size, flags


def request(c):
    """The RPC the head write published (queue element +0x14 .. heap bytes)."""
    base = (0x200 if c["q"] == 0 else 0x8200) + ((c["head"] - 1) % 16) * 0x800
    for off, hx in c["surf"]:
        b = bytes.fromhex(hx)
        if off <= base and base + 0x18 <= off + len(b):
            e = b[base - off: base - off + 0x800]
            return e[0x14: e[4] | e[5] << 8]
    sys.exit(f"#{c['n']}: element not in the recorded surface writes")


def gpc2clk(cl):
    """GPC2CLK (kHz) a perf change ends at: word 5 of its PERF f0a request."""
    req = request(cl[-1])
    assert req[1] == 0x13 and req[2] == 0x0A, cl[-1]["n"]
    return struct.unpack_from("<I", req, 20)[0]


def is_start(c):
    return c["q"] == 1 and head(c) == (0x0D, 0x34, 0)


def is_end(c):
    return c["q"] == 1 and head(c) is not None and head(c)[:2] == (0x13, 0xE8)


def change(cl, i):
    """Commands of the perf change starting at index i: through its first unit 0x13 request."""
    for j in range(i, len(cl)):
        if is_end(cl[j]):
            return cl[i:j + 1]
    sys.exit("perf change without its end")


def main():
    path, t0 = sys.argv[1], float(sys.argv[2])
    cmds = [c for c in json.load(open(path)) if c["t"] >= t0]
    tune = [cmds[0]]
    for c in cmds[1:]:
        if c["t"] - tune[-1]["t"] > 1.0:
            break
        tune.append(c)
    clusters = []
    for c in cmds[len(tune):]:
        if clusters and c["t"] - clusters[-1][-1]["t"] <= 0.5:
            clusters[-1].append(c)
        else:
            clusters.append([c])
    first = clusters[0]
    changes = [(i, change(first, i)) for i, c in enumerate(first) if is_start(c)]
    clocks = [gpc2clk(ch) for _, ch in changes]
    top = clocks.index(max(clocks))
    if top == 0:
        sys.exit(f"load cluster tops out at its first perf change: {clocks}")
    boost = first[:changes[top][0]] + changes[top][1]
    cool = changes[top - 1][1]
    print(f"# load ramp GPC2CLK {clocks}", file=sys.stderr)
    lpq2 = lambda cl: any(c["q"] == 0 and head(c) and head(c)[0] == 0x02 for c in cl)
    mswitch = lambda cl: any(head(c) == (0x11, 0xD0, 0x40) for c in cl)
    downs = [cl for cl in clusters if lpq2(cl)]
    if not downs:
        sys.exit("no P8 cluster")
    dcl = downs[0]
    down = change(dcl, next(i for i, c in enumerate(dcl) if is_start(c)))
    ups = [cl for cl in clusters[clusters.index(dcl) + 1:] if lpq2(cl) and mswitch(cl)]
    if not ups:
        sys.exit("no P0 cluster")
    ucl = ups[0]
    up = change(ucl, next(i for i, c in enumerate(ucl) if is_start(c)))
    skip = [up[1]["n"], up[2]["n"]]
    rng = lambda cl: f"{cl[0]['n']}-{cl[-1]['n']}"
    print(f"--tune={path}:{rng(tune)} --oc-boost={path}:{rng(boost)} --oc-cool={path}:{rng(cool)} "
          f"--oc-down={path}:{rng(down)} --oc-up={path}:{rng(up)} --oc-skip={skip[0]},{skip[1]}")


main()
