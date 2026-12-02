// Print CUDA device attributes given on the command line (numbers), via dlopen'd libcuda.
// Build: cc -O2 -o cu_attr cu_attr.c -ldl
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    void *lib = dlopen("libcuda.so.1", RTLD_NOW);
    if (!lib) return 2;
    int (*cuInit)(unsigned) = dlsym(lib, "cuInit");
    int (*cuDeviceGet)(int *, int) = dlsym(lib, "cuDeviceGet");
    int (*cuDeviceGetAttribute)(int *, int, int) = dlsym(lib, "cuDeviceGetAttribute");
    int dev = 0, rc = cuInit(0);
    if (rc || (rc = cuDeviceGet(&dev, 0))) {
        printf("init rc %d\n", rc);
        return 1;
    }
    for (int i = 1; i < argc; i++) {
        int a = atoi(argv[i]), v = 0;
        rc = cuDeviceGetAttribute(&v, a, dev);
        printf("attr %d = %d (rc %d)\n", a, v, rc);
    }
    return 0;
}
