#!/bin/sh
# Guest: final inference benchmark set. Usage: bench_all.sh <tag>
sh /repo/tools/vm/gp104/llama_run.sh $1
cat /repo/target/gp104/llama-$1.sum; grep -E 'pp512|tg128' /repo/target/gp104/llama-$1.bench
sh /repo/tools/vm/gp104/bench3b.sh $1
