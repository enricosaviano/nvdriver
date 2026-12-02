#!/usr/bin/env python3
"""Write src/nvidia/src/gpu/clock_gating_tables_gp104.rs from the 580.178.04 kernel object.

GP104 (chipHAL 0x1f) binds different GPU-object clock-gating functions than GV100 (emulated
constructor trace, pf_constructor_metadata_gp104.rs):
  GPU+740 _nv030421rm: _nv030556rm(.., &DAT_00fc3c80, 0x12, ..)   BLCG descriptors
  GPU+748 _nv030726rm: _nv030732rm(.., &DAT_00fc4880, 0x15, ..)   SLCG descriptors
  GPU+750 _nv030518rm: (id, engine) pairs at 0x05dfe4c0, 0x12 entries, first id 0x400000
  GPU+758 _nv030890rm, GPU+760 _nv030901rm: return 0 (GV100 _nv030891rm/_nv030902rm do not)
  GPU+5c8, GPU+768: same functions as GV100.
Ghidra addresses map to section offsets as .data = addr - 0xf7e880, .rodata = addr - 0x111d660
(the GV100 constants of tools/check_gpu_clock_gating_binary.py convert the same way).
Descriptor layout and parsing are those of tools/check_gpu_clock_gating_binary.py.

Usage: gen_gp104_clock_gating_tables.py --rm-object <nv-kernel.o_binary> [--check]
"""
import argparse
import hashlib
from pathlib import Path
import struct

from elftools.elf.elffile import ELFFile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "src/nvidia/src/gpu/clock_gating_tables_gp104.rs"
DIGEST = "5269a23ffba19a17fe16f076463e7ad4151254659441d1711bee6c6221ff6f4b"
DATA_BASE, RODATA_BASE = 0xF7E880, 0x111D660
BLCG_AT, BLCG_COUNT = 0xFC3C80 - DATA_BASE, 0x12
SLCG_AT, SLCG_COUNT = 0xFC4880 - DATA_BASE, 0x15
ENGINES_AT, ENGINES_COUNT = 0x5DFE4C0 - RODATA_BASE, 0x12

ap = argparse.ArgumentParser()
ap.add_argument("--rm-object", type=Path, required=True)
ap.add_argument("--check", action="store_true")
args = ap.parse_args()
assert hashlib.sha256(args.rm_object.read_bytes()).hexdigest() == DIGEST

with args.rm_object.open("rb") as stream:
    elf = ELFFile(stream)
    symbols = list(elf.get_section_by_name(".symtab").iter_symbols())
    data = bytes(elf.get_section_by_name(".data").data())
    data_section = elf.get_section_index(".data")
    rodata = elf.get_section_by_name(".rodata")
    stream.seek(rodata["sh_offset"] + ENGINES_AT)
    engine_bytes = stream.read(8 * ENGINES_COUNT)
    data_relocations = {r["r_offset"]: (r["r_info_type"], r["r_info_sym"], r["r_addend"])
                        for r in elf.get_section_by_name(".rela.data").iter_relocations()}


def descriptors(at, count, width):
    tables = []
    for index in range(count):
        offset = at + 24 * index
        ident, pad, pointer, length, tail = struct.unpack_from("<IIQII", data, offset)
        kind, symbol, addend = data_relocations[offset + 8]
        assert (kind, pad, pointer, tail) == (1, 0, 0, 0), hex(offset)
        assert symbols[symbol]["st_shndx"] == data_section and symbols[symbol]["st_value"] == 0
        words = struct.unpack_from(f"<{length * width}I", data, addend)
        tables.append((ident, [words[i:i + width] for i in range(0, len(words), width)]))
    return tables


BLCG = descriptors(BLCG_AT, BLCG_COUNT, 2)
SLCG = descriptors(SLCG_AT, SLCG_COUNT, 3)
ENGINES = [struct.unpack_from("<II", engine_bytes, 8 * i) for i in range(ENGINES_COUNT)]
assert ENGINES[0][0] == 0x400000


def rows(tables):
    return "".join(
        f"    (\n        {ident:#x},\n        &[\n" + "".join(
            "            (" + ", ".join(f"{w:#x}" for w in row) + "),\n" for row in entries)
        + "        ],\n    ),\n" for ident, entries in tables)


text = (
    "//! Clock-gating tables of the GP104 GPU object, copied from the .data and .rodata of the\n"
    "//! original 580.178.04 object by tools/gen_gp104_clock_gating_tables.py. Do not edit by hand.\n"
    "//! Same layout as clock_gating_tables.rs (GV100).\n"
    "use super::clock_gating_tables::Table;\n\n"
    f"/// The {BLCG_COUNT:#x} descriptors _nv030421rm (GPU+740 on GP104) searches.\n"
    "#[rustfmt::skip]\npub const BLCG: &[Table<(u32, u32)>] = &[\n" + rows(BLCG) + "];\n\n"
    f"/// The {SLCG_COUNT:#x} descriptors _nv030726rm (GPU+748 on GP104) searches.\n"
    "#[rustfmt::skip]\npub const SLCG: &[Table<(u32, u32, u32)>] = &[\n" + rows(SLCG) + "];\n\n"
    f"/// The {ENGINES_COUNT:#x} (table identifier, engine descriptor) pairs _nv030518rm (GPU+750 on GP104) searches.\n"
    "#[rustfmt::skip]\npub const ENGINE_DESCRIPTORS: &[(u32, u32)] = &[\n"
    + "".join(f"    ({a:#x}, {b:#x}),\n" for a, b in ENGINES) + "];\n")
if args.check:
    assert OUT.read_text() == text, "clock_gating_tables_gp104.rs is stale"
else:
    OUT.write_text(text)
print(f"BLCG {len(BLCG)} SLCG {len(SLCG)} engines {len(ENGINES)}; "
      f"2000-key BLCG {[t for t in BLCG if t[0] == 0x2000]}")
