#!/bin/sh
# A locked CAVA layout must stop its 30 fps repaint during silence and resume
# on sound. Ported from NIRUSCREENSAVER's resource check: an isolated Xvfb,
# a fixture `cava` on PATH, and the lock's own CPU time from /proc.
#
# usage: sh tests/resource-check.sh NIRULOCK_BINARY [check|baseline]
# `baseline` prints the numbers without enforcing them (for older releases).
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=${1:?path to nirulock}
MODE=${2:-check}
TEST=$(mktemp -d)
LOCK=; XVFB=
cleanup() {
  if [ -n "$LOCK" ]; then kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; fi
  pkill -f "$TEST/bin/cava" 2>/dev/null || :
  if [ -n "$XVFB" ]; then kill "$XVFB" 2>/dev/null || :; wait "$XVFB" 2>/dev/null || :; fi
  rm -rf "$TEST"
}
trap cleanup EXIT INT TERM
fail() { printf 'FAIL %s\n' "$1"; [ "$MODE" = baseline ] || exit 1; }
mkdir -p "$TEST/bin" "$TEST/config" "$TEST/state"
# 48 bars of 16 bits each.
head -c 96 /dev/zero > "$TEST/zero"
# Fixture CAVA: raw 16-bit frames at about 30 fps; silence unless $TEST/sound
# exists, and then random levels so the bars keep moving. (Two alternating
# levels would alias with the 200 ms screenshots: every frame is painted as it
# arrives, so shots six frames apart showed the same image.)
cat > "$TEST/bin/cava" <<HELPER
#!/bin/sh
while :; do
  if [ -e "$TEST/sound" ]; then
    head -c 96 /dev/urandom || exit
  else
    cat "$TEST/zero" || exit
  fi
  sleep 0.033
done
HELPER
chmod +x "$TEST/bin/cava"
# A free display (never one this script did not start) and a private HOME
# and XDG tree: nothing of the user's is read, and no pause music is found.
n=${XVFB_DISPLAY:-96}
while [ -e "/tmp/.X11-unix/X$n" ] || [ -e "/tmp/.X$n-lock" ]; do n=$((n + 1)); done
export PATH="$TEST/bin:$PATH" DISPLAY=":$n" HOME="$TEST/home"
export XDG_CONFIG_HOME="$TEST/config" XDG_STATE_HOME="$TEST/state" XDG_DATA_HOME="$TEST/data"
export XDG_CACHE_HOME="$TEST/cache" XDG_RUNTIME_DIR="$TEST/run"
# The fixture CAVA is the spectrum here: never an installed NIRUAUVI
# (spectrum_source auto would prefer it, and it hears no sound).
export NIRUAUVI_BIN="$TEST/no-niruauvi"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
mkdir -m 700 "$XDG_RUNTIME_DIR"
Xvfb "$DISPLAY" -screen 0 1024x768x24 -nolisten tcp -noreset > "$TEST/xvfb.log" 2>&1 & XVFB=$!
sleep 1
tck=$(getconf CLK_TCK)
ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
# CPU percent of one process over $2 seconds.
cpu() {
  a=$(ticks "$1"); sleep "$2"; b=$(ticks "$1")
  awk -v a="$a" -v b="$b" -v t="$tck" -v s="$2" 'BEGIN { printf "%.2f", (b - a) * 100 / t / s }'
}
# Distinct root images among five shots 200 ms apart. Only the pixels are
# compared: some xwd builds leave uninitialized bytes in the header.
pixels() {
  python3 -I -c 'import hashlib, sys
d = sys.stdin.buffer.read()
header = int.from_bytes(d[0:4], "big")
colours = int.from_bytes(d[76:80], "big")
print(hashlib.md5(d[header + 12 * colours:]).hexdigest())'
}
# Without xwd, ffmpeg's x11grab takes the shot (raw pixels, no header).
shot() {
  if command -v xwd > /dev/null; then
    xwd -root -silent | pixels
  else
    ffmpeg -loglevel error -f x11grab -video_size 1024x768 -i "$DISPLAY" \
      -frames:v 1 -f rawvideo - | md5sum | cut -d ' ' -f1
  fi
}
frames() {
  for _ in 1 2 3 4 5; do shot; sleep 0.2; done | sort -u | wc -l
}
# The spectrum alone, as before 0.19: CAVA runs whenever the display is on.
mkdir -p "$TEST/config/niruui"
printf 'layout = "cava"\nvisual = "cava"\n' > "$TEST/config/niruui/lock.toml"
touch "$TEST/sound"
"$BIN" > "$TEST/lock.log" 2>&1 & LOCK=$!
sleep 2
kill -0 "$LOCK" || { cat "$TEST/lock.log"; exit 1; }
live_cpu=$(cpu "$LOCK" 3)
live_frames=$(frames)
printf 'sound:   nirulock %s%% CPU, %s distinct frames of 5\n' "$live_cpu" "$live_frames"
[ "$live_frames" -gt 1 ] || fail "the spectrum did not animate with sound"

rm -f "$TEST/sound"
sleep 3
silent_cpu=$(cpu "$LOCK" 6)
silent_frames=$(frames)
printf 'silence: nirulock %s%% CPU, %s distinct frames of 5\n' "$silent_cpu" "$silent_frames"
[ "$silent_frames" -eq 1 ] || fail "the 30 fps repaint continued during silence"
awk -v c="$silent_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "silent CPU above 0.3%"
pgrep -f "$TEST/bin/cava" > /dev/null || fail "the CAVA child stopped while the display was on"

touch "$TEST/sound"
sleep 1
resumed_frames=$(frames)
printf 'resumed: %s distinct frames of 5 within 1 s of sound\n' "$resumed_frames"
[ "$resumed_frames" -gt 1 ] || fail "the spectrum did not resume on sound"
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: silence stops the repaint (%s%% CPU), sound resumes it\n' "$silent_cpu"

# The cava layout with visual = "auto" (the default) without a sound server:
# quotes, never CAVA, even while the fixture would play, and a static screen
# between changes.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "cava"\n' > "$TEST/config/niruui/lock.toml"
touch "$TEST/sound"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-auto.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-auto.log"; exit 1; }
quotes=$TEST/config/niru/quotes
for name in havamal-en havamal-sv stoic-en stoic-sv; do
  [ -f "$quotes/$name.txt" ] || fail "the collection $name was not written"
  [ "$(stat -c %a "$quotes/$name.txt")" = 644 ] || fail "$name.txt is not 0644"
done
grep -q 'runeberg.org/eddan' "$quotes/havamal-sv.txt" || fail "havamal-sv lacks its source"
pgrep -f "$TEST/bin/cava" > /dev/null && fail "CAVA started without music"
auto_cpu=$(cpu "$LOCK" 6)
auto_frames=$(frames)
printf 'quotes:  nirulock %s%% CPU, %s distinct frames of 5, no CAVA\n' "$auto_cpu" "$auto_frames"
[ "$auto_frames" -eq 1 ] || fail "the quote view repainted between changes"
awk -v c="$auto_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "quote view CPU above 0.3%"
# An existing directory is never written into: an edited collection stays
# edited and a deleted one stays deleted.
printf 'My own quote\n' > "$quotes/havamal-en.txt"
rm "$quotes/stoic-sv.txt"
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-auto.log" 2>&1 & LOCK=$!
sleep 2
[ "$(cat "$quotes/havamal-en.txt")" = "My own quote" ] || fail "a collection was overwritten"
[ ! -e "$quotes/stoic-sv.txt" ] || fail "a deleted collection was recreated"
printf 'PASS: without music the panel shows quotes and CAVA never starts\n'

# The ascii-cava layout (the default before 0.50.0) without a sound
# server: no CAVA and no quote collections, the banner typed and then only
# the cursor blinking (at most two distinct frames), at idle CPU.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "ascii-cava"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-ascii.log" 2>&1 & LOCK=$!
sleep 9
kill -0 "$LOCK" || { cat "$TEST/lock-ascii.log"; exit 1; }
pgrep -f "$TEST/bin/cava" > /dev/null && fail "CAVA started in ascii-cava without music"
ascii_cpu=$(cpu "$LOCK" 6)
ascii_frames=$(frames)
printf 'ascii:   nirulock %s%% CPU, %s distinct frames of 5 (the cursor blinks), no CAVA\n' "$ascii_cpu" "$ascii_frames"
[ "$ascii_frames" -le 2 ] || fail "ascii-cava repainted more than the cursor"
awk -v c="$ascii_cpu" 'BEGIN { exit !(c <= 0.5) }' || fail "ascii-cava CPU above 0.5%"
printf 'PASS: ascii-cava stays still but for the cursor, without CAVA\n'

# The demo layout without a sound server: it animates (raster bars, logo,
# scroller) at about 25 frames a second, frugally, and with the display off
# it stops drawing altogether.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "demo"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-demo.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-demo.log"; exit 1; }
pgrep -f "$TEST/bin/cava" > /dev/null && fail "CAVA started in demo without music"
demo_cpu=$(cpu "$LOCK" 6)
demo_frames=$(frames)
printf 'demo:    nirulock %s%% CPU, %s distinct frames of 5\n' "$demo_cpu" "$demo_frames"
[ "$demo_frames" -ge 4 ] || fail "the demo did not animate"
awk -v c="$demo_cpu" 'BEGIN { exit !(c <= 5.0) }' || fail "demo CPU above 5%"
# Only where the server has DPMS (Xvfb usually has not).
if xset q 2>/dev/null | grep -q 'DPMS is' && xset dpms force off 2>/dev/null; then
  sleep 3
  off_cpu=$(cpu "$LOCK" 5)
  off_frames=$(frames)
  printf 'demo off: nirulock %s%% CPU, %s distinct frames of 5 with the display off\n' "$off_cpu" "$off_frames"
  [ "$off_frames" -eq 1 ] || fail "the demo drew with the display off"
  awk -v c="$off_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "demo CPU above 0.3% with the display off"
  xset dpms force on 2>/dev/null || :
  sleep 1.5
  on_frames=$(frames)
  [ "$on_frames" -ge 4 ] || fail "the demo did not resume with the display on"
  printf 'PASS: the demo rests with the display off and resumes\n'
else
  printf 'demo off: skipped, this X server has no DPMS\n'
fi
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: the demo animates frugally\n'

# Frugal mode (on battery, _NIRUX_FRUGAL = "1" on the root): the demo still
# animates by default; only battery_saver = true makes it a still scene.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
xprop -root -f _NIRUX_FRUGAL 8s -set _NIRUX_FRUGAL 1
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-frugal.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-frugal.log"; exit 1; }
frugal_frames=$(frames)
printf 'demo on battery: %s distinct frames of 5\n' "$frugal_frames"
[ "$frugal_frames" -ge 4 ] || fail "on battery the demo did not animate by default"
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "demo"\nbattery_saver = true\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-frugal-saver.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-frugal-saver.log"; exit 1; }
saver_frames=$(frames)
printf 'demo on battery with battery_saver: %s distinct frames of 5\n' "$saver_frames"
# Still; two when the clock turns a minute in between.
[ "$saver_frames" -le 2 ] || fail "battery_saver = true did not keep the lock still on battery"
xprop -root -remove _NIRUX_FRUGAL
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: on battery the full look by default, a still scene with battery_saver\n'

# The attract layout without a sound server: the game plays itself at about
# 25 frames a second, frugally, and with the display off it stops drawing.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "attract"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-attract.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-attract.log"; exit 1; }
attract_cpu=$(cpu "$LOCK" 6)
attract_frames=$(frames)
printf 'attract: nirulock %s%% CPU, %s distinct frames of 5\n' "$attract_cpu" "$attract_frames"
# The title screen moves slowly at times: three of five is enough.
[ "$attract_frames" -ge 3 ] || fail "the attract mode did not animate"
awk -v c="$attract_cpu" 'BEGIN { exit !(c <= 5.0) }' || fail "attract CPU above 5%"
if xset q 2>/dev/null | grep -q 'DPMS is' && xset dpms force off 2>/dev/null; then
  sleep 3
  off_cpu=$(cpu "$LOCK" 5)
  off_frames=$(frames)
  printf 'attract off: nirulock %s%% CPU, %s distinct frames of 5 with the display off\n' "$off_cpu" "$off_frames"
  [ "$off_frames" -eq 1 ] || fail "the attract mode drew with the display off"
  awk -v c="$off_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "attract CPU above 0.3% with the display off"
  xset dpms force on 2>/dev/null || :
  sleep 1.5
  on_frames=$(frames)
  [ "$on_frames" -ge 4 ] || fail "the attract mode did not resume with the display on"
  printf 'PASS: the attract mode rests with the display off and resumes\n'
else
  printf 'attract off: skipped, this X server has no DPMS\n'
fi
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: the attract mode plays frugally\n'

# The satie layout: the picture loads (with border stripes) at about 25
# frames a second, then rests and costs nearly nothing.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "satie"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-satie.log" 2>&1 & LOCK=$!
sleep 7
kill -0 "$LOCK" || { cat "$TEST/lock-satie.log"; exit 1; }
loading_cpu=$(cpu "$LOCK" 4)
loading_frames=$(frames)
printf 'satie loading: nirulock %s%% CPU, %s distinct frames of 5\n' "$loading_cpu" "$loading_frames"
[ "$loading_frames" -ge 4 ] || fail "the satie picture did not load visibly"
awk -v c="$loading_cpu" 'BEGIN { exit !(c <= 5.0) }' || fail "satie loading CPU above 5%"
sleep 14
rest_cpu=$(cpu "$LOCK" 6)
rest_frames=$(frames)
printf 'satie loaded: nirulock %s%% CPU, %s distinct frames of 5\n' "$rest_cpu" "$rest_frames"
# Two when the clock turns a minute in between.
[ "$rest_frames" -le 2 ] || fail "the loaded satie picture kept changing"
awk -v c="$rest_cpu" 'BEGIN { exit !(c <= 0.5) }' || fail "satie CPU above 0.5% at rest"
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: the satie picture loads and then rests\n'

# The bbs layout: the modem dials and the board arrives, then it rests with
# only the cursor blinking and costs nearly nothing.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "bbs"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-bbs.log" 2>&1 & LOCK=$!
sleep 2.5
kill -0 "$LOCK" || { cat "$TEST/lock-bbs.log"; exit 1; }
call_cpu=$(cpu "$LOCK" 3)
call_frames=$(frames)
printf 'bbs call: nirulock %s%% CPU, %s distinct frames of 5\n' "$call_cpu" "$call_frames"
[ "$call_frames" -ge 2 ] || fail "the bbs call did not show"
awk -v c="$call_cpu" 'BEGIN { exit !(c <= 3.0) }' || fail "bbs CPU above 3% while calling"
sleep 8
rest_cpu=$(cpu "$LOCK" 6)
rest_frames=$(frames)
printf 'bbs online: nirulock %s%% CPU, %s distinct frames of 5\n' "$rest_cpu" "$rest_frames"
# The cursor blinks; three when the clock turns a minute in between.
[ "$rest_frames" -le 3 ] || fail "the bbs board kept changing"
awk -v c="$rest_cpu" 'BEGIN { exit !(c <= 0.5) }' || fail "bbs CPU above 0.5% at rest"
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: the bbs board arrives and then rests\n'

# The hacker layout: the console boots, opens its panes and then stays calm
# (a few small parts change four times a second); with reduced motion it
# keeps still.
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "hacker"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-hacker.log" 2>&1 & LOCK=$!
sleep 1
kill -0 "$LOCK" || { cat "$TEST/lock-hacker.log"; exit 1; }
boot_cpu=$(cpu "$LOCK" 3)
boot_frames=$(frames)
printf 'hacker boot: nirulock %s%% CPU, %s distinct frames of 5\n' "$boot_cpu" "$boot_frames"
[ "$boot_frames" -ge 2 ] || fail "the hacker boot did not show"
awk -v c="$boot_cpu" 'BEGIN { exit !(c <= 3.0) }' || fail "hacker CPU above 3% while booting"
sleep 4
rest_cpu=$(cpu "$LOCK" 10)
rest_frames=$(frames)
printf 'hacker console: nirulock %s%% CPU, %s distinct frames of 5\n' "$rest_cpu" "$rest_frames"
[ "$rest_frames" -ge 2 ] || fail "the hacker console did not move"
awk -v c="$rest_cpu" 'BEGIN { exit !(c <= 0.8) }' || fail "hacker CPU above 0.8% at rest"
kill -0 "$LOCK" || fail "the lock exited"
kill "$LOCK"; wait "$LOCK" 2>/dev/null || :; LOCK=
mkdir -p "$TEST/config/niruwm"
printf 'schema = 1\n[motion]\nreduced = true\n' > "$TEST/config/niruwm/appearance.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-hacker.log" 2>&1 & LOCK=$!
sleep 2
kill -0 "$LOCK" || { cat "$TEST/lock-hacker.log"; exit 1; }
still_cpu=$(cpu "$LOCK" 6)
still_frames=$(frames)
printf 'hacker reduced: nirulock %s%% CPU, %s distinct frames of 5\n' "$still_cpu" "$still_frames"
# Two when the clock turns a minute in between.
[ "$still_frames" -le 2 ] || fail "the hacker console moved with reduced motion"
awk -v c="$still_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "hacker CPU above 0.3% with reduced motion"
rm -f "$TEST/config/niruwm/appearance.toml"
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: the hacker console boots, stays calm, and keeps still with reduced motion\n'

# hifi, board and noir without a sound server. The rack and the board are
# drawn once and then rest (no frames, no wake-ups); the film keeps running
# at its 24 fps, within a CPU budget; with reduced motion all three keep
# still. (The hifi needles with sound need NIRUAUVI and a PipeWire: see
# tests/scene-check.sh.)
# The lock screen is the supervisor's child: measure that one.
screen() { pgrep -n -P "$LOCK" nirulock || echo "$LOCK"; }
away_from_minute() {
  # The board's clock flips at a new minute: measure away from one.
  while [ "$(date +%S | sed 's/^0//')" -ge 44 ]; do sleep 1; done
}
for layout in hifi board noir; do
  kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
  printf 'layout = "%s"\n' "$layout" > "$TEST/config/niruui/lock.toml"
  away_from_minute
  PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-$layout.log" 2>&1 & LOCK=$!
  sleep 3
  kill -0 "$LOCK" || { cat "$TEST/lock-$layout.log"; exit 1; }
  run_cpu=$(cpu "$(screen)" 6)
  run_frames=$(frames)
  printf '%s: nirulock %s%% CPU, %s distinct frames of 5\n' "$layout" "$run_cpu" "$run_frames"
  if [ "$layout" = noir ]; then
    [ "$run_frames" -ge 3 ] || fail "the noir film did not run"
    awk -v c="$run_cpu" 'BEGIN { exit !(c <= 40.0) }' || fail "noir CPU above 40%"
  else
    [ "$run_frames" -eq 1 ] || fail "the $layout layout repainted at rest"
    awk -v c="$run_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "$layout CPU above 0.3% at rest"
  fi
  kill -0 "$LOCK" || fail "the lock exited"
done
mkdir -p "$TEST/config/niruwm"
printf 'schema = 1\n[motion]\nreduced = true\n' > "$TEST/config/niruwm/appearance.toml"
for layout in hifi board noir; do
  kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
  printf 'layout = "%s"\n' "$layout" > "$TEST/config/niruui/lock.toml"
  away_from_minute
  PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-$layout.log" 2>&1 & LOCK=$!
  sleep 3
  kill -0 "$LOCK" || { cat "$TEST/lock-$layout.log"; exit 1; }
  still_cpu=$(cpu "$(screen)" 6)
  still_frames=$(frames)
  printf '%s reduced: nirulock %s%% CPU, %s distinct frames of 5\n' "$layout" "$still_cpu" "$still_frames"
  [ "$still_frames" -eq 1 ] || fail "the $layout layout moved with reduced motion"
  awk -v c="$still_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "$layout CPU above 0.3% with reduced motion"
  kill -0 "$LOCK" || fail "the lock exited"
done
rm -f "$TEST/config/niruwm/appearance.toml"
printf 'PASS: hifi and board rest at no cost, noir runs within budget, all keep still with reduced motion\n'

# NIRUX haxxrain: the rain runs at 15 fps within a small budget (only the
# cells that change are drawn), plays nothing, and keeps still with
# reduced motion.
kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "haxxrain"\n' > "$TEST/config/niruui/lock.toml"
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-haxxrain.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-haxxrain.log"; exit 1; }
run_cpu=$(cpu "$(screen)" 6)
run_frames=$(frames)
printf 'haxxrain: nirulock %s%% CPU, %s distinct frames of 5\n' "$run_cpu" "$run_frames"
[ "$run_frames" -ge 4 ] || fail "the haxxrain rain did not run"
awk -v c="$run_cpu" 'BEGIN { exit !(c <= 8.0) }' || fail "haxxrain CPU above 8%"
if pgrep -P "$(screen)" >/dev/null 2>&1; then fail "haxxrain started a player"; fi
kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
mkdir -p "$TEST/config/niruwm"
printf 'schema = 1\n[motion]\nreduced = true\n' > "$TEST/config/niruwm/appearance.toml"
away_from_minute
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-haxxrain.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-haxxrain.log"; exit 1; }
still_cpu=$(cpu "$(screen)" 6)
still_frames=$(frames)
printf 'haxxrain reduced: nirulock %s%% CPU, %s distinct frames of 5\n' "$still_cpu" "$still_frames"
[ "$still_frames" -eq 1 ] || fail "the haxxrain layout moved with reduced motion"
awk -v c="$still_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "haxxrain CPU above 0.3% with reduced motion"
rm -f "$TEST/config/niruwm/appearance.toml"
kill -0 "$LOCK" || fail "the lock exited"
printf 'PASS: haxxrain runs within budget, silent, and keeps still with reduced motion\n'

# haxxrain-calm: the same rain without the bands, within the same budget,
# silent; and the fallback without MIT-SHM draws the same way.
kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
printf 'layout = "haxxrain-calm"\n' > "$TEST/config/niruui/lock.toml"
for noshm in "" 1; do
  if [ -n "$noshm" ]; then export NIRU_NO_SHM=1; else unset NIRU_NO_SHM; fi
  PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-calm.log" 2>&1 & LOCK=$!
  sleep 3
  kill -0 "$LOCK" || { cat "$TEST/lock-calm.log"; exit 1; }
  calm_cpu=$(cpu "$(screen)" 6)
  calm_frames=$(frames)
  printf 'haxxrain-calm%s: nirulock %s%% CPU, %s distinct frames of 5\n' "${noshm:+ (no MIT-SHM)}" "$calm_cpu" "$calm_frames"
  [ "$calm_frames" -ge 4 ] || fail "the haxxrain-calm rain did not run"
  awk -v c="$calm_cpu" 'BEGIN { exit !(c <= 8.0) }' || fail "haxxrain-calm CPU above 8%"
  if pgrep -P "$(screen)" >/dev/null 2>&1; then fail "haxxrain-calm started a player"; fi
  kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
done
unset NIRU_NO_SHM
printf 'PASS: haxxrain-calm runs within budget and silent, with and without MIT-SHM\n'

# afkclock: only what changes is drawn, so it costs next to nothing: the
# colon blinks (the picture changes within a second), the CPU stays under
# 1 %, nothing plays; with reduced motion the colon stays lit and nothing
# changes away from a minute. vfd and flip, with and without MIT-SHM.
kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
for style in vfd flip; do
  for noshm in "" 1; do
    if [ -n "$noshm" ]; then export NIRU_NO_SHM=1; else unset NIRU_NO_SHM; fi
    printf 'layout = "afkclock"\n[afkclock]\nstyle = "%s"\n' "$style" > "$TEST/config/niruui/lock.toml"
    away_from_minute
    PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-afk.log" 2>&1 & LOCK=$!
    sleep 3
    kill -0 "$LOCK" || { cat "$TEST/lock-afk.log"; exit 1; }
    afk_cpu=$(cpu "$(screen)" 6)
    afk_frames=$(frames)
    printf 'afkclock %s%s: nirulock %s%% CPU, %s distinct frames of 5\n' "$style" "${noshm:+ (no MIT-SHM)}" "$afk_cpu" "$afk_frames"
    [ "$afk_frames" -ge 2 ] || fail "the afkclock colon did not blink"
    awk -v c="$afk_cpu" 'BEGIN { exit !(c <= 1.0) }' || fail "afkclock CPU above 1%"
    if pgrep -P "$(screen)" >/dev/null 2>&1; then fail "afkclock started a player"; fi
    kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
  done
done
unset NIRU_NO_SHM
mkdir -p "$TEST/config/niruwm"
printf 'schema = 1\n[motion]\nreduced = true\n' > "$TEST/config/niruwm/appearance.toml"
printf 'layout = "afkclock"\n' > "$TEST/config/niruui/lock.toml"
away_from_minute
PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-afk.log" 2>&1 & LOCK=$!
sleep 3
kill -0 "$LOCK" || { cat "$TEST/lock-afk.log"; exit 1; }
still_cpu=$(cpu "$(screen)" 6)
still_frames=$(frames)
printf 'afkclock reduced: nirulock %s%% CPU, %s distinct frames of 5\n' "$still_cpu" "$still_frames"
[ "$still_frames" -eq 1 ] || fail "afkclock changed with reduced motion"
awk -v c="$still_cpu" 'BEGIN { exit !(c <= 0.3) }' || fail "afkclock CPU above 0.3% with reduced motion"
rm -f "$TEST/config/niruwm/appearance.toml"
printf 'PASS: afkclock costs next to nothing, silent, with and without MIT-SHM, still with reduced motion\n'

# ready: the start screen changes twice a second (the time, the cursor),
# so the picture changes within a second; the CPU stays under 1 %, nothing
# plays. With and without the CRT, with and without MIT-SHM.
kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
for crt in subtle off; do
  for noshm in "" 1; do
    if [ -n "$noshm" ]; then export NIRU_NO_SHM=1; else unset NIRU_NO_SHM; fi
    printf 'layout = "ready"\n[ready]\ncrt = "%s"\n' "$crt" > "$TEST/config/niruui/lock.toml"
    PULSE_SERVER=unix:$TEST/no-server "$BIN" > "$TEST/lock-ready.log" 2>&1 & LOCK=$!
    sleep 3
    kill -0 "$LOCK" || { cat "$TEST/lock-ready.log"; exit 1; }
    ready_cpu=$(cpu "$(screen)" 6)
    ready_frames=$(frames)
    printf 'ready crt %s%s: nirulock %s%% CPU, %s distinct frames of 5\n' "$crt" "${noshm:+ (no MIT-SHM)}" "$ready_cpu" "$ready_frames"
    [ "$ready_frames" -ge 2 ] || fail "the ready cursor did not blink"
    awk -v c="$ready_cpu" 'BEGIN { exit !(c <= 1.0) }' || fail "ready CPU above 1%"
    if pgrep -P "$(screen)" >/dev/null 2>&1; then fail "ready started a player"; fi
    kill "$LOCK" 2>/dev/null || :; wait "$LOCK" 2>/dev/null || :; LOCK=
  done
done
unset NIRU_NO_SHM
printf 'PASS: ready costs next to nothing and is silent, with and without the CRT and MIT-SHM\n'
