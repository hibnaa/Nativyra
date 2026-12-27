#!/bin/bash
# run.sh EXE OUT.csv spec... : thin wrapper that drops everything except key columns on screen.
python -B "$(dirname "$0")/frames.py" "$@" | sed -E 's/size=|present_wall_//g'
