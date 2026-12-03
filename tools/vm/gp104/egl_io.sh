#!/bin/sh
# Guest: EGL bench forced onto the NVIDIA vendor library, RM ioctls logged. Usage: egl_io.sh <tag>
export __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json
rm -f /repo/target/gp104/egl-io-$1.txt
NV_IOCTL_LOG=/repo/target/gp104/egl-io-$1.txt LD_PRELOAD=/repo/target/gp104/ioctl_log.so timeout 60 /repo/target/gp104/egl_bench
echo RC=$?
