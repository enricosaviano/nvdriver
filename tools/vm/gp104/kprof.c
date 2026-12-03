// CUPTI kernel-activity profiler loaded through CUDA_INJECTION64_PATH.
// Sums GPU time per kernel name and reports GPU busy time against the traced window.
// Build (test host): gcc -O2 -shared -fPIC -o target/gp104/kprof.so tools/vm/gp104/kprof.c \
//   -I/usr/local/cuda-12.6/targets/x86_64-linux/include -L<dir with libcupti.so.12> -lcupti
// Run: CUDA_INJECTION64_PATH=/repo/target/gp104/kprof.so KPROF_OUT=<file> <cuda program>
#include <cupti.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAXK 512
static struct { char name[160]; unsigned long long n, ns, min, max; } k[MAXK];
static int nk;
static unsigned long long t_first = ~0ull, t_last, busy, nrec, overlap_end;

static void CUPTIAPI buf_req(uint8_t **b, size_t *sz, size_t *maxrec) {
    *sz = 8 << 20;
    *b = aligned_alloc(8, *sz);
    *maxrec = 0;
}

static void add(const char *name, unsigned long long s, unsigned long long e) {
    unsigned long long d = e - s;
    int i;
    for (i = 0; i < nk; i++) if (!strcmp(k[i].name, name)) break;
    if (i == nk) {
        if (nk == MAXK) return;
        snprintf(k[i].name, sizeof k[i].name, "%s", name);
        k[i].min = ~0ull;
        nk++;
    }
    k[i].n++; k[i].ns += d;
    if (d < k[i].min) k[i].min = d;
    if (d > k[i].max) k[i].max = d;
    if (s < t_first) t_first = s;
    if (e > t_last) t_last = e;
    // busy = union of intervals (records arrive roughly in order on one stream)
    if (s >= overlap_end) busy += d;
    else if (e > overlap_end) busy += e - overlap_end;
    if (e > overlap_end) overlap_end = e;
    nrec++;
}

static void CUPTIAPI buf_done(CUcontext c, uint32_t sid, uint8_t *b, size_t sz, size_t valid) {
    CUpti_Activity *r = NULL;
    size_t dropped = 0;
    (void)sz;
    cuptiActivityGetNumDroppedRecords(c, sid, &dropped);
    fprintf(stderr, "KPROF buffer valid %zu dropped %zu\n", valid, dropped);
    while (cuptiActivityGetNextRecord(b, valid, &r) == CUPTI_SUCCESS) {
        if (r->kind == CUPTI_ACTIVITY_KIND_CONCURRENT_KERNEL || r->kind == CUPTI_ACTIVITY_KIND_KERNEL) {
            CUpti_ActivityKernel9 *kr = (CUpti_ActivityKernel9 *)r;
            add(kr->name ? kr->name : "?", kr->start, kr->end);
        } else if (r->kind == CUPTI_ACTIVITY_KIND_MEMCPY) {
            CUpti_ActivityMemcpy5 *m = (CUpti_ActivityMemcpy5 *)r;
            char nm[64];
            snprintf(nm, sizeof nm, "[memcpy kind %u]", m->copyKind);
            add(nm, m->start, m->end);
        } else if (r->kind == CUPTI_ACTIVITY_KIND_MEMSET) {
            CUpti_ActivityMemset4 *m = (CUpti_ActivityMemset4 *)r;
            add("[memset]", m->start, m->end);
        }
    }
    free(b);
}

static int cmp(const void *a, const void *b) {
    unsigned long long x = ((const typeof(k[0]) *)a)->ns, y = ((const typeof(k[0]) *)b)->ns;
    return x < y ? 1 : x > y ? -1 : 0;
}

static void report(void) {
    fprintf(stderr, "KPROF flush = %d\n", (int)cuptiActivityFlushAll(1));
    const char *p = getenv("KPROF_OUT");
    FILE *f = p ? fopen(p, "w") : stderr;
    if (!f) f = stderr;
    qsort(k, nk, sizeof k[0], cmp);
    unsigned long long win = t_last > t_first ? t_last - t_first : 0, tot = 0;
    for (int i = 0; i < nk; i++) tot += k[i].ns;
    fprintf(f, "KPROF records %llu window_ms %.3f busy_ms %.3f sum_ms %.3f idle_pct %.2f\n", nrec, win / 1e6,
            busy / 1e6, tot / 1e6, win ? 100.0 * (win - busy) / win : 0);
    for (int i = 0; i < nk; i++)
        fprintf(f, "%10.3f ms %7llu x avg %8.2f us min %8.2f max %8.2f  %s\n", k[i].ns / 1e6, k[i].n,
                k[i].ns / 1e3 / k[i].n, k[i].min / 1e3, k[i].max / 1e3, k[i].name);
    if (f != stderr) fclose(f);
}

#define CK(x) do { CUptiResult r_ = (x); fprintf(stderr, "KPROF %s = %d\n", #x, (int)r_); } while (0)
int InitializeInjection(void) {
    CK(cuptiActivityRegisterCallbacks(buf_req, buf_done));
    CK(cuptiActivityEnable(CUPTI_ACTIVITY_KIND_CONCURRENT_KERNEL));
    CK(cuptiActivityEnable(CUPTI_ACTIVITY_KIND_MEMCPY));
    CK(cuptiActivityEnable(CUPTI_ACTIVITY_KIND_MEMSET));
    atexit(report);
    return 1;
}
