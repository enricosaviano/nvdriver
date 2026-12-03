// Quick throughput probe through the CUDA driver API (dlopen'd libcuda, PTX JIT):
//   - D2D copy bandwidth (cuMemcpyDtoD, 256 MiB x 20)
//   - streaming read+write kernel bandwidth (y = x + 1 over 256 MiB)
//   - FP32 FMA throughput (register-only loop)
// Prints one JSON line. Build: cc -O2 -o perf_probe perf_probe.c -ldl
#include <dlfcn.h>
#include <time.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef int CUresult;
typedef void *CUcontext, *CUmodule, *CUfunction, *CUevent;
typedef uint64_t CUdeviceptr;

static const char PTX[] =
    ".version 6.0\n.target sm_61\n.address_size 64\n"
    ".visible .entry stream_add(.param .u64 x, .param .u64 y, .param .u32 n) {\n"
    "  .reg .u32 %r<8>; .reg .u64 %rd<8>; .reg .f32 %f<4>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [n];\n"
    "  mov.u32 %r2, %ctaid.x; mov.u32 %r3, %ntid.x; mov.u32 %r4, %tid.x;\n"
    "  mad.lo.u32 %r5, %r2, %r3, %r4; mov.u32 %r6, %nctaid.x; mul.lo.u32 %r6, %r6, %r3;\n"
    "LOOP:\n  setp.ge.u32 %p1, %r5, %r1; @%p1 bra DONE;\n"
    "  mul.wide.u32 %rd3, %r5, 4; add.u64 %rd4, %rd1, %rd3; add.u64 %rd5, %rd2, %rd3;\n"
    "  ld.global.f32 %f1, [%rd4]; add.f32 %f2, %f1, 0f3F800000; st.global.f32 [%rd5], %f2;\n"
    "  add.u32 %r5, %r5, %r6; bra LOOP;\nDONE:\n  ret;\n}\n"
    ".visible .entry fma_loop(.param .u64 out, .param .u32 iters) {\n"
    "  .reg .u32 %r<8>; .reg .u64 %rd<4>; .reg .f32 %f<12>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [out]; ld.param.u32 %r1, [iters];\n"
    "  mov.u32 %r2, %tid.x; cvt.rn.f32.u32 %f1, %r2;\n"
    "  mov.f32 %f2, %f1; mov.f32 %f3, %f1; mov.f32 %f4, %f1; mov.f32 %f5, 0f3F7FFFFF; mov.f32 %f6, 0f3A83126F;\n"
    "  mov.u32 %r3, 0;\nL:\n"
    "  fma.rn.f32 %f1, %f1, %f5, %f6; fma.rn.f32 %f2, %f2, %f5, %f6;\n"
    "  fma.rn.f32 %f3, %f3, %f5, %f6; fma.rn.f32 %f4, %f4, %f5, %f6;\n"
    "  fma.rn.f32 %f1, %f1, %f5, %f6; fma.rn.f32 %f2, %f2, %f5, %f6;\n"
    "  fma.rn.f32 %f3, %f3, %f5, %f6; fma.rn.f32 %f4, %f4, %f5, %f6;\n"
    "  add.u32 %r3, %r3, 1; setp.lt.u32 %p1, %r3, %r1; @%p1 bra L;\n"
    "  add.f32 %f1, %f1, %f2; add.f32 %f3, %f3, %f4; add.f32 %f1, %f1, %f3;\n"
    "  mov.u32 %r4, %ctaid.x; mov.u32 %r5, %ntid.x; mad.lo.u32 %r6, %r4, %r5, %r2;\n"
    "  mul.wide.u32 %rd2, %r6, 4; add.u64 %rd3, %rd1, %rd2; st.global.f32 [%rd3], %f1;\n"
    "  ret;\n}\n"
    ".visible .entry clk_probe(.param .u64 out, .param .u32 iters) {\n"
    "  .reg .u32 %r<8>; .reg .u64 %rd<12>; .reg .f32 %f<8>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [out]; ld.param.u32 %r1, [iters];\n"
    "  mov.u64 %rd2, %globaltimer; mov.u64 %rd3, %clock64;\n"
    "  mov.u32 %r2, %tid.x; cvt.rn.f32.u32 %f1, %r2; mov.f32 %f2, 0f3F7FFFFF; mov.f32 %f3, 0f3A83126F;\n"
    "  mov.u32 %r3, 0;\nCL:\n"
    "  fma.rn.f32 %f1, %f1, %f2, %f3; fma.rn.f32 %f1, %f1, %f2, %f3;\n"
    "  add.u32 %r3, %r3, 1; setp.lt.u32 %p1, %r3, %r1; @%p1 bra CL;\n"
    "  mov.u64 %rd4, %globaltimer; mov.u64 %rd5, %clock64;\n"
    "  sub.u64 %rd6, %rd4, %rd2; sub.u64 %rd7, %rd5, %rd3;\n"
    "  mov.u32 %r4, %ctaid.x; or.b32 %r5, %r4, %r2; setp.ne.u32 %p1, %r5, 0; @%p1 bra CD;\n"
    "  st.global.u64 [%rd1], %rd6; st.global.u64 [%rd1+8], %rd7; st.global.f32 [%rd1+16], %f1;\n"
    "CD:\n  ret;\n}\n"
    ".visible .entry rand_gather(.param .u64 x, .param .u64 y, .param .u32 mask, .param .u32 iters) {\n"
    "  .reg .u32 %r<12>; .reg .u64 %rd<8>; .reg .f32 %f<4>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [mask]; ld.param.u32 %r2, [iters];\n"
    "  mov.u32 %r3, %ctaid.x; mov.u32 %r4, %ntid.x; mov.u32 %r5, %tid.x; mad.lo.u32 %r6, %r3, %r4, %r5;\n"
    "  mul.lo.u32 %r7, %r6, -1640531535; mov.f32 %f1, 0f00000000; mov.u32 %r8, 0;\nGL:\n"
    "  mul.lo.u32 %r7, %r7, 1664525; add.u32 %r7, %r7, 1013904223; and.b32 %r9, %r7, %r1;\n"
    "  mul.wide.u32 %rd3, %r9, 4; add.u64 %rd4, %rd1, %rd3; ld.global.cg.f32 %f2, [%rd4]; add.f32 %f1, %f1, %f2;\n"
    "  add.u32 %r8, %r8, 1; setp.lt.u32 %p1, %r8, %r2; @%p1 bra GL;\n"
    "  mul.wide.u32 %rd5, %r6, 4; add.u64 %rd6, %rd2, %rd5; st.global.f32 [%rd6], %f1;\n"
    "  ret;\n}\n"
    // pattern fill / check: x[i] = hash(i ^ seed); check counts mismatches into *errs
    ".visible .entry pat_fill(.param .u64 x, .param .u32 n, .param .u32 seed) {\n"
    "  .reg .u32 %r<12>; .reg .u64 %rd<6>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u32 %r1, [n]; ld.param.u32 %r10, [seed];\n"
    "  mov.u32 %r2, %ctaid.x; mov.u32 %r3, %ntid.x; mov.u32 %r4, %tid.x; mad.lo.u32 %r5, %r2, %r3, %r4;\n"
    "  mov.u32 %r6, %nctaid.x; mul.lo.u32 %r6, %r6, %r3;\nFL:\n  setp.ge.u32 %p1, %r5, %r1; @%p1 bra FD;\n"
    "  xor.b32 %r7, %r5, %r10; mul.lo.u32 %r7, %r7, -1640531535; shr.u32 %r8, %r7, 15; xor.b32 %r7, %r7, %r8;\n"
    "  mul.wide.u32 %rd2, %r5, 4; add.u64 %rd3, %rd1, %rd2; st.global.u32 [%rd3], %r7;\n"
    "  add.u32 %r5, %r5, %r6; bra FL;\nFD:\n  ret;\n}\n"
    ".visible .entry pat_check(.param .u64 x, .param .u32 n, .param .u32 seed, .param .u64 errs) {\n"
    "  .reg .u32 %r<12>; .reg .u64 %rd<6>; .reg .pred %p<3>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u32 %r1, [n]; ld.param.u32 %r10, [seed]; ld.param.u64 %rd5, [errs];\n"
    "  mov.u32 %r2, %ctaid.x; mov.u32 %r3, %ntid.x; mov.u32 %r4, %tid.x; mad.lo.u32 %r5, %r2, %r3, %r4;\n"
    "  mov.u32 %r6, %nctaid.x; mul.lo.u32 %r6, %r6, %r3; mov.u32 %r11, 0;\nKL:\n  setp.ge.u32 %p1, %r5, %r1; @%p1 bra KD;\n"
    "  xor.b32 %r7, %r5, %r10; mul.lo.u32 %r7, %r7, -1640531535; shr.u32 %r8, %r7, 15; xor.b32 %r7, %r7, %r8;\n"
    "  mul.wide.u32 %rd2, %r5, 4; add.u64 %rd3, %rd1, %rd2; ld.global.cg.u32 %r9, [%rd3];\n"
    "  setp.ne.u32 %p2, %r9, %r7; @%p2 add.u32 %r11, %r11, 1;\n"
    "  add.u32 %r5, %r5, %r6; bra KL;\nKD:\n  setp.eq.u32 %p1, %r11, 0; @%p1 bra KR;\n"
    "  atom.global.add.u32 %r9, [%rd5], %r11;\nKR:\n  ret;\n}\n";

#define L(name) name = dlsym(lib, #name)
#define C(x) do { CUresult r_ = (x); if (r_) { printf("{\"error\":\"%s\",\"rc\":%d}\n", #x, r_); return 1; } } while (0)

static double now_s(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }

int main(void) {
    void *lib = dlopen("libcuda.so.1", RTLD_NOW);
    if (!lib) return 2;
    CUresult (*cuInit)(unsigned), (*cuDeviceGet)(int *, int), (*cuCtxCreate_v2)(CUcontext *, unsigned, int);
    CUresult (*cuMemAlloc_v2)(CUdeviceptr *, size_t), (*cuMemcpyDtoD_v2)(CUdeviceptr, CUdeviceptr, size_t);
    CUresult (*cuMemsetD32_v2)(CUdeviceptr, unsigned, size_t), (*cuModuleLoadData)(CUmodule *, const void *);
    CUresult (*cuModuleGetFunction)(CUfunction *, CUmodule, const char *);
    CUresult (*cuLaunchKernel)(CUfunction, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, void *, void **, void **);
    CUresult (*cuEventCreate)(CUevent *, unsigned), (*cuEventRecord)(CUevent, void *), (*cuEventSynchronize)(CUevent);
    CUresult (*cuEventElapsedTime)(float *, CUevent, CUevent), (*cuCtxSynchronize)(void);
    CUresult (*cuMemcpyDtoH_v2)(void *, CUdeviceptr, size_t), (*cuMemcpyHtoD_v2)(CUdeviceptr, const void *, size_t);
    CUresult (*cuMemAllocHost_v2)(void **, size_t);
    L(cuMemcpyHtoD_v2); L(cuMemAllocHost_v2);
    L(cuInit); L(cuDeviceGet); L(cuCtxCreate_v2); L(cuMemAlloc_v2); L(cuMemcpyDtoD_v2); L(cuMemsetD32_v2);
    L(cuModuleLoadData); L(cuModuleGetFunction); L(cuLaunchKernel); L(cuEventCreate); L(cuEventRecord);
    L(cuEventSynchronize); L(cuEventElapsedTime); L(cuCtxSynchronize); L(cuMemcpyDtoH_v2);
    int dev; CUcontext ctx; CUmodule mod; CUfunction fs, ff, fc, fg, fpf, fpc; CUevent a, b; float ms;
    C(cuInit(0)); C(cuDeviceGet(&dev, 0)); C(cuCtxCreate_v2(&ctx, 0, dev));
    C(cuModuleLoadData(&mod, PTX)); C(cuModuleGetFunction(&fs, mod, "stream_add")); C(cuModuleGetFunction(&ff, mod, "fma_loop"));
    C(cuModuleGetFunction(&fc, mod, "clk_probe"));
    C(cuModuleGetFunction(&fg, mod, "rand_gather"));
    C(cuModuleGetFunction(&fpf, mod, "pat_fill")); C(cuModuleGetFunction(&fpc, mod, "pat_check"));
    C(cuEventCreate(&a, 0)); C(cuEventCreate(&b, 0));
    const char *mb = getenv("PROBE_MB");  // buffer size per array (x, y), default 256 MiB
    const size_t sz = (size_t)(mb ? atoi(mb) : 256) << 20; unsigned n = (unsigned)(sz / 4);
    CUdeviceptr x, y, o;
    C(cuMemAlloc_v2(&x, sz)); C(cuMemAlloc_v2(&y, sz)); C(cuMemAlloc_v2(&o, 15 * 64 * 256 * 4));
    C(cuMemsetD32_v2(x, 0x3f800000, n)); C(cuCtxSynchronize());
    // VRAM integrity: hash pattern in x, 20 D2D copies to y (the bandwidth loop below), then
    // y and x are checked; plus a fill/check round over y itself with another seed.
    unsigned seed = 0x5eed1234, seed2 = 0xa5a5f00d; void *pf0[] = {&x, &n, &seed};
    C(cuLaunchKernel(fpf, 15 * 32, 1, 1, 256, 1, 1, 0, 0, pf0, 0)); C(cuCtxSynchronize());
    // warm up
    C(cuMemcpyDtoD_v2(y, x, sz)); C(cuCtxSynchronize());
    C(cuEventRecord(a, 0));
    for (int i = 0; i < 20; i++) C(cuMemcpyDtoD_v2(y, x, sz));
    C(cuEventRecord(b, 0)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double d2d = 2.0 * 20 * sz / (ms * 1e6);
    unsigned errs = 0; CUdeviceptr de = o; C(cuMemsetD32_v2(de, 0, 1));
    void *pc0[] = {&y, &n, &seed, &de}; void *pc1[] = {&x, &n, &seed, &de};
    C(cuLaunchKernel(fpc, 15 * 32, 1, 1, 256, 1, 1, 0, 0, pc0, 0));
    C(cuLaunchKernel(fpc, 15 * 32, 1, 1, 256, 1, 1, 0, 0, pc1, 0));
    void *pf1[] = {&y, &n, &seed2}; void *pc2[] = {&y, &n, &seed2, &de};
    for (int i = 0; i < 4; i++) {
        C(cuLaunchKernel(fpf, 15 * 32, 1, 1, 256, 1, 1, 0, 0, pf1, 0));
        C(cuLaunchKernel(fpc, 15 * 32, 1, 1, 256, 1, 1, 0, 0, pc2, 0));
    }
    C(cuCtxSynchronize()); C(cuMemcpyDtoH_v2(&errs, de, 4));
    void *ps[] = {&x, &y, &n};
    C(cuLaunchKernel(fs, 15 * 32, 1, 1, 256, 1, 1, 0, 0, ps, 0)); C(cuCtxSynchronize());
    C(cuEventRecord(a, 0));
    for (int i = 0; i < 20; i++) C(cuLaunchKernel(fs, 15 * 32, 1, 1, 256, 1, 1, 0, 0, ps, 0));
    C(cuEventRecord(b, 0)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double kbw = 2.0 * 20 * sz / (ms * 1e6);
    unsigned iters = 20000; void *pf[] = {&o, &iters};
    C(cuLaunchKernel(ff, 15 * 64, 1, 1, 256, 1, 1, 0, 0, pf, 0)); C(cuCtxSynchronize());
    C(cuEventRecord(a, 0));
    C(cuLaunchKernel(ff, 15 * 64, 1, 1, 256, 1, 1, 0, 0, pf, 0));
    C(cuEventRecord(b, 0)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double gflops = 2.0 * 8 * iters * (15.0 * 64 * 256) / (ms * 1e6);
    // SM clock under full load: clock64 ticks of block 0 / globaltimer ns over ~0.5 s.
    unsigned citers = 4000000; void *pc[] = {&o, &citers}; uint64_t cr[3] = {0, 0, 0};
    C(cuLaunchKernel(fc, 15 * 64, 1, 1, 256, 1, 1, 0, 0, pc, 0)); C(cuCtxSynchronize());
    C(cuMemcpyDtoH_v2(cr, o, 24));
    double sm_mhz = cr[0] ? 1e3 * (double)cr[1] / (double)cr[0] : 0;
    // Random 4-byte loads over the largest power-of-two prefix of x (TLB / DRAM page behaviour).
    unsigned gmask = (1u << (31 - __builtin_clz(n))) - 1, giters = 256; void *pg[] = {&x, &y, &gmask, &giters};
    C(cuLaunchKernel(fg, 15 * 64, 1, 1, 256, 1, 1, 0, 0, pg, 0)); C(cuCtxSynchronize());
    C(cuEventRecord(a, 0));
    C(cuLaunchKernel(fg, 15 * 64, 1, 1, 256, 1, 1, 0, 0, pg, 0));
    C(cuEventRecord(b, 0)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double gloads = (double)giters * 15 * 64 * 256 / (ms * 1e3);
    // PCIe: 32 MiB pinned host buffer, 4 copies each way.
    void *hb; size_t hs = 32u << 20; double t0, h2d, d2h;
    // pageable 513 KiB D2H, as llama.cpp copies a Llama-3 logits row per token
    size_t ls = 128256 * 4; void *pb = malloc(ls); double dpage;
    C(cuMemcpyDtoH_v2(pb, x, ls));
    t0 = now_s(); for (int i = 0; i < 200; i++) C(cuMemcpyDtoH_v2(pb, x, ls)); dpage = (now_s() - t0) / 200 * 1e6;
    C(cuMemAllocHost_v2(&hb, hs)); C(cuMemcpyHtoD_v2(x, hb, hs));
    t0 = now_s(); for (int i = 0; i < 4; i++) C(cuMemcpyHtoD_v2(x, hb, hs)); h2d = 4.0 * hs / (now_s() - t0) / 1e9;
    t0 = now_s(); for (int i = 0; i < 4; i++) C(cuMemcpyDtoH_v2(hb, x, hs)); d2h = 4.0 * hs / (now_s() - t0) / 1e9;
    printf("{\"d2d_GBps\":%.1f,\"kernel_rw_GBps\":%.1f,\"fma_GFLOPS\":%.0f,\"sm_MHz\":%.0f,\"clk_window_ms\":%.0f,\"rand_Mloads_s\":%.0f,\"vram_errors\":%u,\"h2d_GBps\":%.2f,\"d2h_GBps\":%.2f,\"d2h_513k_pageable_us\":%.0f}\n",
           d2d, kbw, gflops, sm_mhz, cr[0] / 1e6, gloads, errs, h2d, d2h, dpage);
    return 0;
}
