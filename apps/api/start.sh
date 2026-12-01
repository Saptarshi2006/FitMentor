#!/bin/sh
set -eu

(MODE=http PORT=8002 python /app/planner.py) &
exec fitmentor-api
