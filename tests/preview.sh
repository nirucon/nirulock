#!/bin/sh
# `nirulock --preview` is an ordinary window, never a lock:
# * a bad settings file exits 2 and names the key; a missing one too;
# * the preview maps a window that is not override-redirect, sets no lock
#   marker on the root and writes no lock trace;
# * it holds no grab: a real lock started beside it takes both grabs;
# * Escape and a click close it with exit 0.
#
# usage: sh tests/preview.sh NIRULOCK_BINARY [DISPLAY]
# Its own Xvfb and config home; it never touches a real session.
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -u
BIN=$1
display=${2:-:192}
T=$(mktemp -d)
export HOME="$T" XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" DISPLAY="$display"
mkdir -p "$T/config/niruui" "$T/state"
CONF="$T/preview.toml"
PREVIEW=; LOCK=; XVFB=
cleanup() {
  [ -z "$PREVIEW" ] || { kill "$PREVIEW" 2>/dev/null; wait "$PREVIEW" 2>/dev/null; }
  [ -z "$LOCK" ] || { kill "$LOCK" 2>/dev/null; wait "$LOCK" 2>/dev/null; }
  [ -z "$XVFB" ] || { kill "$XVFB" 2>/dev/null; wait "$XVFB" 2>/dev/null; }
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fails=0
ok() { printf 'OK   %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; fails=$((fails + 1)); }

printf 'layout = "amiga"\n' > "$CONF"
"$BIN" --preview --config-file "$CONF" > /dev/null 2> "$T/err"
rc=$?
[ "$rc" -eq 2 ] && grep -q 'layout = "amiga"' "$T/err" \
  && ok "a bad value exits 2 and is named" || bad "bad value: exit $rc, $(cat "$T/err")"
"$BIN" --preview --config-file "$T/missing.toml" > /dev/null 2> "$T/err"
rc=$?
[ "$rc" -eq 2 ] && ok "a missing settings file exits 2" || bad "missing file: exit $rc"

Xvfb "$display" -screen 0 1600x1000x24 -nolisten tcp -noreset >/dev/null 2>&1 &
XVFB=$!
for _ in $(seq 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done

# The preview window: found by its class, mapped, not override-redirect.
start_preview() {
  "$BIN" --preview --config-file "$CONF" > "$T/preview.log" 2>&1 &
  PREVIEW=$!
  WIN=
  for _ in $(seq 50); do
    WIN=$(xdotool search --onlyvisible --class nirulock-preview 2>/dev/null | head -1)
    [ -n "$WIN" ] && break
    sleep 0.1
  done
}
wait_exit() { # PID SECONDS: the exit status, or 255 when it still runs
  for _ in $(seq $(($2 * 10))); do
    kill -0 "$1" 2>/dev/null || { wait "$1"; return $?; }
    sleep 0.1
  done
  return 255
}

printf 'layout = "minimal"\n' > "$CONF"
start_preview
if [ -n "$WIN" ]; then ok "the preview maps a window"; else bad "no preview window"; cat "$T/preview.log"; fi
if [ -n "$WIN" ]; then
  xwininfo -id "$WIN" | grep -q 'Override Redirect State: no' \
    && ok "the window is not override-redirect" || bad "override-redirect window"
  geo=$(xwininfo -id "$WIN" | awk '/Width:/{w=$2} /Height:/{h=$2} END{print w"x"h}')
  [ "$geo" != "1600x1000" ] && ok "it does not cover the screen ($geo)" || bad "it covers the screen"
fi
xprop -root _NIRU_LOCK_READY 2>/dev/null | grep -q 'not found\|no such atom' \
  && ok "no lock marker on the root" || bad "lock marker: $(xprop -root _NIRU_LOCK_READY)"
[ ! -e "$T/state/nirulock/trace.log" ] && ok "no lock trace written" || bad "a lock trace was written"

# A real lock beside it takes both grabs: the preview holds none.
"$BIN" > "$T/lock.log" 2>&1 &
LOCK=$!
ready=
for _ in $(seq 60); do
  xprop -root _NIRU_LOCK_READY 2>/dev/null | grep -q 'window id' && { ready=1; break; }
  kill -0 "$LOCK" 2>/dev/null || break
  sleep 0.1
done
[ -n "$ready" ] && ok "a real lock takes the grabs while the preview runs" \
  || bad "the real lock did not get ready: $(cat "$T/lock.log")"
kill "$LOCK" 2>/dev/null; wait "$LOCK" 2>/dev/null; LOCK=
kill -0 "$PREVIEW" 2>/dev/null && ok "the preview is still open" || bad "the preview ended"

# Typing and Enter never end it; Escape does, with exit 0.
if [ -n "$WIN" ]; then
  xdotool mousemove --window "$WIN" 40 40
  sleep 0.3
  xdotool type --delay 20 "secret"; xdotool key Return
  sleep 0.5
  kill -0 "$PREVIEW" 2>/dev/null && ok "typing and Enter keep it open" || bad "Enter ended it"
  xdotool key Escape
  wait_exit "$PREVIEW" 5; rc=$?
  PREVIEW=
  [ "$rc" -eq 0 ] && ok "Escape closes it (exit 0)" || bad "Escape: status $rc"
fi

# A click closes it too.
printf 'layout = "haxxrain-calm"\n' > "$CONF"
start_preview
if [ -n "$WIN" ]; then
  sleep 0.5
  xdotool mousemove --window "$WIN" 60 60 click 1
  wait_exit "$PREVIEW" 5; rc=$?
  PREVIEW=
  [ "$rc" -eq 0 ] && ok "a click closes it (exit 0)" || bad "click: status $rc"
else
  bad "no haxxrain-calm preview window"; cat "$T/preview.log"
fi

[ "$fails" -eq 0 ] && echo "preview check passed" || { echo "$fails preview check(s) failed"; exit 1; }
