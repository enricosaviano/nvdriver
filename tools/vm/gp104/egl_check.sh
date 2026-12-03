#!/bin/sh
# Guest: headless EGL (device platform) on the NVIDIA GL stack.
ls /dev/nvidia* /dev/dri 2>&1 | tr "\n" " "; echo
timeout 60 /repo/target/gp104/egl_bench
