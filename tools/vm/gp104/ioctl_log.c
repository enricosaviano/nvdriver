// LD_PRELOAD shim: log every NVIDIA RM ioctl (escape code, RM control cmd / alloc class,
// status, and the first parameter bytes after the call) to $NV_IOCTL_LOG (default stderr).
// Userspace only; used to diff libcuda's conversation with stock nvidia.ko and nvidia_rs.ko.
// Build: cc -O2 -shared -fPIC -o ioctl_log.so ioctl_log.c -ldl
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

typedef int (*ioctl_fn)(int, unsigned long, ...);
static FILE *out;
static uint32_t dump_max = 64;

typedef struct {
    uint32_t hClient, hObject, cmd, flags;
    uint64_t params;
    uint32_t paramsSize, status;
} nv_rm_control_t;

typedef struct {
    uint32_t hRoot, hObjectParent, hObjectNew, hClass;
    uint64_t pAllocParms;
    uint32_t paramsSize, status;
} nv_rm_alloc_t;

static uint64_t now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000 + (uint64_t)ts.tv_nsec / 1000000;
}

static void dump(const uint8_t *p, uint32_t n) {
    if (!p) return;
    if (n > dump_max) n = dump_max;
    while (n > 0 && p[n - 1] == 0) n--;
    for (uint32_t i = 0; i < n; i++) fprintf(out, "%s%02x", (i % 4) ? "" : " ", p[i]);
}

int ioctl(int fd, unsigned long req, ...) {
    static ioctl_fn real;
    va_list ap;
    va_start(ap, req);
    void *arg = va_arg(ap, void *);
    va_end(ap);
    if (!real) real = (ioctl_fn)dlsym(RTLD_NEXT, "ioctl");
    if (!out) {
        const char *path = getenv("NV_IOCTL_LOG");
        out = path ? fopen(path, "a") : stderr;
        if (!out) out = stderr;
        setvbuf(out, NULL, _IOLBF, 0);
        const char *dm = getenv("NV_IOCTL_DUMP");
        if (dm) dump_max = (uint32_t)strtoul(dm, NULL, 0);
    }
    // stalls: "GAP ms" between two ioctls, "SLOW ms" inside one (over 500 ms)
    static uint64_t last_end;
    uint64_t t0 = now_ms();
    if (last_end && t0 - last_end > 500) fprintf(out, "GAP %lu\n", (unsigned long)(t0 - last_end));
    int rc = real(fd, req, arg);
    last_end = now_ms();
    if (last_end - t0 > 500) fprintf(out, "SLOW %lu\n", (unsigned long)(last_end - t0));
    if (_IOC_TYPE(req) == 0 && _IOC_DIR(req) == _IOC_NONE && arg) {
        // nvidia-uvm: the command is the request number; parameter sizes are not encoded,
        // so dump the first 0x80 bytes (rmStatus is the last word of most structs).
        fprintf(out, "UVM %lu rc %d :", req, rc);
        dump(arg, 0x80);
        fprintf(out, "\n");
        return rc;
    }
    if (_IOC_TYPE(req) != 'F') return rc;
    unsigned nr = _IOC_NR(req);
    if (nr == 0x2a && arg) {
        nv_rm_control_t *c = arg;
        fprintf(out, "CTRL 0x%08x sz 0x%x rc %d st 0x%x h %08x/%08x :", c->cmd, c->paramsSize, rc,
                c->status, c->hClient, c->hObject);
        dump((const uint8_t *)(uintptr_t)c->params, c->paramsSize);
        // NV0080 *_GET_CAPS: {capsTblSize, pad, capsTbl}: the caps bytes after the call
        if ((c->cmd == 0x801301 || c->cmd == 0x801102 || c->cmd == 0x801401 || c->cmd == 0x801104 || c->cmd == 0x20801301 ||
             c->cmd == 0x801701 || c->cmd == 0x801801) && c->paramsSize == 0x10 && c->params) {
            const uint32_t *p = (const uint32_t *)(uintptr_t)c->params;
            const uint8_t *tbl = (const uint8_t *)(uintptr_t)(*(const uint64_t *)(p + 2));
            if ((c->cmd == 0x801104 || c->cmd == 0x20801301) && tbl && p[0] <= 0x80) {
                fprintf(out, " LIST");
                for (uint32_t i = 0; i < p[0]; i++)
                    fprintf(out, " %x=%x", ((const uint32_t *)tbl)[2 * i], ((const uint32_t *)tbl)[2 * i + 1]);
            } else if (tbl && p[0] <= 0x100) {
                fprintf(out, " CAPS");
                for (uint32_t i = 0; i < p[0]; i++) fprintf(out, " %02x", tbl[i]);
            }
        }
    } else if (nr == 0x2b && arg && _IOC_SIZE(req) == 0x30) {
        // NVOS64_PARAMETERS: pRightsRequested at +0x18, paramsSize +0x20, flags +0x24, status +0x28.
        uint32_t *w = arg;
        uint64_t parms = *(uint64_t *)(w + 4);
        fprintf(out, "ALLOC 0x%x sz 0x%x rc %d st 0x%x h %08x/%08x/%08x :", w[3], w[8], rc, w[10],
                w[0], w[1], w[2]);
        // memory classes are passed with paramsSize 0: NV_MEMORY_ALLOCATION_PARAMS (attr +0x18,
        // attr2 +0x1c, size +0x38, offset +0x48)
        uint32_t n = w[8];
        if (!n && (w[3] == 0x40 || w[3] == 0x3e || w[3] == 0x41)) n = 0x80;
        if (!n && w[3] == 0x80) n = 0x38; // NV0080_ALLOC_PARAMETERS
        if (!n && w[3] == 0x70) n = 0x38; // NV_MEMORY_VIRTUAL_ALLOCATION_PARAMS
        dump((const uint8_t *)(uintptr_t)parms, n);
    } else if (nr == 0x2b && arg) {
        nv_rm_alloc_t *a = arg;
        fprintf(out, "ALLOC 0x%x sz 0x%x rc %d st 0x%x :", a->hClass, a->paramsSize, rc, a->status);
        dump((const uint8_t *)(uintptr_t)a->pAllocParms, a->paramsSize);
    } else {
        fprintf(out, "ESC 0x%02x sz 0x%x rc %d :", nr, (unsigned)_IOC_SIZE(req), rc);
        dump(arg, _IOC_SIZE(req));
    }
    fprintf(out, "\n");
    return rc;
}
