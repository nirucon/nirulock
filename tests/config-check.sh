#!/bin/sh
# lock.toml with values that cannot be used:
# * `nirulock --config` exits non-zero and names each key, its value and
#   what is allowed; unknown keys are listed as ignored;
# * a lock started with that file still locks, each bad key with its
#   default (never fail open), and says why on stderr.
#
# usage: sh tests/config-check.sh NIRULOCK_BINARY [DISPLAY]
# Its own Xvfb and config home; it never touches a real session.
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -u
BIN=$1
display=${2:-:186}
T=$(mktemp -d)
export HOME="$T" XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" DISPLAY="$display"
mkdir -p "$T/config/niruui"
CONF="$T/config/niruui/lock.toml"
LOCK=; XVFB=
cleanup() {
  [ -z "$LOCK" ] || { kill "$LOCK" 2>/dev/null; wait "$LOCK" 2>/dev/null; }
  [ -z "$XVFB" ] || { kill "$XVFB" 2>/dev/null; wait "$XVFB" 2>/dev/null; }
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fails=0
ok() { printf 'OK   %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; fails=$((fails + 1)); }
check() { # RC_WANT
  "$BIN" --config > "$T/out" 2> "$T/err"
  rc=$?
  [ "$rc" -eq "$1" ]
}

printf 'layout = "amiga"\nfont_size = 2\nprompt_echo = "count"\n[board]\nshow_details = "yes"\n' > "$CONF"
if check 1; then ok "--config exits 1 on bad values"; else bad "--config exit $rc on bad values"; fi
grep -q 'layout = "amiga": must be ascii-cava, .*hifi, board, noir' "$T/err" \
  && ok "it names the unknown layout and the allowed ones" || bad "no layout message: $(cat "$T/err")"
grep -q 'font_size = 2: must be a number from 8 to 400' "$T/err" \
  && ok "it names a value out of range" || bad "no font_size message: $(cat "$T/err")"
grep -q 'board = .*show_details must be true or false' "$T/err" \
  && ok "it names a bad value in a table" || bad "no board message: $(cat "$T/err")"
grep -q '^layout: haxxrain-calm$' "$T/out" \
  && ok "the description shows the default for the bad key" || bad "no description: $(cat "$T/out")"

printf 'layout = "noir"\nlayuot = "demo"\n' > "$CONF"
if check 0 && [ ! -s "$T/err" ]; then ok "a good file with an unknown key exits 0, nothing on stderr"; else bad "good file: exit $rc, $(cat "$T/err")"; fi
grep -q '^unknown keys (ignored): layuot$' "$T/out" && ok "the unknown key is listed" || bad "unknown key not listed"
grep -q '^layout: noir$' "$T/out" && ok "the good value applies" || bad "layout noir not applied"

printf 'layout = "noir\n' > "$CONF"
if check 1; then ok "broken TOML exits 1"; else bad "broken TOML exit $rc"; fi

# A lock with bad values still locks, with the defaults for those keys.
printf 'layout = "amiga"\nvisual = "loud"\nfont_size = 2\n' > "$CONF"
Xvfb "$display" -screen 0 1024x768x24 -nolisten tcp -noreset >/dev/null 2>&1 &
XVFB=$!
sleep 1.5
"$BIN" > "$T/lock.log" 2>&1 &
LOCK=$!
i=0
until xprop -root _NIRU_LOCK_READY 2>/dev/null | grep -q 'window id'; do
  i=$((i + 1))
  if [ "$i" -gt 100 ] || ! kill -0 "$LOCK" 2>/dev/null; then
    bad "a lock with bad values did not lock: $(cat "$T/lock.log")"
    exit 1
  fi
  sleep 0.1
done
ok "a lock with bad values locks"
xdotool key Escape Return
sleep 1
kill -0 "$LOCK" 2>/dev/null && ok "it stays locked" || bad "the lock exited"
grep -q 'layout = "amiga": must be .*; using the default' "$T/lock.log" \
  && grep -q 'visual = "loud"' "$T/lock.log" \
  && ok "it says which keys use their default" || bad "no warning in the lock log: $(cat "$T/lock.log")"
[ "$fails" -eq 0 ] || exit 1
echo "config check passed"
