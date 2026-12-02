#!/usr/bin/env bash
# Builds and runs all four SSAI demo apps locally.
#   gateway     http://127.0.0.1:3000  <- open this in the browser
#   akaverse  http://127.0.0.1:3001  (origin)
#   ssai        http://127.0.0.1:3002  (ad service)
#   resizer     http://127.0.0.1:3003  (image resizer)
set -euo pipefail
cd "$(dirname "$0")"

pids=()
names=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
}
trap cleanup EXIT INT TERM

start() {
  local dir=$1 port=$2
  echo "Starting $dir on :$port"
  (cd "$dir" && exec spin up --build --listen "127.0.0.1:$port") &
  pids+=($!)
  names+=("$dir")
}

start ssai-akaverse 3001
start ssai 3002
start ssai-image-resizer 3003
start ssai-gateway 3000

echo "Demo: http://127.0.0.1:3000  (Ctrl+C to stop)"

# If any app exits (build error, port in use, crash), stop all of them.
# Polling instead of `wait -n` keeps this working on macOS's bash 3.2.
while true; do
  for i in "${!pids[@]}"; do
    if ! kill -0 "${pids[$i]}" 2>/dev/null; then
      echo "error: ${names[$i]} exited; stopping the demo. Check its output above." >&2
      exit 1
    fi
  done
  sleep 1
done
