// Guest, stock driver: set power limit / clock offsets through NVML (stock's own API path), so
// the mmiotrace records how 580 encodes them for the PMU. Trace markers between the steps.
// Usage: oc_set <power_mW|0> <gpc_offset_MHz> <mem_offset_MHz>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>

typedef int (*f0)(void);
typedef int (*fh)(unsigned, void **);
typedef int (*fsu)(void *, unsigned);
typedef int (*fsi)(void *, int);
typedef int (*fgu)(void *, unsigned *);
typedef int (*fgi)(void *, int *);
typedef int (*fgii)(void *, int *, int *);
typedef int (*fclk)(void *, int, unsigned *);

static void mark(const char *m) {
    FILE *f = fopen("/sys/kernel/tracing/trace_marker", "w");
    if (f) { fprintf(f, "MARK %s\n", m); fclose(f); }
}

int main(int argc, char **argv) {
    void *h = dlopen("libnvidia-ml.so.1", RTLD_NOW);
    if (!h) { printf("no nvml: %s\n", dlerror()); return 1; }
#define S(n) dlsym(h, n)
    unsigned pl = argc > 1 ? strtoul(argv[1], 0, 0) : 0;
    int gpc = argc > 2 ? atoi(argv[2]) : 0, mem = argc > 3 ? atoi(argv[3]) : 0;
    void *d; unsigned u; int a, b;
    printf("init %d\n", ((f0)S("nvmlInit_v2"))());
    printf("handle %d\n", ((fh)S("nvmlDeviceGetHandleByIndex_v2"))(0, &d));
    if (S("nvmlDeviceGetPowerManagementLimitConstraints")) {
        unsigned lo = 0, hi = 0;
        ((int (*)(void *, unsigned *, unsigned *))S("nvmlDeviceGetPowerManagementLimitConstraints"))(d, &lo, &hi);
        printf("pl constraints %u..%u\n", lo, hi);
    }
    a = b = 0; if (S("nvmlDeviceGetGpcClkMinMaxVfOffset")) printf("gpc range rc %d %d..%d\n", ((fgii)S("nvmlDeviceGetGpcClkMinMaxVfOffset"))(d, &a, &b), a, b);
    a = b = 0; if (S("nvmlDeviceGetMemClkMinMaxVfOffset")) printf("mem range rc %d %d..%d\n", ((fgii)S("nvmlDeviceGetMemClkMinMaxVfOffset"))(d, &a, &b), a, b);
    if (pl) { mark("set-pl"); printf("set pl %u rc %d\n", pl, ((fsu)S("nvmlDeviceSetPowerManagementLimit"))(d, pl)); mark("set-pl-done"); }
    if (gpc) { mark("set-gpc"); printf("set gpc %d rc %d\n", gpc, ((fsi)S("nvmlDeviceSetGpcClkVfOffset"))(d, gpc)); mark("set-gpc-done"); }
    if (mem) { mark("set-mem"); printf("set mem %d rc %d\n", mem, ((fsi)S("nvmlDeviceSetMemClkVfOffset"))(d, mem)); mark("set-mem-done"); }
    u = 0; ((fgu)S("nvmlDeviceGetPowerManagementLimit"))(d, &u); printf("pl now %u\n", u);
    a = 0; ((fgi)S("nvmlDeviceGetGpcClkVfOffset"))(d, &a); printf("gpc now %d\n", a);
    a = 0; ((fgi)S("nvmlDeviceGetMemClkVfOffset"))(d, &a); printf("mem now %d\n", a);
    for (int t = 0; t < 3; t++) { u = 0; ((fclk)S("nvmlDeviceGetMaxClockInfo"))(d, t, &u); printf("max clock %d = %u MHz\n", t, u); }
    return 0;
}
