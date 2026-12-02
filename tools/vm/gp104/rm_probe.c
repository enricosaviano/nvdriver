// Issue read-only RM controls against GPU 0 and print status + parameter bytes, so the stock
// nvidia.ko and nvidia_rs.ko answers can be compared in the VFIO VM.
// Usage: rm_probe CMD:SIZE [CMD:SIZE ...]   (hex; 0x2080xxxx -> subdevice, 0x0080xxxx -> device,
//        0x0000xxxx -> client). Only GET-style controls belong in the list: params start zeroed.
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define NV_IOCTL_MAGIC 'F'
#define NV_ESC_RM_ALLOC 0x2b
#define NV_ESC_RM_CONTROL 0x2a

typedef struct {
    uint32_t hRoot, hObjectParent, hObjectNew, hClass;
    uint64_t pAllocParms;
    uint32_t paramsSize, status;
} nv_rm_alloc_t;

typedef struct {
    uint32_t hClient, hObject, cmd, flags;
    uint64_t params;
    uint32_t paramsSize, status;
} nv_rm_control_t;

typedef struct {
    uint32_t deviceId, hClientShare, hTargetClient, hTargetDevice, flags, pad;
    uint64_t vaSpaceSize, vaStartInternal, vaLimitInternal;
    uint32_t vaMode, pad2;
} nv0080_alloc_t;

static int ctl;

static int rm_alloc(uint32_t root, uint32_t parent, uint32_t obj, uint32_t cls, void *p,
                    uint32_t sz, uint32_t *out) {
    nv_rm_alloc_t r = {root, parent, obj, cls, (uint64_t)(uintptr_t)p, sz, 0};
    if (ioctl(ctl, _IOWR(NV_IOCTL_MAGIC, NV_ESC_RM_ALLOC, nv_rm_alloc_t), &r) < 0) {
        printf("ALLOC 0x%x ioctl error %s\n", cls, strerror(errno));
        return -1;
    }
    if (r.status) {
        printf("ALLOC 0x%x status 0x%x\n", cls, r.status);
        return -1;
    }
    if (out) *out = r.hObjectNew;
    return 0;
}

int main(int argc, char **argv) {
    ctl = open("/dev/nvidiactl", O_RDWR);
    int gpu = open("/dev/nvidia0", O_RDWR);
    if (ctl < 0 || gpu < 0) {
        perror("open");
        return 1;
    }
    uint32_t hClient = 0, hDevice = 0x80000001u, hSub = 0x20800001u;
    nv0080_alloc_t dp;
    memset(&dp, 0, sizeof dp);
    uint32_t sp = 0;
    if (rm_alloc(0, 0, 0, 0x41, NULL, 0, &hClient) || rm_alloc(hClient, hClient, hDevice, 0x80, &dp, sizeof dp, NULL) ||
        rm_alloc(hClient, hDevice, hSub, 0x2080, &sp, sizeof sp, NULL))
        return 2;
    for (int i = 1; i < argc; i++) {
        uint32_t cmd = 0, size = 0;
        if (sscanf(argv[i], "%x:%x", &cmd, &size) != 2 || size > 0x10000) continue;
        uint8_t *buf = calloc(1, size ? size : 1);
        uint32_t obj = (cmd >> 16) == 0x2080 ? hSub : (cmd >> 16) == 0x0080 ? hDevice : hClient;
        nv_rm_control_t c = {hClient, obj, cmd, 0, (uint64_t)(uintptr_t)buf, size, 0};
        int rc = ioctl(ctl, _IOWR(NV_IOCTL_MAGIC, NV_ESC_RM_CONTROL, nv_rm_control_t), &c);
        printf("CTRL 0x%08x size 0x%x rc %d status 0x%x :", cmd, size, rc, c.status);
        uint32_t last = size;
        while (last > 0 && buf[last - 1] == 0) last--;
        for (uint32_t b = 0; b < last; b++) printf("%s%02x", (b % 4) ? "" : " ", buf[b]);
        printf("\n");
        free(buf);
    }
    return 0;
}
