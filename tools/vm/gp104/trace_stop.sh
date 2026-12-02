# Guest: stop mmiotrace and flush the reader.
T=/sys/kernel/tracing
echo "MARK end" > $T/trace_marker
sleep 2
echo nop > $T/current_tracer
sleep 2
kill $(cat /tmp/trace_pid) 2>/dev/null
sync
ls -la /repo/target/gp104/
