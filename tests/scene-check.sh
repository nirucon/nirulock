#!/bin/bash
# The hifi layout with real sound: in a private PipeWire whose only sink is
# a null sink (NIRUAUVI's tests/pw-env.sh), NIRUAUVI's synthetic music plays
# and the lock's needles must follow it on an even 60 fps clock, in stereo,
# and stop drawing once the music ends.
#
#   tests/scene-check.sh NIRULOCK_BINARY NIRUAUVI_BINARY PATH/TO/niruauvi/tests/pw-env.sh
#
# Skips (exit 77) without PipeWire, NIRUAUVI or Xvfb. Never touches the
# user's display or sound server.
set -euo pipefail
if [ -z "${PW_ENV_DIR:-}" ]; then
  [ -x "${2:-}" ] && [ -f "${3:-}" ] || { echo "SKIP: needs niruauvi and its tests/pw-env.sh"; exit 77; }
  command -v Xvfb >/dev/null || { echo "SKIP: Xvfb missing"; exit 77; }
  exec bash "$3" bash "$0" "$(readlink -f "$1")" "$(readlink -f "$2")"
fi
BIN=$1; AUVI=$2
T=$(mktemp -d); XVFB=; LOCK=; PLAY=
cleanup() {
  for p in $LOCK $PLAY $XVFB; do kill "$p" 2>/dev/null || :; done
  wait 2>/dev/null || :
  [ -z "${SCENE_KEEP_LOG:-}" ] || cp "$T/lock.log" "$SCENE_KEEP_LOG" 2>/dev/null || :
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() { echo "FAIL: $*"; exit 1; }
n=${XVFB_DISPLAY:-830}
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
export DISPLAY=:$n HOME=$T/home XDG_CONFIG_HOME=$T/config XDG_STATE_HOME=$T/state
export XDG_CACHE_HOME=$T/cache XDG_DATA_HOME=$T/data NIRUAUVI_BIN=$AUVI NIRU_SCENE_TRACE=1
mkdir -p "$HOME" "$XDG_CONFIG_HOME/niruui" "$XDG_STATE_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME"
printf 'layout = "hifi"\n[pause_music]\nenabled = false\n' > "$XDG_CONFIG_HOME/niruui/lock.toml"
Xvfb "$DISPLAY" -screen 0 1920x1080x24 -nolisten tcp -noreset >/dev/null 2>&1 & XVFB=$!
sleep 1
"$AUVI" bench play music 8 "$T/played" >/dev/null 2>&1 & PLAY=$!
sleep 0.3
"$BIN" > "$T/lock.log" 2>&1 & LOCK=$!
sleep 7
kill -0 "$LOCK" || { cat "$T/lock.log"; fail "the lock exited"; }
python3 -I - "$T/lock.log" <<'P' || fail "the needles did not follow the music smoothly"
import sys
rows = [l.split() for l in open(sys.argv[1]) if l.startswith("scene ") and " hifi " in l]
rows = [r for r in rows if float(r[1]) > 1.5]
t = [float(r[1]) for r in rows]
dt = sorted((b - a) * 1000 for a, b in zip(t, t[1:]))
needle = [int(r[4]) for r in rows]
stereo = sum(int(r[8]) for r in rows)
print(f"music: {len(t)} frames in {t[-1] - t[0]:.2f} s, interval p5 {dt[len(dt)//20]:.2f} ms, "
      f"median {dt[len(dt)//2]:.2f} ms, p95 {dt[len(dt)*19//20]:.2f} ms, needle up to {max(needle)}/8192")
x = [v / 8192 for v in needle]
jerk = sorted(abs(x[i + 3] - 3 * x[i + 2] + 3 * x[i + 1] - x[i]) for i in range(len(x) - 3))
print(f"needle jerk median {jerk[len(jerk)//2]:.5f}, p99 {jerk[len(jerk)*99//100]:.5f}")
ok = len(t) >= 250 and 16.0 <= dt[len(dt)//20] and dt[len(dt)*19//20] <= 17.5
ok = ok and max(needle) > 400 and stereo > len(rows) // 2
sys.exit(0 if ok else 1)
P
wait "$PLAY" 2>/dev/null || :; PLAY=
# The audio detector holds "playing" for a few seconds after a stream ends.
sleep 8
# The lock screen itself is the supervisor's child.
child=$(pgrep -n -P "$LOCK" nirulock || echo "$LOCK")
before=$(grep -c '^scene ' "$T/lock.log")
a=$(awk '{print $14 + $15}' "/proc/$child/stat"); sleep 4; b=$(awk '{print $14 + $15}' "/proc/$child/stat")
after=$(grep -c '^scene ' "$T/lock.log")
echo "silence: $((after - before)) frames and $((b - a)) CPU ticks in 4 s"
[ $((after - before)) -le 1 ] || fail "frames kept coming in silence"
[ $((b - a)) -le 2 ] || fail "CPU in silence"
echo "PASS: the needles follow NIRUAUVI's levels at 60 fps and the rack rests in silence"
