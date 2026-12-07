#!/bin/sh
# Records the catalog preview at 100x30 (hub/RECORDING.md): the boot and
# reveal, then the ride with a fish tossed, a squawk, the bell and a hop,
# keys sent through tmux. Ended by SIGTERM, then capped at 20 fps: the
# grass and clouds move every frame, so the raw cast is large. Needs tmux,
# asciinema 3 and uv (for pyte).
#
#   asciiverse/record-preview.sh target/release/pelican-ride asciiverse/pelican-ride.cast [seconds]
set -eu
binary=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
out=$(pwd)/$2
seconds=${3:-26}
here=$(cd "$(dirname "$0")" && pwd)
home=$(mktemp -d)
session=pelican-preview-$$
trap 'tmux kill-session -t "$session" 2>/dev/null; rm -rf "$home"' EXIT
mkdir "$home/bin" && cp "$binary" "$home/bin/pelican-ride"
cd "$home"  # nothing in the recording names a local path
tmux new-session -d -s "$session" -x 100 -y 30 -c "$home" \
  "HOME='$home' PATH='$home/bin:$PATH' TERM=xterm-256color COLORTERM=truecolor LANG=C.UTF-8 \
   asciinema rec --overwrite -q --window-size 100x30 --idle-time-limit 2 \
   --capture-env TERM,COLORTERM,LANG --title pelican.ride \
   --command 'timeout --foreground -s TERM $seconds pelican-ride' '$home/raw.cast'"
key() { sleep "$1"; tmux send-keys -t "$session" "$2"; }
key 10 f      # a fish from the sky, caught and gulped
key 3 s       # squawk
key 2.5 b     # bell
key 2.5 Space # hop
key 2 w       # wave
while tmux has-session -t "$session" 2>/dev/null; do sleep 0.5; done  # asciinema ends with the timeout
sleep 1
uv run -q --with pyte python -I "$here/cast-cap-fps.py" "$home/raw.cast" "$out" 20
