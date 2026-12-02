# Guest: start mmiotrace before the original driver maps BAR0/BAR1/BAR3.
mkdir -p /sys/kernel/tracing /repo/target/gp104
mount -t tracefs nodev /sys/kernel/tracing 2>/dev/null
T=/sys/kernel/tracing
echo 262144 > $T/buffer_size_kb
echo mmiotrace > $T/current_tracer
cat $T/trace_pipe > /repo/target/gp104/mmiotrace-$TRACE_TAG.txt &
echo $! > /tmp/trace_pid
sleep 1
echo "MARK pre-insmod" > $T/trace_marker
