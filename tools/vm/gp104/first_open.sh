# Guest: trigger the nvidia_rs first open on $GPU_BDF and print the result + bring-up notes.
# Usage inside run_vfio_guest.py --cmd: . /repo/tools/vm/gp104/first_open.sh
NODE=/dev/nvidia-rs-$GPU_BDF
i=0; while [ ! -e "$NODE" ] && [ $i -lt 50 ]; do sleep 0.1; i=$((i+1)); done
python3 -c "
import os, errno, sys
try:
    os.close(os.open('$NODE', os.O_RDWR)); print('FIRST_OPEN ok')
except OSError as e:
    print('FIRST_OPEN errno', e.errno, errno.errorcode.get(e.errno))
"
dmesg | grep -E 'nvidia_rs' | grep -vE 'taints|verification' | sed 's/^\[ *[0-9.]*\] //' | tail -n ${NOTES:-80}
