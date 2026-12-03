// Guest: headless 3D check on the NVIDIA GL stack (EGL device platform, pbuffer, GLES 3).
// Prints the renderer, a fill-rate test (blended full-screen quads) and a shader-ALU test,
// plus a digest of the final image (same digest on stock and nvidia_rs = same rendering).
// No GL/EGL headers on the test host: the few entry points and enums are declared here.
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef void *P;
typedef unsigned E;
#define F(r, n, ...) static r (*n)(__VA_ARGS__)
F(P, eglGetProcAddress, const char *);
F(unsigned, eglInitialize, P, int *, int *);
F(unsigned, eglChooseConfig, P, const int *, P *, int, int *);
F(P, eglCreatePbufferSurface, P, P, const int *);
F(unsigned, eglBindAPI, E);
F(P, eglCreateContext, P, P, P, const int *);
F(unsigned, eglMakeCurrent, P, P, P, P);
F(E, eglGetError, void);
F(unsigned, eglQueryDevicesEXT, int, P *, int *);
F(P, eglGetPlatformDisplayEXT, E, P, const int *);
F(const char *, glGetString, E);
F(E, glCreateShader, E);
F(void, glShaderSource, E, int, const char *const *, const int *);
F(void, glCompileShader, E);
F(void, glGetShaderiv, E, E, int *);
F(void, glGetShaderInfoLog, E, int, int *, char *);
F(E, glCreateProgram, void);
F(void, glAttachShader, E, E);
F(void, glLinkProgram, E);
F(void, glUseProgram, E);
F(void, glGenBuffers, int, E *);
F(void, glBindBuffer, E, E);
F(void, glBufferData, E, long, const void *, E);
F(void, glVertexAttribPointer, E, int, E, unsigned char, int, const void *);
F(void, glEnableVertexAttribArray, E);
F(void, glDrawArrays, E, int, int);
F(void, glFinish, void);
F(void, glViewport, int, int, int, int);
F(void, glEnable, E);
F(void, glBlendFunc, E, E);
F(void, glClearColor, float, float, float, float);
F(void, glClear, E);
F(int, glGetUniformLocation, E, const char *);
F(void, glUniform1f, int, float);
F(void, glReadPixels, int, int, int, int, E, E, void *);

#define W 2048
#define H 2048
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }

static E prog(const char *fs) {
    static const char *vs = "#version 300 es\nlayout(location=0) in vec2 p; out vec2 uv;\n"
                            "void main(){ uv = p * 0.5 + 0.5; gl_Position = vec4(p, 0.0, 1.0); }\n";
    const char *src[2] = {vs, fs};
    E p = glCreateProgram();
    for (int i = 0; i < 2; i++) {
        E s = glCreateShader(i ? 0x8B30 : 0x8B31); int ok = 0;
        glShaderSource(s, 1, &src[i], 0); glCompileShader(s); glGetShaderiv(s, 0x8B81, &ok);
        if (!ok) { char log[512]; glGetShaderInfoLog(s, 512, 0, log); printf("shader: %s\n", log); exit(1); }
        glAttachShader(p, s);
    }
    glLinkProgram(p); glUseProgram(p);
    return p;
}

int main(void) {
    void *egl = dlopen("libEGL.so.1", RTLD_NOW), *gl = dlopen("libGLESv2.so.2", RTLD_NOW);
    if (!egl || !gl) { printf("no EGL/GLES: %s\n", dlerror()); return 1; }
#define L(h, n) n = (__typeof__(n))dlsym(h, #n)
    L(egl, eglGetProcAddress); L(egl, eglInitialize); L(egl, eglChooseConfig); L(egl, eglCreatePbufferSurface);
    L(egl, eglBindAPI); L(egl, eglCreateContext); L(egl, eglMakeCurrent); L(egl, eglGetError);
    eglQueryDevicesEXT = (__typeof__(eglQueryDevicesEXT))eglGetProcAddress("eglQueryDevicesEXT");
    eglGetPlatformDisplayEXT = (__typeof__(eglGetPlatformDisplayEXT))eglGetProcAddress("eglGetPlatformDisplayEXT");
    P dev[8]; int nd = 0;
    if (!eglQueryDevicesEXT || !eglQueryDevicesEXT(8, dev, &nd) || !nd) { printf("no EGL devices (err %#x)\n", eglGetError()); return 1; }
    P dpy = eglGetPlatformDisplayEXT(0x313F, dev[0], 0); int maj, min;
    if (!eglInitialize(dpy, &maj, &min)) { printf("eglInitialize failed %#x\n", eglGetError()); return 1; }
    int ca[] = {0x3033, 1, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3038}; P cfg; int nc;
    eglChooseConfig(dpy, ca, &cfg, 1, &nc);
    int sa[] = {0x3057, W, 0x3056, H, 0x3038};
    P surf = eglCreatePbufferSurface(dpy, cfg, sa);
    eglBindAPI(0x30A0);
    int xa[] = {0x3098, 3, 0x3038};
    P ctx = eglCreateContext(dpy, cfg, 0, xa);
    if (!surf || !ctx || !eglMakeCurrent(dpy, surf, surf, ctx)) { printf("context failed %#x\n", eglGetError()); return 1; }
    L(gl, glGetString); L(gl, glCreateShader); L(gl, glShaderSource); L(gl, glCompileShader); L(gl, glGetShaderiv);
    L(gl, glGetShaderInfoLog); L(gl, glCreateProgram); L(gl, glAttachShader); L(gl, glLinkProgram); L(gl, glUseProgram);
    L(gl, glGenBuffers); L(gl, glBindBuffer); L(gl, glBufferData); L(gl, glVertexAttribPointer);
    L(gl, glEnableVertexAttribArray); L(gl, glDrawArrays); L(gl, glFinish); L(gl, glViewport); L(gl, glEnable);
    L(gl, glBlendFunc); L(gl, glClearColor); L(gl, glClear); L(gl, glGetUniformLocation); L(gl, glUniform1f); L(gl, glReadPixels);
    printf("EGL %d.%d renderer: %s | %s\n", maj, min, glGetString(0x1F01), glGetString(0x1F02));
    static const float q[] = {-1, -1, 1, -1, -1, 1, -1, 1, 1, -1, 1, 1};
    E vb; glGenBuffers(1, &vb); glBindBuffer(0x8892, vb); glBufferData(0x8892, sizeof q, q, 0x88E4);
    glVertexAttribPointer(0, 2, 0x1406, 0, 0, 0); glEnableVertexAttribArray(0); glViewport(0, 0, W, H);
    // fill: 400 blended full-screen quads, trivial shader
    E pf = prog("#version 300 es\nprecision highp float; in vec2 uv; uniform float k; out vec4 o;\n"
                "void main(){ o = vec4(uv * k, 0.01, 0.01); }\n");
    glEnable(0x0BE2); glBlendFunc(1, 1); glClearColor(0, 0, 0, 0); glClear(0x4000);
    glUniform1f(glGetUniformLocation(pf, "k"), 0.002f);
    glDrawArrays(4, 0, 6); glFinish();
    double t = now(); for (int i = 0; i < 400; i++) glDrawArrays(4, 0, 6); glFinish(); t = now() - t;
    double fill = 400.0 * W * H / t / 1e9;
    // ALU: 256 dependent FMA+sin per pixel, 20 full-screen passes
    E pa = prog("#version 300 es\nprecision highp float; in vec2 uv; uniform float k; out vec4 o;\n"
                "void main(){ float a = uv.x, b = uv.y; for (int i = 0; i < 256; i++){ a = a * b + k; b = sin(a) * 0.5 + b * 0.5; }"
                " o = vec4(a, b, 0.0, 1.0); }\n");
    glUniform1f(glGetUniformLocation(pa, "k"), 0.37f); glClear(0x4000);
    glDrawArrays(4, 0, 6); glFinish();
    t = now(); for (int i = 0; i < 20; i++) glDrawArrays(4, 0, 6); glFinish(); double ta = now() - t;
    double alu = 20.0 * W * H * 256 / ta / 1e9;
    static unsigned char px[W * H * 4]; glReadPixels(0, 0, W, H, 0x1908, 0x1401, px);
    uint64_t h = 1469598103934665603ull; for (long i = 0; i < (long)sizeof px; i++) h = (h ^ px[i]) * 1099511628211ull;
    printf("{\"fill_Gpix_s\":%.2f,\"alu_Giter_s\":%.2f,\"image\":\"%016llx\"}\n", fill, alu, (unsigned long long)h);
    return 0;
}
