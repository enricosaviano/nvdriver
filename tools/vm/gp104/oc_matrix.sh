#!/bin/sh
# Host (test host): record every gp104_oc / gp104_oc_mem variant (oc_record.sh), skipping built ones.
cd "$(dirname "$0")/../../.."
for c in 0 200 250; do for m in 0 1000 1200 1400 1600 1800 2000; do
  [ $c = 0 ] && [ $m = 0 ] && continue
  [ -f target/gp104/oc/gp104-oc-c$c-m$m.fw ] && continue
  echo "== c$c m$m $(date +%T)"
  sh tools/vm/gp104/oc_record.sh $c $m 2>&1 | grep -E "MHz|now|OK|skip|no set|tainted|D-state|Error|rror" | tr -s ' ' | tr '\n' ' '; echo
  [ -f target/gp104/oc/gp104-oc-c$c-m$m.fw ] || { echo "FAILED c$c m$m"; exit 1; }
done; done
echo MATRIX_DONE
