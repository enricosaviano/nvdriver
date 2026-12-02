#!/usr/bin/env python3
"""Derive a Pascal (sm_61) variant of tools/cuda_parity_suite.c for the P104-100.

- PTX targets sm_70 -> sm_61, NVRTC compute_70 -> compute_61.
- Test 1o (Volta tensor-core WMMA) is skipped: sm_61 has no WMMA, stock fails it too (218).
- Every CHECK prints "@<line> <call>" to stderr before it runs, so a hang shows its call.

Usage: make_suite_sm61.py <in.c> <out.c>
"""
import sys

src = open(sys.argv[1]).read()
src = src.replace(".target sm_70", ".target sm_61").replace("compute_70", "compute_61")

check = '''#define CHECK(expr) do { \\
    fprintf(stderr, "@%d %s\\n", __LINE__, #expr); \\
    CUresult _r = (expr); \\'''
orig = '#define CHECK(expr) do { \\\n    CUresult _r = (expr); \\'
assert src.count(orig) == 1, "CHECK macro not found"
src = src.replace(orig, check)

start = src.index("    CUmodule wmma_mod = NULL;")
end = src.index("    CHECK(cuModuleUnload(wmma_mod));\n") + len("    CHECK(cuModuleUnload(wmma_mod));\n")
src = src[:start] + "    int wmma_shfl_ok = 1; /* sm_61: no WMMA */\n" + src[end:]
open(sys.argv[2], "w").write(src)
