#!/bin/sh
# Guest: register snapshot (read only) while egl_bench stalls. Usage: egl_peek.sh <tag>
D=$(for d in /sys/bus/pci/devices/*; do [ "$(cat $d/vendor)" = 0x10de ] && basename $d; done | head -1)
sh /repo/tools/vm/gp104/egl_io.sh $1 &
sleep 7
python3 /repo/tools/vm/gp104/bar0_peek.py $D 100:40 2000:1c0 2a00:40 2640:10 3000:20 800000:8 40000:80 \
    2800:40 2a00:8 400100:10 400700:10 409c00:20 409840:10 404000:8 405840:4 406000:4 409800:20 409400:10 409b00:10 100c80:10 100e20:10 \
    > /repo/target/gp104/eglpeek-$1.txt
wait
echo PEEK_DONE $(wc -l < /repo/target/gp104/eglpeek-$1.txt)
