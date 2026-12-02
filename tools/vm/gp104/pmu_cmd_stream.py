import sys, collections
# Group BAR2/BAR1-window writes between consecutive PMU command-queue head writes.
f = sys.argv[1]
t0, t1 = float(sys.argv[2]), float(sys.argv[3])
pend = []
n = 0
for line in open(f):
    p = line.split()
    if not p or p[0] != 'W': continue
    t = float(p[2])
    if t < t0 or t > t1: continue
    addr = int(p[4], 16); val = int(p[5], 16); w = int(p[1])
    if (addr >> 24) == 0xfd:
        off = addr & 0xffffff
        if off in (0x10a4a0, 0x10a4a4):
            n += 1
            # summarize pending writes: contiguous runs
            runs = []
            for a, v, ww in pend:
                if runs and a == runs[-1][0] + runs[-1][2]:
                    runs[-1][1].append((v, ww)); runs[-1][2] += ww
                else:
                    runs.append([a, [(v, ww)], ww])
            print(f"== #{n} t={t:.6f} Q{(off-0x10a4a0)//4} head={val:#x} writes={len(pend)}")
            for a, vals, sz in runs:
                bs = b''.join(v.to_bytes(ww, 'little') for v, ww in vals)
                print(f"   {a:#x} +{sz:#x}: {bs[:96].hex()}")
            pend = []
        continue
    pend.append((addr, val, w))
