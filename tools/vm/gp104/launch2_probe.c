// Stream vs graph launch cost split by kernel size, plus semaphore writes (GPU-bound rates).
// Build: cc -O2 -o target/gp104/launch2_probe tools/vm/gp104/launch2_probe.c -ldl
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef int CUresult; typedef int CUdevice; typedef void *CUcontext, *CUmodule, *CUfunction, *CUevent, *CUstream, *CUgraph, *CUgraphExec;
typedef unsigned long long CUdeviceptr;

static const char PTX[] =
    ".version 6.0\n.target sm_61\n.address_size 64\n"
    ".visible .entry empty() { ret; }\n"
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
    // spin for n SM clocks (pure compute, no memory)
    ".visible .entry spin(.param .u64 y, .param .u32 n) {\n"
    "  .reg .u32 %r<4>; .reg .u64 %rd<6>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [y]; ld.param.u32 %r1, [n]; mov.u64 %rd2, %clock64;\nSL:\n"
    "  mov.u64 %rd3, %clock64; sub.u64 %rd4, %rd3, %rd2; cvt.u32.u64 %r2, %rd4; setp.lt.u32 %p1, %r2, %r1; @%p1 bra SL;\n"
    "  mov.u32 %r3, %tid.x; setp.ne.u32 %p1, %r3, 0; @%p1 bra SE; st.global.u32 [%rd1], %r2;\nSE:\n  ret;\n}\n"
    ".visible .entry chase(.param .u64 x, .param .u64 y, .param .u32 iters) {\n"
    "  .reg .u32 %r<6>; .reg .u64 %rd<6>; .reg .pred %p<2>;\n"
    "  ld.param.u64 %rd1, [x]; ld.param.u64 %rd2, [y]; ld.param.u32 %r1, [iters]; mov.u32 %r2, 0; mov.u32 %r3, 0;\nCL:\n"
    "  mul.wide.u32 %rd3, %r2, 4; add.u64 %rd4, %rd1, %rd3; ld.global.cg.u32 %r2, [%rd4];\n"
    "  add.u32 %r3, %r3, 1; setp.lt.u32 %p1, %r3, %r1; @%p1 bra CL;\n  st.global.u32 [%rd2], %r2;\n  ret;\n}\n";

#define L(name) name = dlsym(lib, #name)
#define C(x) do { CUresult r_ = (x); if (r_) { printf("{\"error\":\"%s\",\"rc\":%d}\n", #x, r_); return 1; } } while (0)

static CUresult (*cuLaunchKernel)(CUfunction, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, unsigned, void *, void **, void **);
static CUresult (*cuEventRecord)(CUevent, void *), (*cuEventSynchronize)(CUevent), (*cuEventElapsedTime)(float *, CUevent, CUevent);
static CUresult (*cuStreamBeginCapture_v2)(CUstream, int), (*cuStreamEndCapture)(CUstream, CUgraph *);
static CUresult (*cuGraphInstantiateWithFlags)(CUgraphExec *, CUgraph, unsigned long long), (*cuGraphLaunch)(CUgraphExec, CUstream);
static CUresult (*cuStreamSynchronize)(CUstream);
static CUfunction fch; static CUdeviceptr zbuf, ybuf; static CUevent a, b; static CUstream s;

static int busy(void) {  // ~0.6 ms single-thread self-loop chase so the queue fills
    unsigned it = 4096; void *pb[] = {&zbuf, &ybuf, &it};
    return cuLaunchKernel(fch, 1, 1, 1, 1, 1, 1, 0, s, pb, 0);
}

// us per kernel: stream launches (queue full) and the same kernels from a graph
static int measure(CUfunction f, unsigned grid, unsigned block, void **p, int n, double *st, double *gr) {
    float ms;
    if (busy()) return 1;
    if (cuEventRecord(a, s)) return 1;
    for (int i = 0; i < n; i++) if (cuLaunchKernel(f, grid, 1, 1, block, 1, 1, 0, s, p, 0)) return 1;
    cuEventRecord(b, s); cuEventSynchronize(b); cuEventElapsedTime(&ms, a, b);
    *st = ms * 1e3 / n;
    CUgraph g; CUgraphExec e;
    if (cuStreamBeginCapture_v2(s, 0)) return 1;
    for (int i = 0; i < 200; i++) cuLaunchKernel(f, grid, 1, 1, block, 1, 1, 0, s, p, 0);
    cuStreamEndCapture(s, &g); cuGraphInstantiateWithFlags(&e, g, 0);
    cuGraphLaunch(e, s); cuStreamSynchronize(s);
    cuEventRecord(a, s);
    for (int i = 0; i < 10; i++) cuGraphLaunch(e, s);
    cuEventRecord(b, s); cuEventSynchronize(b); cuEventElapsedTime(&ms, a, b);
    *gr = ms * 1e3 / 2000;
    return 0;
}

int main(void) {
    void *lib = dlopen("libcuda.so.1", RTLD_NOW);
    if (!lib) return 2;
    CUresult (*cuInit)(unsigned), (*cuDeviceGet)(int *, int), (*cuCtxCreate_v2)(CUcontext *, unsigned, int);
    CUresult (*cuMemAlloc_v2)(CUdeviceptr *, size_t), (*cuMemsetD32_v2)(CUdeviceptr, unsigned, size_t);
    CUresult (*cuModuleLoadData)(CUmodule *, const void *), (*cuModuleGetFunction)(CUfunction *, CUmodule, const char *);
    CUresult (*cuEventCreate)(CUevent *, unsigned), (*cuCtxSynchronize)(void), (*cuStreamCreate)(CUstream *, unsigned);
    CUresult (*cuMemHostAlloc)(void **, size_t, unsigned), (*cuMemHostGetDevicePointer_v2)(CUdeviceptr *, void *, unsigned);
    CUresult (*cuStreamWriteValue32_v2)(CUstream, CUdeviceptr, unsigned, unsigned);
    L(cuInit); L(cuDeviceGet); L(cuCtxCreate_v2); L(cuMemAlloc_v2); L(cuMemsetD32_v2); L(cuModuleLoadData);
    L(cuModuleGetFunction); L(cuLaunchKernel); L(cuEventCreate); L(cuEventRecord); L(cuEventSynchronize);
    L(cuEventElapsedTime); L(cuCtxSynchronize); L(cuStreamCreate); L(cuStreamSynchronize);
    L(cuStreamBeginCapture_v2); L(cuStreamEndCapture); L(cuGraphInstantiateWithFlags); L(cuGraphLaunch);
    L(cuMemHostAlloc); L(cuMemHostGetDevicePointer_v2); L(cuStreamWriteValue32_v2);
    int dev; CUcontext ctx; CUmodule mod; CUfunction fe, fr, fs; float ms;
    C(cuInit(0)); C(cuDeviceGet(&dev, 0)); C(cuCtxCreate_v2(&ctx, 0, dev));
    C(cuModuleLoadData(&mod, PTX)); C(cuModuleGetFunction(&fe, mod, "empty")); C(cuModuleGetFunction(&fr, mod, "rsum"));
    C(cuModuleGetFunction(&fs, mod, "spin")); C(cuModuleGetFunction(&fch, mod, "chase"));
    C(cuEventCreate(&a, 0)); C(cuEventCreate(&b, 0)); C(cuStreamCreate(&s, 1));
    unsigned n = (7u << 20) / 4;
    CUdeviceptr x;
    C(cuMemAlloc_v2(&x, n * 4)); C(cuMemAlloc_v2(&ybuf, 1 << 20)); C(cuMemsetD32_v2(x, 0x3f800000, n));
    C(cuMemAlloc_v2(&zbuf, 4096)); C(cuMemsetD32_v2(zbuf, 0, 1024)); C(cuCtxSynchronize());
    { unsigned nn = n; void *p[] = {&x, &ybuf, &nn};  // warm up
      for (int i = 0; i < 2000; i++) C(cuLaunchKernel(fr, 120, 1, 1, 256, 1, 1, 0, s, p, 0)); C(cuStreamSynchronize(s)); }

    {   // WAIT_FILE: hold here (context resident, GPU idle) until the file exists
        const char *wf = getenv("WAIT_FILE");
        if (wf) { FILE *f = fopen("/tmp/l2p_ready", "w"); if (f) fclose(f);
                  for (int i = 0; i < 600; i++) { FILE *g = fopen(wf, "r"); if (g) { fclose(g); break; }
                      struct timespec t = {0, 100000000}; nanosleep(&t, 0); } }
    }
    printf("{");
    // rsum over 0.4375 / 1.75 / 7 MiB (the last one is beyond L2)
    unsigned sizes[3] = {(448u << 10) / 4, (1792u << 10) / 4, n};
    for (int k = 0; k < 3; k++) {
        double st, gr; unsigned nn = sizes[k]; void *p[] = {&x, &ybuf, &nn};
        C(measure(fr, 120, 256, p, 2000, &st, &gr));
        printf("\"rsum%d_stream\":%.2f,\"rsum%d_graph\":%.2f,", k, st, k, gr);
    }
    // spin: 1 block and 120 blocks, 4000 and 16000 clocks (~2 us, ~8 us)
    unsigned clocks[2] = {4000, 16000}, grids[2] = {1, 120};
    for (int k = 0; k < 2; k++) for (int j = 0; j < 2; j++) {
        double st, gr; unsigned c = clocks[k]; void *p[] = {&ybuf, &c};
        C(measure(fs, grids[j], 128, p, 2000, &st, &gr));
        printf("\"spin%u_g%u_stream\":%.2f,\"spin%u_g%u_graph\":%.2f,", c, grids[j], st, c, grids[j], gr);
    }
    // semaphore writes (stream memops), GPU-bound behind the busy kernel: device and host memory
    {
        unsigned *hp; CUdeviceptr dp;
        C(cuMemHostAlloc((void **)&hp, 4096, 0x2)); C(cuMemHostGetDevicePointer_v2(&dp, hp, 0));
        CUdeviceptr tgt[2] = {ybuf, dp};
        for (int k = 0; k < 2; k++) {
            C(busy()); C(cuEventRecord(a, s));
            struct timespec c0, c1; clock_gettime(CLOCK_MONOTONIC, &c0);
            for (int i = 0; i < 4000; i++) C(cuStreamWriteValue32_v2(s, tgt[k], i, 0));
            clock_gettime(CLOCK_MONOTONIC, &c1);
            C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
            printf("\"wv32_%s_us\":%.3f,\"wv32_%s_cpu_us\":%.3f,", k ? "host" : "dev", ms * 1e3 / 4000,
                   k ? "host" : "dev", ((c1.tv_sec - c0.tv_sec) * 1e9 + (c1.tv_nsec - c0.tv_nsec)) / 4e6);
        }
    }
    // event records, small D2D copies (copy engine), wait-value on an already satisfied word
    {
        CUresult (*cuMemcpyDtoDAsync_v2)(CUdeviceptr, CUdeviceptr, size_t, CUstream);
        CUresult (*cuStreamWaitValue32_v2)(CUstream, CUdeviceptr, unsigned, unsigned);
        CUresult (*cuMemsetD32Async)(CUdeviceptr, unsigned, size_t, CUstream);
        L(cuMemcpyDtoDAsync_v2); L(cuStreamWaitValue32_v2); L(cuMemsetD32Async);
        CUevent ev; C(cuEventCreate(&ev, 2 /* disable timing */));
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 4000; i++) C(cuEventRecord(ev, s));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"evrec_us\":%.3f,", ms * 1e3 / 4000);
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 2000; i++) C(cuMemcpyDtoDAsync_v2(ybuf + 4096, ybuf, 256, s));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"d2d256_us\":%.3f,", ms * 1e3 / 2000);
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 2000; i++) C(cuMemsetD32Async(ybuf + 8192, i, 64, s));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"memset256_us\":%.3f,", ms * 1e3 / 2000);
        C(cuMemsetD32_v2(ybuf + 12288, 7, 1)); C(cuCtxSynchronize());
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 4000; i++) C(cuStreamWaitValue32_v2(s, ybuf + 12288, 7, 0 /* GEQ */));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"waitv_us\":%.3f,", ms * 1e3 / 4000);
        // variants: no memory barrier, wait on host memory, wait with flush, batched writes
        unsigned *hq; CUdeviceptr dq;
        C(cuMemHostAlloc((void **)&hq, 4096, 0x2)); C(cuMemHostGetDevicePointer_v2(&dq, hq, 0));
        hq[0] = 7;
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 4000; i++) C(cuStreamWaitValue32_v2(s, dq, 7, 0));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"waitv_host_us\":%.3f,", ms * 1e3 / 4000);
        CUresult (*cuStreamBatchMemOp_v2)(CUstream, unsigned, void *, unsigned);
        L(cuStreamBatchMemOp_v2);
        static unsigned long long ops[100][6];
        for (int i = 0; i < 100; i++) {
            ops[i][0] = 2; /* WRITE_VALUE_32 */ ops[i][1] = ybuf + 128; ops[i][2] = i; ops[i][3] = 0; ops[i][4] = 0; ops[i][5] = 0;
        }
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 40; i++) C(cuStreamBatchMemOp_v2(s, 100, ops, 0));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"wv32_batch_us\":%.3f,", ms * 1e3 / 4000);
        for (int i = 0; i < 100; i++) { ops[i][0] = 1; /* WAIT_VALUE_32 */ ops[i][1] = ybuf + 12288; ops[i][2] = 7; }
        C(busy()); C(cuEventRecord(a, s));
        for (int i = 0; i < 40; i++) C(cuStreamBatchMemOp_v2(s, 100, ops, 0));
        C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
        printf("\"waitv_batch_us\":%.3f,", ms * 1e3 / 4000);
    }
    // pure GPU cost per submission: 500 single memops queued behind ~12 ms of busy work
    {
        CUresult (*cuStreamWaitValue32_v2)(CUstream, CUdeviceptr, unsigned, unsigned);
        L(cuStreamWaitValue32_v2);
        for (int k = 0; k < 2; k++) {
            for (int j = 0; j < 20; j++) C(busy());
            C(cuEventRecord(a, s));
            for (int i = 0; i < 500; i++) {
                if (k) C(cuStreamWaitValue32_v2(s, ybuf + 12288, 7, 0));
                else C(cuStreamWriteValue32_v2(s, ybuf, i, 0));
            }
            C(cuEventRecord(b, s)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
            printf("\"%s_gpu_us\":%.3f,", k ? "waitv" : "wv32", ms * 1e3 / 500);
        }
    }
    // empty kernels from a graph (front-end bound)
    { double st, gr; C(measure(fe, 1, 32, 0, 2000, &st, &gr)); printf("\"empty_stream\":%.2f,\"empty_graph\":%.2f}\n", st, gr); }
    return 0;
}
