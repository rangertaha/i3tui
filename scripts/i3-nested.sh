#!/usr/bin/env bash
# The i3 client against a real i3, end to end. Local only, never in CI.
#
#     scripts/i3-nested.sh        (or make i3-nested)
#
# Starts Xephyr on a free display, an i3 in it with a config of its own
# and its socket in a temporary folder, then runs the ignored tests in
# crates/i3tui-runtime/tests/i3_real.rs with $I3SOCK pointing there:
# queries, commands, events, and the i3: source coming back after an
# `i3-msg restart`. With no display to open Xephyr's window on, it uses
# Xvfb instead when that's there. Skipped, exit 0, when Xephyr or i3
# isn't installed.
set -euo pipefail

cd "$(dirname "$0")/.."

skip() {
    echo "i3-nested: skipped: $1"
    exit 0
}

command -v i3 >/dev/null || skip "i3 isn't installed"
command -v Xephyr >/dev/null || skip "Xephyr isn't installed"
if [ -n "${DISPLAY:-}" ]; then
    server=(Xephyr -screen 1280x800 -nolisten tcp -br -ac)
elif command -v Xvfb >/dev/null; then
    server=(Xvfb -screen 0 1280x800x24 -nolisten tcp)
else
    skip "no display for Xephyr to open on, and no Xvfb"
fi

# The first display with no socket.
n=20
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do
    n=$((n + 1))
done
display=":$n"

work=$(mktemp -d)
pids=()
cleanup() {
    for pid in "${pids[@]}"; do
        kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

"${server[@]}" "$display" >"$work/x.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    [ -e "/tmp/.X11-unix/X$n" ] && break
    sleep 0.1
done
[ -e "/tmp/.X11-unix/X$n" ] || { cat "$work/x.log"; echo "i3-nested: the X server didn't start"; exit 1; }

# The socket's path is in the config, so it stays the same across a
# restart, as it does for a desktop's i3.
cat >"$work/config" <<EOF
# i3 config file (v4)
font pango:monospace 8
ipc-socket $work/ipc.sock
mode "resize" {
    bindsym Escape mode "default"
}
EOF
DISPLAY="$display" i3 -c "$work/config" >"$work/i3.log" 2>&1 &
pids+=($!)
for _ in $(seq 50); do
    [ -S "$work/ipc.sock" ] && break
    sleep 0.1
done
[ -S "$work/ipc.sock" ] || { cat "$work/i3.log"; echo "i3-nested: i3 didn't start"; exit 1; }

echo "i3-nested: i3 on $display, socket $work/ipc.sock"
I3SOCK="$work/ipc.sock" DISPLAY="$display" \
    cargo test -p i3tui-runtime --test i3_real -- --ignored --test-threads=1
