// Kernel-launch overhead probe through the CUDA driver API (dlopen'd libcuda, PTX JIT):
//   - empty kernel: CPU launch rate on a stream, GPU time per launch, launch+sync round trip
//   - empty kernel and a small read kernel (1.75 MiB, like a 1024x3072 q4_K mat-vec) as a
//     1000/200-node CUDA graph: GPU time per node
// Prints one JSON line. Build: cc -O2 -o launch_probe launch_probe.c -ldl
#include <dlfcn.h>
#include <time.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef int CUresult;
typedef void *CUcontext, *CUmodule, *CUfunction, *CUevent, *CUstream, *CUgraph, *CUgraphExec;
typedef uint64_t CUdeviceptr;

static const char PTX[] =
    ".version 6.0\n.target sm_61\n.address_size 64\n"
    ".visible .entry empty() { ret; }\n"
    // y[block] = sum over the block's slice of x (n words, grid-stride per block)
    ".visible .entry rsum(.param .u64 x, .param .u64 y, .param .u32 n) {\n"
    "  .reg .u32 %r<10>; .reg .u64 %rd<8>; .reg .f32 %f<4>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [n];\n"
    "  mov.u32 %r2, %ctaid.x; mov.u32 %r3, %ntid.x; mov.u32 %r4, %tid.x; mad.lo.u32 %r5, %r2, %r3, %r4;\n"
    "  mov.u32 %r6, %nctaid.x; mul.lo.u32 %r6, %r6, %r3; mov.f32 %f1, 0f00000000;\nRL:\n"
    "  setp.ge.u32 %p1, %r5, %r1; @%p1 bra RD;\n"
    "  mul.wide.u32 %rd3, %r5, 4; add.u64 %rd4, %rd1, %rd3; ld.global.cg.f32 %f2, [%rd4]; add.f32 %f1, %f1, %f2;\n"
    "  add.u32 %r5, %r5, %r6; bra RL;\nRD:\n"
    "  mad.lo.u32 %r7, %r2, %r3, %r4; mul.wide.u32 %rd5, %r7, 4; add.u64 %rd6, %rd2, %rd5; st.global.f32 [%rd6], %f1;\n"
    "  ret;\n}\n"
    // L2 bandwidth: f += x[(gtid + i * nthreads) & mask] for iters
    ".visible .entry l2bw(.param .u64 x, .param .u64 y, .param .u32 mask, .param .u32 iters) {\n"
    "  .reg .u32 %r<12>; .reg .u64 %rd<8>; .reg .f32 %f<4>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [mask]; ld.param.u32 %r2, [iters];\n"
    "  mov.u32 %r3, %ctaid.x; mov.u32 %r4, %ntid.x; mov.u32 %r5, %tid.x; mad.lo.u32 %r6, %r3, %r4, %r5;\n"
    "  mov.u32 %r7, %nctaid.x; mul.lo.u32 %r7, %r7, %r4; mov.f32 %f1, 0f00000000; mov.u32 %r8, 0; mov.u32 %r10, %r6;\nBL:\n"
    "  and.b32 %r9, %r10, %r1; mul.wide.u32 %rd3, %r9, 4; add.u64 %rd4, %rd1, %rd3; ld.global.cg.f32 %f2, [%rd4]; add.f32 %f1, %f1, %f2;\n"
    "  add.u32 %r10, %r10, %r7; add.u32 %r8, %r8, 1; setp.lt.u32 %p1, %r8, %r2; @%p1 bra BL;\n"
    "  mul.wide.u32 %rd5, %r6, 4; add.u64 %rd6, %rd2, %rd5; st.global.f32 [%rd6], %f1;\n  ret;\n}\n"
    // single-thread pointer chase: i = x[i] for iters hops; y[0] = final index (latency probe)
    ".visible .entry chase(.param .u64 x, .param .u64 y, .param .u32 iters) {\n"
    "  .reg .u32 %r<6>; .reg .u64 %rd<12>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [iters]; mov.u32 %r2, 0; mov.u32 %r3, 0;\n"
    "  mov.u64 %rd6, %globaltimer; mov.u64 %rd7, %clock64;\nCL:\n"
    "  mul.wide.u32 %rd3, %r2, 4; add.u64 %rd4, %rd1, %rd3; ld.global.cg.u32 %r2, [%rd4];\n"
    "  add.u32 %r3, %r3, 1; setp.lt.u32 %p1, %r3, %r1; @%p1 bra CL;\n"
    "  mov.u64 %rd8, %globaltimer; mov.u64 %rd9, %clock64; sub.u64 %rd10, %rd8, %rd6; sub.u64 %rd11, %rd9, %rd7;\n"
    "  st.global.u32 [%rd2], %r2; st.global.u64 [%rd2+8], %rd10; st.global.u64 [%rd2+16], %rd11;\n  ret;\n}\n";

#define L(name) name = dlsym(lib, #name)
#define C(x) do { CUresult r_ = (x); if (r_) { printf("{\"error\":\"%s\",\"rc\":%d}\n", #x, r_); return 1; } } while (0)

static double now_s(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }

int main(void) {
    void *lib = dlopen("libcuda.so.1", RTLD_NOW);
    if (!lib) return 2;
    CUresult (*cuInit)(unsigned), (*cuDeviceGet)(int *, int), (*cuCtxCreate_v2)(CUcontext *, unsigned, int);
    CUresult (*cuMemAlloc_v2)(CUdeviceptr *, size_t), (*cuMemsetD32_v2)(CUdeviceptr, unsigned, size_t);
    CUresult (*cuModuleLoadData)(CUmodule *, const void *), (*cuModuleGetFunction)(CUfunction *, CUmodule, const char *);
    CUresult (*cuLaunchKernel)(CUfunction, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, void *, void **, void **);
    CUresult (*cuEventCreate)(CUevent *, unsigned), (*cuEventRecord)(CUevent, void *), (*cuEventSynchronize)(CUevent);
    CUresult (*cuEventElapsedTime)(float *, CUevent, CUevent), (*cuCtxSynchronize)(void);
    CUresult (*cuStreamCreate)(CUstream *, unsigned), (*cuStreamSynchronize)(CUstream);
    CUresult (*cuStreamBeginCapture_v2)(CUstream, int), (*cuStreamEndCapture)(CUstream, CUgraph *);
    CUresult (*cuGraphInstantiateWithFlags)(CUgraphExec *, CUgraph, unsigned long long), (*cuGraphLaunch)(CUgraphExec, CUstream);
    L(cuInit); L(cuDeviceGet); L(cuCtxCreate_v2); L(cuMemAlloc_v2); L(cuMemsetD32_v2); L(cuModuleLoadData);
    L(cuModuleGetFunction); L(cuLaunchKernel); L(cuEventCreate); L(cuEventRecord); L(cuEventSynchronize);
    L(cuEventElapsedTime); L(cuCtxSynchronize); L(cuStreamCreate); L(cuStreamSynchronize);
    L(cuStreamBeginCapture_v2); L(cuStreamEndCapture); L(cuGraphInstantiateWithFlags); L(cuGraphLaunch);
    CUresult (*cuMemcpyHtoD_v2)(CUdeviceptr, const void *, size_t), (*cuMemcpyDtoH_v2)(void *, CUdeviceptr, size_t);
    L(cuMemcpyHtoD_v2); L(cuMemcpyDtoH_v2);
    int dev; CUcontext ctx; CUmodule mod; CUfunction fe, fr, fch; CUevent a, b; CUstream s; float ms;
    C(cuInit(0)); C(cuDeviceGet(&dev, 0)); C(cuCtxCreate_v2(&ctx, 0, dev));
    C(cuModuleLoadData(&mod, PTX)); C(cuModuleGetFunction(&fe, mod, "empty")); C(cuModuleGetFunction(&fr, mod, "rsum"));
    C(cuModuleGetFunction(&fch, mod, "chase"));
    CUfunction fl2; C(cuModuleGetFunction(&fl2, mod, "l2bw"));
    C(cuEventCreate(&a, 0)); C(cuEventCreate(&b, 0)); C(cuStreamCreate(&s, 1 /* non-blocking */));
    unsigned n = (1792u << 10) / 4;  // 1.75 MiB
    CUdeviceptr x, y;
    C(cuMemAlloc_v2(&x, n * 4)); C(cuMemAlloc_v2(&y, 1 << 20)); C(cuMemsetD32_v2(x, 0x3f800000, n)); C(cuCtxSynchronize());
    void *pr[] = {&x, &y, &n};

    // warm up (clocks, JIT)
    for (int i = 0; i < 2000; i++) C(cuLaunchKernel(fr, 120, 1, 1, 256, 1, 1, 0, s, pr, 0));
    C(cuStreamSynchronize(s));

    // 1. empty kernel launch rate (CPU wall) and GPU time per launch (events)
    const int NL = 20000;
    double t0 = now_s();
    C(cuEventRecord(a, s));
    for (int i = 0; i < NL; i++) C(cuLaunchKernel(fe, 1, 1, 1, 32, 1, 1, 0, s, 0, 0));
    double t_sub = now_s() - t0;
    C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double empty_cpu_us = t_sub * 1e6 / NL, empty_gpu_us = ms * 1e3 / NL;

    // 2. launch + stream sync round trip
    const int NR = 2000;
    t0 = now_s();
    for (int i = 0; i < NR; i++) { C(cuLaunchKernel(fe, 1, 1, 1, 32, 1, 1, 0, s, 0, 0)); C(cuStreamSynchronize(s)); }
    double rt_us = (now_s() - t0) * 1e6 / NR;

    // 3. graphs: 1000 empty nodes, 200 rsum nodes
    CUgraph g1, g2; CUgraphExec e1, e2;
    C(cuStreamBeginCapture_v2(s, 0));
    for (int i = 0; i < 1000; i++) C(cuLaunchKernel(fe, 1, 1, 1, 32, 1, 1, 0, s, 0, 0));
    C(cuStreamEndCapture(s, &g1)); C(cuGraphInstantiateWithFlags(&e1, g1, 0));
    C(cuStreamBeginCapture_v2(s, 0));
    for (int i = 0; i < 200; i++) C(cuLaunchKernel(fr, 120, 1, 1, 256, 1, 1, 0, s, pr, 0));
    C(cuStreamEndCapture(s, &g2)); C(cuGraphInstantiateWithFlags(&e2, g2, 0));
    C(cuGraphLaunch(e1, s)); C(cuGraphLaunch(e2, s)); C(cuStreamSynchronize(s));
    C(cuEventRecord(a, s));
    for (int i = 0; i < 10; i++) C(cuGraphLaunch(e1, s));
    C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double g_empty_us = ms * 1e3 / 10000;
    C(cuEventRecord(a, s));
    for (int i = 0; i < 10; i++) C(cuGraphLaunch(e2, s));
    C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double g_rsum_us = ms * 1e3 / 2000;

    // 4. rsum stream launches (GPU time per kernel; CPU submit time per launch)
    C(cuEventRecord(a, s));
    t0 = now_s();
    for (int i = 0; i < 2000; i++) C(cuLaunchKernel(fr, 120, 1, 1, 256, 1, 1, 0, s, pr, 0));
    double rsum_cpu_us = (now_s() - t0) * 1e6 / 2000;
    C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double s_rsum_us = ms * 1e3 / 2000;
    // 4b. same launches with the GPU kept busy first (queue never drains): GPU-bound rate
    {
        static CUdeviceptr z; unsigned it2 = 4096; void *pb[] = {&z, &y, &it2};
        if (!z) { C(cuMemAlloc_v2(&z, 4096)); C(cuMemsetD32_v2(z, 0, 1024)); }  // x[0] = 0: self loop
        C(cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pb, 0));  // ~0.6 ms of single-thread chase
    }
    C(cuEventRecord(a, s));
    for (int i = 0; i < 2000; i++) C(cuLaunchKernel(fr, 120, 1, 1, 256, 1, 1, 0, s, pr, 0));
    C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double s_rsum_busy_us = ms * 1e3 / 2000;

    // 5. pointer chase latency over 1 GiB: hops of 64 KiB + 128 B inside 2 MiB pages vs hops of
    //    2 MiB + 128 B (a new 2 MiB page every hop, 512 pages: beyond the TLB)
    double chase_ns[3], chase_mhz[3];
    {
        const unsigned words = (1u << 30) / 4; CUdeviceptr cx;
        unsigned *h = malloc((size_t)words * 4);
        C(cuMemAlloc_v2(&cx, (size_t)words * 4));
        for (int k = 0; k < 3; k++) {
            unsigned stride = (k == 1 ? (2u << 20) : k == 2 ? (4u << 10) : (64u << 10)) / 4 + 32,
                     span = k == 1 ? words : k == 2 ? (512u << 10) / 4 : (2u << 20) / 4 * 8;
            for (unsigned i = 0; i < words; i += 4096) h[i] = 0;
            unsigned cur = 0;
            for (unsigned n = 0; n < 4096; n++) { unsigned nx = (cur + stride) % span; h[cur] = nx; cur = nx; }
            C(cuMemcpyHtoD_v2(cx, h, (size_t)words * 4));
            unsigned it = 4096; void *pch[] = {&cx, &y, &it};
            C(cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pch, 0)); C(cuStreamSynchronize(s));
            C(cuEventRecord(a, s)); C(cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pch, 0));
            C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
            chase_ns[k] = ms * 1e6 / it;
            unsigned long long t2[3];
            C(cuMemcpyDtoH_v2(t2, y, sizeof t2));
            chase_mhz[k] = t2[1] ? (double)t2[2] * 1e3 / (double)t2[1] : 0;
        }
        free(h);
    }

    // 5b. pointer chase over pinned host memory (zero copy): within 64 KiB vs a new 4 KiB page
    //     every hop over 64 MiB (16384 pages: hub/GPC TLB misses on sysmem PTEs)
    double sys_ns[2];
    {
        CUresult (*cuMemHostAlloc)(void **, size_t, unsigned), (*cuMemHostGetDevicePointer_v2)(CUdeviceptr *, void *, unsigned);
        L(cuMemHostAlloc); L(cuMemHostGetDevicePointer_v2);
        const unsigned words = (64u << 20) / 4; unsigned *hp; CUdeviceptr dp;
        C(cuMemHostAlloc((void **)&hp, (size_t)words * 4, 0x2 /* DEVICEMAP */));
        C(cuMemHostGetDevicePointer_v2(&dp, hp, 0));
        for (int k = 0; k < 2; k++) {
            unsigned stride = (k ? 4096u + 128 : 128u) / 4, span = k ? words : (64u << 10) / 4;
            unsigned cur = 0;
            for (unsigned n = 0; n < 2048; n++) { unsigned nx = (cur + stride) % span; hp[cur] = nx; cur = nx; }
            unsigned it = 1024; void *pch[] = {&dp, &y, &it};
            C(cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pch, 0)); C(cuStreamSynchronize(s));
            C(cuEventRecord(a, s)); C(cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pch, 0));
            C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
            sys_ns[k] = ms * 1e6 / it;
        }
    }

    // 6. L2 bandwidth: rsum over a 1 MiB (L2-resident) slice with 20 blocks per SM, 200 launches
    double l2_GBps;
    {
        unsigned mask = (1u << 18) - 1, iters = 512;  // 1 MiB
        void *p1[] = {&x, &y, &mask, &iters};
        C(cuLaunchKernel(fl2, 15 * 16, 1, 1, 256, 1, 1, 0, s, p1, 0));
        C(cuEventRecord(a, s));
        for (int i = 0; i < 20; i++) C(cuLaunchKernel(fl2, 15 * 16, 1, 1, 256, 1, 1, 0, s, p1, 0));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        l2_GBps = 20.0 * 15 * 16 * 256 * 512 * 4 / (ms * 1e6);
    }
    printf("{\"l2_GBps\":%.0f,\"sys_hit_ns\":%.0f,\"sys_miss_ns\":%.0f,", l2_GBps, sys_ns[0], sys_ns[1]);
    printf("\"chase_hit_ns\":%.0f,\"chase_miss_ns\":%.0f,\"chase_l2_ns\":%.0f,\"chase_MHz\":%.0f,", chase_ns[0], chase_ns[1], chase_ns[2], chase_mhz[1]);
    printf("\"empty_cpu_us\":%.2f,\"empty_gpu_us\":%.2f,\"roundtrip_us\":%.1f,\"graph_empty_us\":%.2f,"
           "\"graph_rsum_us\":%.2f,\"stream_rsum_us\":%.2f,\"rsum_cpu_us\":%.2f,\"stream_rsum_busy_us\":%.2f}\n",
           empty_cpu_us, empty_gpu_us, rt_us, g_empty_us, g_rsum_us, s_rsum_us, rsum_cpu_us, s_rsum_busy_us);
    return 0;
}
