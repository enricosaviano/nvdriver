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
       [--skip-units=3,6] [--skip-cmds=12,13]  (bisection; --skip-cmds applies to every stream)
       [--oc-skip=206,207]  (drop these command numbers only inside the sections 5-9)
       [--boost|--cool|--down|--up=<stream.json>:<first>-<last>]  (perf-step sections 1-4:
        top GPU-boost step, thermal fallback step, P0->P8, P8->P0; repeatable)
       [--pre-trace=<stock mmiotrace>]  (prepend RM's FB pad/VREF bank writes made before the PMU)
       [--tune|--oc-boost|--oc-cool|--oc-down|--oc-up=<stream.json>:<a>-<b>]  (sections 5-9:
        stock's NVML overclock settings and the overclocked perf steps, used with gp104_oc=1)
       [--gpc2clk=<kHz>]  (overclock: replace the top boost step's GPC2CLK 3796000 kHz in the
        boost-section CLK f0b / PERF f0a requests; the voltage stays 1062.5 mV)
       [--power-limit=<mW>]  (replace the 180000 mW power-policy limits in #9's PMGR payload;
        capped at the VBIOS maximum 217000 mW stored next to them)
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
OC_SKIP = set()  # --oc-skip: command numbers dropped only inside sections 5-9
BOOST_GPC2CLK = 3796000  # [O] pmu-stream-boost.json #316 (CLK f0b word 6) and #321 (PERF f0a word 5)
GPC2CLK = None
POWER_LIMIT = None
PL_OFFSETS = (0x1C170, 0x1C174, 0x1C17C)  # [O] #9 surface: 180000 mW limits; 0x1c15c = max 217000
PL_MAX = 217000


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


PRE_STATE_T = 9.4  # stock trace: RM state load (clk/therm/FB init) at 9.436..9.443 s


def pre_writes(trace, t_end):
    """RM's own writes before the PMU boots ([O]): the FB pad/VREF per-pstate banks (selected
    through 0x9a08e0 / 0x9a065c) the memory-clock switch to P0 trains with, and the clock /
    thermal settings of its state load (0x1371c8, 0x137c00, 0x137450, 0x206b8, 0x10ecc0)."""
    out = []
    for line in open(trace):
        p = line.split()
        if not p or p[0] != "W":
            continue
        if float(p[2]) > t_end:
            break
        a = int(p[4], 16) - 0xFD000000
        if not 0 <= a < 0x1000000:
            continue
        # FB pads: the whole pre-PMU history. Clock/therm/FB-power: RM's state load right
        # before the PMU (t >= PRE_STATE_T; the earlier ones are its devinit-time mux setup).
        late = float(p[2]) >= PRE_STATE_T and (0x130000 <= a < 0x140000 or 0x20000 <= a < 0x21000
                                                or 0x10E000 <= a < 0x10F000)
        if 0x900000 <= a < 0xA00000 or late:
            out.append((a, int(p[5], 16)))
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
        if "section" in c:
            ops.append(struct.pack("<II", 4, c["section"]))
            if listing:
                print(f"-- section {c['section']}")
            continue
        if c.get("boost"):
            pass
        elif c["n"] not in KEEP:
            continue
        e = element_of(c)
        heap = int.from_bytes(e[4:6], "little")
        unit = e[8]
        req = e[0x14:heap]
        if unit == 0x0A or unit in SKIP_UNITS or c["n"] in SKIP_CMDS:
            continue
        if c.get("section_id", 0) >= 5 and c["n"] in OC_SKIP:
            continue
        assert req[1] == unit and len(req) >= 0x10, c["n"]
        if GPC2CLK and c.get("boost"):
            w = bytearray(req)
            for i in ((6,) if unit == 0x0D and req[2] == 0x0B else (5,) if unit == 0x13 and req[2] == 0x0A else ()):
                if struct.unpack_from("<I", w, 4 * i)[0] == BOOST_GPC2CLK:
                    struct.pack_into("<I", w, 4 * i, GPC2CLK)
            req = bytes(w)
        for off, hx in c["surf"]:
            b = bytes.fromhex(hx)
            if POWER_LIMIT and c["n"] == 9 and not c.get("boost"):
                b = bytearray(b)
                for o in PL_OFFSETS:
                    if off <= o < off + len(b):
                        assert struct.unpack_from("<I", b, o - off)[0] == 180000, hex(o)
                        assert struct.unpack_from("<I", b, 0x1C15C - off)[0] == PL_MAX
                        struct.pack_into("<I", b, o - off, POWER_LIMIT)
                b = bytes(b)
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
                if s + len(pb) > SURFACE_LIMIT and c.get("boost"):
                    continue  # the load-time stream also writes CUDA buffers past the surface
                if s + len(pb) > SURFACE_LIMIT:
                    raise SystemExit(f"#{c['n']}: surface {s:#x}+{len(pb):#x} beyond the mapped surface")
                ops.append(struct.pack("<III", 1, s, len(pb)) + pb + bytes(-len(pb) % 4))
                stats["surf"] += len(pb)
        writes = [(o, v) for o, v in c["bar0"] if allowed(o) and o & 3 == 0
                  and not (c.get("boost") and 0x88000 <= o < 0x8C000)]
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
        if a.startswith("--oc-skip="):
            OC_SKIP.update(int(x) for x in a.split("=", 1)[1].split(","))
        if a.startswith("--gpc2clk="):
            global GPC2CLK
            GPC2CLK = int(a.split("=", 1)[1])
            assert 3000000 <= GPC2CLK <= 4300000, "GPC2CLK out of range"
        if a.startswith("--power-limit="):
            global POWER_LIMIT
            POWER_LIMIT = int(a.split("=", 1)[1])
            assert 90000 <= POWER_LIMIT <= PL_MAX, "power limit outside the VBIOS range"
    cmds = json.load(open(sys.argv[1]))
    trace = next((a.split("=", 1)[1] for a in sys.argv if a.startswith("--pre-trace=")), None)
    # Sections (perf_profile::SECTION_*): --boost / --cool / --down / --up=<stream.json>:<a>-<b>,
    # repeatable; each appends recorded perf-change commands to that section.
    names = {"--boost=": 1, "--cool=": 2, "--down=": 3, "--up=": 4, "--tune=": 5,
             "--oc-boost=": 6, "--oc-cool=": 7, "--oc-down=": 8, "--oc-up=": 9}
    sections = {}
    for a in sys.argv:
        for prefix, sid in names.items():
            if a.startswith(prefix):
                path, span = a[len(prefix):].rsplit(":", 1)
                lo, hi = (int(x) for x in span.split("-"))
                sections.setdefault(sid, []).extend(
                    dict(c, boost=True, section_id=sid) for c in json.load(open(path))
                    if lo <= c["n"] <= hi)
    for sid in sorted(sections):
        cmds = cmds + [{"section": sid}] + sections[sid]
    blob, stats = build(cmds, "--list" in sys.argv, trace)
    out = repack(open(sys.argv[2], "rb").read(), blob)
    open(sys.argv[3], "wb").write(out)
    print(f"profile {len(blob)} bytes: {stats['cmd']} commands, {stats['w32']} register writes, "
          f"{stats['surf']} surface bytes; pack {len(out)} bytes sha256 {hashlib.sha256(out).hexdigest()}")


main()
