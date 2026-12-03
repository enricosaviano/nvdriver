#!/usr/bin/env python3
"""Guest: per-thread CPU over a window (from /proc/*/task/*/stat), top consumers + total busy %."""
import os, sys, time
def snap():
    d = {}
    for p in os.listdir("/proc"):
        if not p.isdigit(): continue
        try:
            for t in os.listdir(f"/proc/{p}/task"):
                s = open(f"/proc/{p}/task/{t}/stat").read()
                name = s[s.index("(") + 1:s.rindex(")")]
                f = s[s.rindex(")") + 2:].split()
                d[(p, t, name)] = int(f[11]) + int(f[12])
        except OSError:
            pass
    cpu = [int(x) for x in open("/proc/stat").readline().split()[1:]]
    return d, cpu
w = float(sys.argv[1]) if len(sys.argv) > 1 else 5
a, ca = snap(); time.sleep(w); b, cb = snap()
hz = os.sysconf("SC_CLK_TCK")
rows = sorted(((b[k] - a.get(k, 0)) / hz / w * 100, k) for k in b)
for pct, (p, t, n) in rows[::-1][:12]:
    print(f"{pct:6.1f}% pid {p} tid {t} {n}")
tot = [y - x for x, y in zip(ca, cb)]
print(f"total busy {100 * (1 - (tot[3] + tot[4]) / sum(tot)):.1f}% of {os.cpu_count()} cpus; iowait {100 * tot[4] / sum(tot):.1f}%")
