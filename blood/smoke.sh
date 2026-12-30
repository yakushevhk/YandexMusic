#!/bin/sh
# Launch the built app for a few seconds and take a window screenshot.
set -eu
cd "$(dirname "$0")"
app=build/YandexMusic.app
out=${1:-}
name=${2:-YandexMusic}
log=$(mktemp)
trap 'rm -f "$log"' EXIT
"$app/Contents/MacOS/yandexmusic-blood" --seconds 8 >"$log" 2>&1 &
pid=$!
sleep 5
if [ -n "$out" ]; then
    /usr/sbin/screencapture -x "$out" || true
fi
kill -0 "$pid" || { cat "$log"; echo "smoke: app died early" >&2; exit 1; }
wait "$pid" || { cat "$log"; echo "smoke: app exited non-zero" >&2; exit 1; }
cat "$log"
echo "smoke: ok"
