// Arithmetic throughput per data type on the GPU (FP32, FP16x2, FP64, DP4A, INT32), to see
// which units the chip really has. Build: nvcc -O3 -arch=sm_61 -o rates rates.cu
#include <cuda_fp16.h>
#include <cstdio>
#define N 4096
#define BLOCKS 1920
#define THREADS 256
__global__ void f32(float *o, float a) {
    float x = threadIdx.x, y = x + 1, z = x + 2, w = x + 3;
    for (int i = 0; i < N; i++) { x = x * a + y; y = y * a + z; z = z * a + w; w = w * a + x; }
    o[blockIdx.x * blockDim.x + threadIdx.x] = x + y + z + w;
}
__global__ void f16(half2 *o, half2 a) {
    half2 x = __float2half2_rn(threadIdx.x), y = x, z = x, w = x;
    for (int i = 0; i < N; i++) { x = __hfma2(x, a, y); y = __hfma2(y, a, z); z = __hfma2(z, a, w); w = __hfma2(w, a, x); }
    o[blockIdx.x * blockDim.x + threadIdx.x] = __hadd2(__hadd2(x, y), __hadd2(z, w));
}
__global__ void f64(double *o, double a) {
    double x = threadIdx.x, y = x + 1, z = x + 2, w = x + 3;
    for (int i = 0; i < N / 8; i++) { x = x * a + y; y = y * a + z; z = z * a + w; w = w * a + x; }
    o[blockIdx.x * blockDim.x + threadIdx.x] = x + y + z + w;
}
__global__ void i8(int *o, int a) {
    int x = threadIdx.x, y = x + 1, z = x + 2, w = x + 3;
    for (int i = 0; i < N; i++) { x = __dp4a(x, a, y); y = __dp4a(y, a, z); z = __dp4a(z, a, w); w = __dp4a(w, a, x); }
    o[blockIdx.x * blockDim.x + threadIdx.x] = x + y + z + w;
}
template <typename F> float run(F f) {
    cudaEvent_t s, e; cudaEventCreate(&s); cudaEventCreate(&e);
    f(); cudaEventRecord(s); f(); cudaEventRecord(e); cudaEventSynchronize(e);
    float ms; cudaEventElapsedTime(&ms, s, e); return ms;
}
int main() {
    void *o; cudaMalloc(&o, BLOCKS * THREADS * 8);
    double ops = 4.0 * N * BLOCKS * THREADS;  // dependent ops per thread
    float t32 = run([&] { f32<<<BLOCKS, THREADS>>>((float *)o, 0.999f); });
    float t16 = run([&] { f16<<<BLOCKS, THREADS>>>((half2 *)o, __float2half2_rn(0.999f)); });
    float t64 = run([&] { f64<<<BLOCKS, THREADS>>>((double *)o, 0.999); });
    float tq = run([&] { i8<<<BLOCKS, THREADS>>>((int *)o, 0x01010101); });
    // FLOPS: FMA = 2, HFMA2 = 4, DP4A = 8 int ops
    printf("{\"fp32_TFLOPS\":%.2f,\"fp16x2_TFLOPS\":%.3f,\"fp64_TFLOPS\":%.3f,\"dp4a_TOPS\":%.2f,\"err\":\"%s\"}\n",
           ops * 2 / t32 / 1e9, ops * 4 / t16 / 1e9, ops / 8 * 2 / t64 / 1e9, ops * 8 / tq / 1e9,
           cudaGetErrorString(cudaGetLastError()));
}
