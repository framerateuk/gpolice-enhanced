#!/bin/sh
# inst_test.sh FOLDER PROGRAM STEPS SECONDS: starts an installer program in ../FOLDER with test steps, stops it (and its game) after SECONDS.
cd "$(dirname "$0")/../$1" || exit 1
rm -f game/shot*.bmp game/enhanced.log
PSY_TEST="$3" ./$2 & pid=$!
i=0; while kill -0 $pid 2>/dev/null && [ $i -lt "$4" ]; do sleep 1; i=$((i+1)); [ -f game/enhanced.log ] && [ -z "$up" ] && up=$i && echo "game started after $i s"; done
if kill -0 $pid 2>/dev/null; then kill $pid; echo "stopped after $i s"; else wait $pid; echo "ended by itself after $i s, code $?"; fi
cat game/enhanced.log
