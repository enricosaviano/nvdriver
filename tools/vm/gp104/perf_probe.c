// Quick throughput probe through the CUDA driver API (dlopen'd libcuda, PTX JIT):
//   - D2D copy bandwidth (cuMemcpyDtoD, 256 MiB x 20)
//   - streaming read+write kernel bandwidth (y = x + 1 over 256 MiB)
//   - FP32 FMA throughput (register-only loop)
// Prints one JSON line. Build: cc -O2 -o perf_probe perf_probe.c -ldl
#include <dlfcn.h>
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
    "  ret;\n}\n";

#define L(name) name = dlsym(lib, #name)
#define C(x) do { CUresult r_ = (x); if (r_) { printf("{\"error\":\"%s\",\"rc\":%d}\n", #x, r_); return 1; } } while (0)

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
    L(cuInit); L(cuDeviceGet); L(cuCtxCreate_v2); L(cuMemAlloc_v2); L(cuMemcpyDtoD_v2); L(cuMemsetD32_v2);
    L(cuModuleLoadData); L(cuModuleGetFunction); L(cuLaunchKernel); L(cuEventCreate); L(cuEventRecord);
    L(cuEventSynchronize); L(cuEventElapsedTime); L(cuCtxSynchronize);
    int dev; CUcontext ctx; CUmodule mod; CUfunction fs, ff; CUevent a, b; float ms;
    C(cuInit(0)); C(cuDeviceGet(&dev, 0)); C(cuCtxCreate_v2(&ctx, 0, dev));
    C(cuModuleLoadData(&mod, PTX)); C(cuModuleGetFunction(&fs, mod, "stream_add")); C(cuModuleGetFunction(&ff, mod, "fma_loop"));
    C(cuEventCreate(&a, 0)); C(cuEventCreate(&b, 0));
    const size_t sz = 256u << 20; unsigned n = (unsigned)(sz / 4);
    CUdeviceptr x, y, o;
    C(cuMemAlloc_v2(&x, sz)); C(cuMemAlloc_v2(&y, sz)); C(cuMemAlloc_v2(&o, 15 * 64 * 256 * 4));
    C(cuMemsetD32_v2(x, 0x3f800000, n)); C(cuCtxSynchronize());
    // warm up
    C(cuMemcpyDtoD_v2(y, x, sz)); C(cuCtxSynchronize());
    C(cuEventRecord(a, 0));
    for (int i = 0; i < 20; i++) C(cuMemcpyDtoD_v2(y, x, sz));
    C(cuEventRecord(b, 0)); C(cuEventSynchronize(b)); C(cuEventElapsedTime(&ms, a, b));
    double d2d = 2.0 * 20 * sz / (ms * 1e6);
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
    printf("{\"d2d_GBps\":%.1f,\"kernel_rw_GBps\":%.1f,\"fma_GFLOPS\":%.0f}\n", d2d, kbw, gflops);
    return 0;
}
