#!/usr/bin/env python3
"""Extract the packed GP104 (P104-100, chipHAL 0x1f) firmware payloads from the 580.178.04 driver.

Same container format and parser as tools/extract_gv100_firmware.py. The record list is the GV100
list mapped to GP104 through the HAL getters: for every GV100 record, the getter that returns it
sits in an NVOC slot; the function GP104 places in the same slot returns the GP104 record
(local Ghidra helper `nvocdump`, analysis/gp104-580/firmware-getters.json). Records whose GP104 getter
returns 0 (NVDEC HS alternate bundle, NVLink MINION) do not exist on GP104.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OBJECT = Path("/usr/src/nvidia-srv-580.178.04/nvidia/nv-kernel.o_binary")
DIGEST = "5269a23ffba19a17fe16f076463e7ad4151254659441d1711bee6c6221ff6f4b"
MAGIC = b"NVRSFW01"
# ACR/SEC2 tagged bundles: _nv005947rm +0x1f0 (_nv016888rm), +0x2a0 (_nv016881rm), +0x2d0
# (_nv016852rm), +0x2e0 (_nv016843rm), +0x358/+0x360 (shared), SEC2 _nv006010rm +0x3a0 (shared).
BUNDLES = (0x1143150, 0x1141f08, 0x11413c0, 0x11410e8, 0x1140830, 0x11407a0, 0x11401d8)
# GR netlist (_nv032828rm), FECS/GPCCS images, signatures and bootloaders (_nv005875rm/_nv005879rm
# slots), the shared _nv027605rm record, and the PMU HS boot loader code (bundle 0x11432e0 tag 0x23).
DIRECT = (0x11484f8, 0x1148cc0, 0x1148e10, 0x11493f8, 0x1149e60, 0x114a568, 0x11492f0, 0x114a478,
          0x114fb18)
# NVDEC HS image (_nv018229rm), PMU LS (_nv052098rm), SEC2 LS (_nv055720rm).
LATER_BUNDLES = (0x1146f18, 0x1143768, 0x11404c8)
# NVDEC LS image/descriptor/signature (_nv018327/301/350rm), PMU LS signature (_nv052124rm).
LATER_DIRECT = (0x1147160, 0x1147130, 0x11475e0, 0x114b120)
# PMU HS boot loader header (bundle 0x11432e0 tag 0x12; _nv006035rm +0x370 is shared with GV100).
UNLOAD_DIRECT = (0x114fb00,)
# NVENC (_nv046336rm, _nv046326rm). The P104-100 reportedly has NVENC fused off; kept for parity.
MSENC_DIRECT = (0x114aca0, 0x114add8)

parser = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawTextHelpFormatter)
parser.add_argument("--rm-object", type=Path, default=DEFAULT_OBJECT)
parser.add_argument("--out", type=Path,
                    default=ROOT / "target/firmware/nvidia-rs/580.178.04/gp104.fw")
parser.add_argument("--manifest", type=Path,
                    default=ROOT / "reports/gp104-firmware-pack.json")
parser.add_argument("--check", action="store_true",
                    help="fail if the existing container or manifest would change")
arguments = parser.parse_args()

source = arguments.rm_object.read_bytes()
if hashlib.sha256(source).hexdigest() != DIGEST:
    raise SystemExit("the kernel object is not the 580.178.04 build this list was recovered from")
e_shoff, = struct.unpack_from("<Q", source, 40)
e_shentsize, e_shnum, e_shstrndx = struct.unpack_from("<HHH", source, 58)
def _sh(idx):
    return struct.unpack_from("<IIQQQQIIQQ", source, e_shoff + idx * e_shentsize)
shstr_off = _sh(e_shstrndx)[4]
secs = {}
for idx in range(e_shnum):
    s = _sh(idx)
    end = source.index(b"\0", shstr_off + s[0])
    secs[source[shstr_off + s[0]:end].decode()] = (idx, s)
_, symtab = secs[".symtab"]
sym_off, sym_ent = symtab[4], symtab[9]
regions = {}
for name, base in ((".data", 0x00f7e890), (".rodata", 0x0111d660)):
    idx, s = secs[name]
    regions[idx] = (base, source[s[4]:s[4] + s[5]])
pointers = {}
for rname, tname in ((".rela.data", ".data"), (".rela.rodata", ".rodata")):
    _, rs = secs[rname]
    tidx, _ = secs[tname]
    tbase = regions[tidx][0]
    for off in range(rs[4], rs[4] + rs[5], rs[9]):
        r_off, r_info, r_add = struct.unpack_from("<QQq", source, off)
        if (r_info & 0xffffffff) == 1:
            r_sym = r_info >> 32
            _, _, _, st_shndx, st_val, _ = struct.unpack_from("<IBBHQQ", source, sym_off + r_sym * sym_ent)
            if st_shndx in regions:
                pointers[tbase + r_off] = regions[st_shndx][0] + st_val + r_add


def read(address, length):
    for base, data in regions.values():
        if base <= address and address + length <= base + len(data):
            return bytes(data[address - base:address - base + length])
    raise SystemExit(f"{address:#x}+{length:#x} is outside the object's data sections")


def word(address):
    return struct.unpack("<I", read(address, 4))[0]


def descriptor(offset, bundle=0, tag=0):
    decoded_size, stored_bytes = word(offset), word(offset + 4)
    flags = word(offset + 0x10)
    stored = read(pointers[offset + 8], stored_bytes)
    if flags & 1:
        inflater = zlib.decompressobj(-15)
        decoded = inflater.decompress(stored)
        consumed = stored_bytes - len(inflater.unused_data)
    else:
        decoded, consumed = stored, stored_bytes
    # The original pads primary outputs to 256 bytes; only the prefix is produced here.
    if len(decoded) > decoded_size:
        raise SystemExit(f"descriptor {offset:#x} decodes past its declared size")
    return {"descriptor": offset, "bundle": bundle, "tag": tag, "decoded_size": decoded_size,
            "stored_bytes": stored_bytes, "flags": flags, "stored": stored,
            "consumed": consumed, "produced": len(decoded),
            "decoded_sha256": hashlib.sha256(decoded).hexdigest()}


records = []
seen = {}
for bundle in BUNDLES:
    for index in range(word(bundle)):
        entry = bundle + 8 + 16 * index
        record = descriptor(pointers[entry + 8], bundle, word(entry))
        records.append(record)
        seen[record["descriptor"]] = record
for offset in DIRECT:
    if offset not in seen:
        records.append(descriptor(offset))
        seen[offset] = records[-1]
for bundle in LATER_BUNDLES:
    for index in range(word(bundle)):
        entry = bundle + 8 + 16 * index
        if pointers[entry + 8] in seen:
            raise SystemExit(f"bundle {bundle:#x} repeats descriptor {pointers[entry + 8]:#x}")
        records.append(descriptor(pointers[entry + 8], bundle, word(entry)))
        seen[records[-1]["descriptor"]] = records[-1]
for offset in LATER_DIRECT:
    if offset in seen:
        raise SystemExit(f"descriptor {offset:#x} is already selected")
    records.append(descriptor(offset))
    seen[offset] = records[-1]

for offset in UNLOAD_DIRECT:
    if offset in seen:
        raise SystemExit(f"descriptor {offset:#x} is already selected")
    records.append(descriptor(offset))
    seen[offset] = records[-1]
for offset in MSENC_DIRECT:
    if offset in seen:
        raise SystemExit(f"descriptor {offset:#x} is already selected")
    records.append(descriptor(offset))
    seen[offset] = records[-1]
if [pointers[0x11432e0 + 8 + 16 * index + 8] for index in range(word(0x11432e0))] != [
        0x114fb00, 0x114fb18] or [word(0x11432e0 + 8 + 16 * index) for index in range(2)] != [
            0x12, 0x23]:
    raise SystemExit("bundle 0x11432e0 is not the PMU boot loader pair")

header = 48 + 64 * len(records)
payload = bytearray()
table = bytearray()
for record in records:
    while (header + len(payload)) % 8:
        payload.append(0)
    record["offset"] = header + len(payload)
    payload += record["stored"]
    table += struct.pack("<8I", record["descriptor"], record["bundle"], record["tag"],
                         record["decoded_size"], record["stored_bytes"], record["flags"],
                         record["offset"], 0)
    table += hashlib.sha256(record["stored"]).digest()
container = (MAGIC + struct.pack("<II", 1, len(records)) + bytes.fromhex(DIGEST) + bytes(table)
             + bytes(payload))
manifest = {
    "source_sha256": DIGEST,
    "container": "nvidia-rs/580.178.04/gp104.fw",
    "container_bytes": len(container),
    "container_sha256": hashlib.sha256(container).hexdigest(),
    "scope": "Stored bytes of the selected packed firmware descriptors, copied unchanged from "
             "the original kernel object's read-only data. Payloads remain packed and their "
             "authenticity is established only by the GPU.",
    "records": [{key: (f"{value:#x}" if key in ("descriptor", "bundle", "tag", "flags") else value)
                 for key, value in record.items() if key != "stored"}
                | {"stored_sha256": hashlib.sha256(record["stored"]).hexdigest()}
                for record in records],
}
manifest_text = json.dumps(manifest, indent=1) + "\n"
if arguments.check:
    if (not arguments.out.exists() or arguments.out.read_bytes() != container
            or arguments.manifest.read_text() != manifest_text):
        raise SystemExit("the firmware container or manifest is stale")
else:
    arguments.out.parent.mkdir(parents=True, exist_ok=True)
    arguments.out.write_bytes(container)
    arguments.manifest.write_text(manifest_text)
print(f"{len(records)} records, {len(container)} bytes, sha256 {manifest['container_sha256']}")
