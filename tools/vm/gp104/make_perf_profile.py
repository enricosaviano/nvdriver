#!/usr/bin/env python3
"""Build the GP104 perf-state replay profile ([O]) and put it into the gp104.fw pack.

Input: the per-command split of the stock mmiotrace (pmu_cmd_stream.py --json), i.e. the
RM->PMU commands 580.196.11 posts while it brings the P104-100 out of its boot clocks, with
the PMU super-surface bytes and the BAR0 writes RM makes before each command.

Output: a `NVRSPERF` profile (format in src/nvidia/src/gpu/perf_profile.rs) stored as the
record with descriptor 'PERF' (0x46524550) in a copy of the NVRSFW01 pack.

Kept per command, in this order: the super-surface bytes outside the command/message queues,
the BAR0 writes inside the perf ranges (`perf_profile::register_allowed`), then the request
(element +0x14 .. heap_bytes, scratch 0: the same heap size the original allocated).
Dropped: unit 0x0a (ACR: our driver bootstraps the LS falcons itself), the commands of the
GR/FECS start (#57..#70), and everything after the P0 perf change (#104.., runtime traffic).

Usage: make_perf_profile.py <pmu-stream.json> <gp104.fw in> <gp104.fw out> [--list]
       [--skip-units=3,6] [--skip-cmds=12,13]  (bisection)
       [--pre-trace=<stock mmiotrace>]  (prepend RM's FB pad/VREF bank writes made before the PMU)
"""
import hashlib
import json
import struct
import sys

MAGIC = b"NVRSFW01"
PERF_MAGIC = b"NVRSPERF"
DESCRIPTOR = 0x46524550
QUEUE_LO, QUEUE_HI = 0x200, 0x10650  # HPQ 0x200, LPQ 0x8200, MSGQ 0x10200 (+0x400 + slack)
SURFACE_LIMIT = 0x207A00  # GV100_SUPER_SURFACE_BYTES: what nvidia_rs maps
ELEMENT = 0x800
KEEP = set(range(1, 57)) | set(range(71, 104))
SKIP_UNITS = set()
SKIP_CMDS = set()


def allowed(off):
    return (0x20000 <= off <= 0x20FFF or 0x88000 <= off <= 0x8BFFF or 0x10A500 <= off <= 0x10A5FF
            or 0x10AA00 <= off <= 0x10AAFF or 0x10E000 <= off <= 0x10EFFF
            or 0x120000 <= off <= 0x120FFF or 0x130000 <= off <= 0x13FFFF
            or 0x900000 <= off <= 0x9FFFFF)


def element_of(cmd):
    """The command element the head write published (queue q, index head-1)."""
    base = (0x200 if cmd["q"] == 0 else 0x8200) + ((cmd["head"] - 1) % 16) * ELEMENT
    for off, hx in cmd["surf"]:
        b = bytes.fromhex(hx)
        if off <= base and base + 0x18 <= off + len(b):
            return bytes(b[base - off: base - off + ELEMENT])
    raise SystemExit(f"#{cmd['n']}: element at {base:#x} not in the recorded surface writes")


def pre_writes(trace, t_end):
    """RM's own FB pad/VREF bank writes before the PMU boots ([O], 0x9xxxxx): the per-pstate
    banks (selected through 0x9a08e0 / 0x9a065c) the memory-clock switch to P0 trains with."""
    out = []
    for line in open(trace):
        p = line.split()
        if not p or p[0] != "W":
            continue
        if float(p[2]) > t_end:
            break
        a = int(p[4], 16)
        if 0xFD000000 <= a < 0xFE000000 and 0x900000 <= a - 0xFD000000 < 0xA00000:
            out.append((a - 0xFD000000, int(p[5], 16)))
    return out


def build(cmds, listing, trace=None):
    ops = []
    stats = {"surf": 0, "w32": 0, "cmd": 0}
    if trace:
        pre = pre_writes(trace, cmds[0]["t"])
        for o, v in pre:
            ops.append(struct.pack("<III", 2, o, v))
        stats["w32"] += len(pre)
        if listing:
            print(f"pre: {len(pre)} FB writes {[(hex(o), hex(v)) for o, v in pre][:6]}")
    for c in cmds:
        if c["n"] not in KEEP:
            continue
        e = element_of(c)
        heap = int.from_bytes(e[4:6], "little")
        unit = e[8]
        req = e[0x14:heap]
        if unit == 0x0A or unit in SKIP_UNITS or c["n"] in SKIP_CMDS:
            continue
        assert req[1] == unit and len(req) >= 0x10, c["n"]
        for off, hx in c["surf"]:
            b = bytes.fromhex(hx)
            lo, hi = off, off + len(b)
            # Cut out the queue/message region; drop #1's 1 MB zero fill (init_locked zeroes it).
            parts = []
            if lo < QUEUE_LO:
                parts.append((lo, b[: min(hi, QUEUE_LO) - lo]))
            if hi > QUEUE_HI:
                s = max(lo, QUEUE_HI)
                parts.append((s, b[s - lo:]))
            for s, pb in parts:
                if s < QUEUE_HI or not any(pb):
                    continue
                if s + len(pb) > SURFACE_LIMIT:
                    raise SystemExit(f"#{c['n']}: surface {s:#x}+{len(pb):#x} beyond the mapped surface")
                ops.append(struct.pack("<III", 1, s, len(pb)) + pb + bytes(-len(pb) % 4))
                stats["surf"] += len(pb)
        writes = [(o, v) for o, v in c["bar0"] if allowed(o) and o & 3 == 0]
        if c["n"] == 1:
            writes = []  # everything before the first command is our own init
        for o, v in writes:
            ops.append(struct.pack("<III", 2, o, v))
        stats["w32"] += len(writes)
        ops.append(struct.pack("<IIII", 3, c["q"], 0, len(req)) + req + bytes(-len(req) % 4))
        stats["cmd"] += 1
        if listing:
            print(f"#{c['n']:3} Q{c['q']} unit {unit:#04x} func {req[2]:#04x} flags {req[0]} len {len(req):#x} "
                  f"writes {len(writes)} {[(hex(o), hex(v)) for o, v in writes][:8]}")
    blob = PERF_MAGIC + struct.pack("<II", 1, len(ops)) + b"".join(ops)
    return blob, stats


def repack(pack, blob):
    assert pack[:8] == MAGIC
    version, count = struct.unpack_from("<II", pack, 8)
    digest = pack[16:48]
    records = []
    for i in range(count):
        base = 48 + 64 * i
        d, bundle, tag, dec, sto, flags, off, _ = struct.unpack_from("<8I", pack, base)
        if d == DESCRIPTOR:
            continue
        records.append(dict(descriptor=d, bundle=bundle, tag=tag, decoded_size=dec, stored_bytes=sto,
                            flags=flags, stored=pack[off: off + sto]))
    records.append(dict(descriptor=DESCRIPTOR, bundle=0, tag=0, decoded_size=len(blob),
                        stored_bytes=len(blob), flags=0, stored=blob))
    header = 48 + 64 * len(records)
    payload = bytearray()
    table = bytearray()
    for r in records:
        while (header + len(payload)) % 8:
            payload.append(0)
        r["offset"] = header + len(payload)
        payload += r["stored"]
        table += struct.pack("<8I", r["descriptor"], r["bundle"], r["tag"], r["decoded_size"],
                             r["stored_bytes"], r["flags"], r["offset"], 0)
        table += hashlib.sha256(r["stored"]).digest()
    return MAGIC + struct.pack("<II", version, len(records)) + digest + bytes(table) + bytes(payload)


def main():
    for a in sys.argv:
        if a.startswith("--skip-units="):
            SKIP_UNITS.update(int(x, 16) for x in a.split("=", 1)[1].split(","))
        if a.startswith("--skip-cmds="):
            SKIP_CMDS.update(int(x) for x in a.split("=", 1)[1].split(","))
    cmds = json.load(open(sys.argv[1]))
    trace = next((a.split("=", 1)[1] for a in sys.argv if a.startswith("--pre-trace=")), None)
    blob, stats = build(cmds, "--list" in sys.argv, trace)
    out = repack(open(sys.argv[2], "rb").read(), blob)
    open(sys.argv[3], "wb").write(out)
    print(f"profile {len(blob)} bytes: {stats['cmd']} commands, {stats['w32']} register writes, "
          f"{stats['surf']} surface bytes; pack {len(out)} bytes sha256 {hashlib.sha256(out).hexdigest()}")


main()
