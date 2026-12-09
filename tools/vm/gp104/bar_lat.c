/* Guest: CPU latency of uncached 32-bit reads from a BAR (sysfs resourceN), ns per read.
 * Usage: bar_lat <bdf> <bar> <hex offset> [count] */
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
int main(int argc, char **argv)
{
    if (argc < 4) return 2;
    char path[256];
    snprintf(path, sizeof path, "/sys/bus/pci/devices/%s/resource%s", argv[1], argv[2]);
    int fd = open(path, O_RDWR | O_SYNC);
    if (fd < 0) { perror(path); return 1; }
    unsigned long off = strtoul(argv[3], 0, 16), page = off & ~0xfffUL;
    int n = argc > 4 ? atoi(argv[4]) : 20000;
    volatile uint32_t *p = mmap(0, 4096, PROT_READ, MAP_SHARED, fd, page);
    if (p == MAP_FAILED) { perror("mmap"); return 1; }
    volatile uint32_t *w = p + (off & 0xfff) / 4;
    uint32_t acc = 0;
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    for (int i = 0; i < n; i++) acc += *w;
    clock_gettime(CLOCK_MONOTONIC, &b);
    printf("LAT bar%s %#lx %.1f ns (v=%#x)\n", argv[2], off,
           ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / n, *w + 0 * acc);
    return 0;
}
