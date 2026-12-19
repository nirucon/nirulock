# Changelog

Releases before 0.22.0 are described in their GitHub release notes and the
git history.

## 0.51.0 (2026-12-19)

### Added

- haxxrain-calm: a steady line of the time away under the clock,
  `AFK 00:42` as in afkclock (hours and minutes since the last input,
  counted as for the other layouts), in the clock's font and the date's
  dimmer tone, at a fixed place; the other monitors show it under their
  clock and move it only with the logo. It changes once a minute (with
  reduced motion the lock also wakes for its minute). `show_afk = false`
  leaves it out. NIRUKIT 0.16.0.
- `nirulock --boot-look DIR` writes the haxxrain-calm logo (`logo.png`)
  and its colours (`look.toml`) for the active theme, drawn by the same
  NIRUKIT code as the lock screen: NIRUX passes them to NIRUSPLASH so GRUB
  and the boot splash show the same logo. Nothing is shown or locked.

## 0.50.0 (2026-12-19)

### Changed

- **haxxrain-calm is the default layout.** A lock.toml without `layout`
  (or a new installation) now shows NIRUX haxxrain calm: the binary rain,
  the chrome NIRUX logo and the clock, date and password field under it,
  silent and frugal (MIT-SHM, only what changes). `ascii-cava` ("NIRUX
  ascii" with the spectrum), the default until 0.49, is still there:
  `layout = "ascii-cava"`. A key with a value that cannot be used now falls
  back to `haxxrain-calm`. Like every haxxrain layout it is completely
  silent: no pause music on a manual lock and no typing click; a layout
  with sound (`ascii-cava`, `cava`, ...) brings them back. config.example.toml,
  the README and the tests follow (`tests/resource-check.sh`,
  `tests/pause-music-reason.sh` and `tests/typing-sound.sh` name
  `ascii-cava` for the cases that need its banner or its sound).

## 0.49.0 (2026-12-16)

### Added

- **The ready layout** (`layout = "ready"`, "NIRUX ready"): an original
  8-bit home computer start screen from NIRUKIT 0.15.0
  (`nirukit::retro::ready`): a border in the theme's accent, the NIRUX logo
  in block graphics, `**** NIRUX BASIC V0.15 ****`, `READY.`, a program
  that prints the time every second and the time away, and the password as
  a BASIC prompt (`LOGIN USER`, `PASSWORD? ****` with a blinking block
  cursor; `?SYNTAX ERROR` and `READY.` when it is wrong; Caps Lock as
  `?CAPS LOCK IS ON`). `[ready]`: `palette` (theme, classic, amber, green,
  mono), `border` (off, narrow, wide), `crt` (off, subtle, strong),
  `logo`, `afk`, `banner`, `real_figures`. Drawn through the haxxrain path
  (MIT-SHM, only the changed cells); it wakes twice a second. Measured in a
  private Xvfb at 1920x1200 under a 25 % CPU quota: about 0.07 % CPU and 2
  wakeups a second. `tests/resource-check.sh` checks it with and without
  the CRT and MIT-SHM.

- `nirulock --preview [--config-file PATH]`: the layout in an ordinary
  window (about 1280x800, at most 80 % of the screen) with the settings in
  PATH or lock.toml. No grab, no PAM, no lock marker, WM notice, trace,
  sound, pause music or display power; typing shows the echo, Enter the
  wrong-password look, Escape, a click or closing the window exits 0; a bad
  value exits 2. `tests/preview.sh` (in CI) checks that a real lock started
  beside it still takes both grabs.
- `show_afk = true`: the time away under the entry in the prompt-block
  layouts; false leaves the row empty.
- Layout switches, all on by default (the look as before): `[ascii]
  scanlines`, `[hacker] scanlines` and `boot`, `[bbs] dial` and `redial`,
  `[jussi] retune`, `[satie] reload`. A bad value keeps its default and is
  reported; `--config` lists the switches that are off.

## 0.48.0 (2026-12-16)

### Added

- **The afkclock layout** (`layout = "afkclock"`, "NIRUX afkclock"): a big
  segment clock, HH:MM about two thirds of the screen wide, in dim phosphor
  with scanlines, a soft glow and the unlit segments faintly showing; the
  colon blinks once a second. Under it the time away, `AFK 00:42`, then the
  chrome NIRUX logo and the prompt as in `haxxrain-calm` (without its small
  clock). The other monitors show the logo above the clock. Silent.
- `[afkclock]` in lock.toml: `style = "vfd"` (cyan green, the default),
  `"amber"`, `"flip"` (split-flap cards that turn over in 0.42 s when the
  minute changes, 30 frames a second drawn ahead through MIT-SHM) or
  `"accent"` (the theme's accent); `afk = false` hides the time away.
- The scene is `src/afkclock.rs`, shared verbatim with NIRUSCREENSAVER;
  `tests/twin-drift.sh` now compares it as well as `src/runes.rs`.

### Performance

- Only what changes is drawn: the background, faint segments and logo
  once, the colon's two dots twice a second, digits and time away once a
  minute. With reduced motion (or the battery saver) the colon stays lit
  and the cards do not turn: one change a minute. Every ten minutes the
  clock moves a few pixels (burn-in). Measured in a private Xvfb at
  1920x1200 with the process held to 25 % of a core (3 x 20 s):
  afkclock 0.15 to 0.49 % CPU and 2.0 to 2.3 wakeups a
  second (haxxrain-calm 2.4 to 4.5 % and 19 to 23), at most one late frame
  (the first colon blink after the first picture); at 3840x2160 0.36 % and
  2.3 a second (haxxrain-calm 8.6 to 9.1 % and 30 to 32). A minute with
  turning cards (flip, 65 s): 0.60 %, 16 card frames, 5 late. Reduced
  motion: 0.00 %, one picture. The first picture takes 0.16 to 0.31 s on
  that quarter core (0.8 s at 3840x2160); the haze is a 65-step lookup.

## 0.47.0 (2026-12-15)

### Changed

- The hifi, board and noir layouts send their changed rectangles through
  MIT-SHM (NIRUKIT's `paint::Upload`), so no image bytes go through the X
  socket. noir at 1920x1200: upload about 4 ms to 1 ms a frame; with the CPU
  held to a quarter of a core, late frames 325 to 80 per minute and sd 26
  to 12 ms; unthrottled CPU 21 to 15 %, wakeups 93 to 47 a second. Without
  MIT-SHM (or with `NIRU_NO_SHM=1`) the old PutImage path, the same pixels.
  Security unchanged.

## 0.46.0 (2026-12-15)

haxxrain smooth on a laptop's power saver, and `haxxrain-calm`. Built on
NIRUKIT 0.14.0.

- **haxxrain keeps its even 15 frames a second on a slow CPU** (a laptop
  on battery in its power saver), the same picture, the same frame rate.
  Each frame is now drawn one frame ahead, for its own deadline, and goes
  to the X server through shared memory (MIT-SHM) instead of the X socket;
  at the deadline the lock wakes to the microsecond and only copies it to
  the screen. Deadlines stay absolute, so one late frame does not shift
  the rest. A remote display or a server without MIT-SHM gets the same
  pixels the old way (`NIRU_NO_SHM=1` forces that).
  Measured against 0.45.0 in a private Xvfb at 1920x1200 with the CPU held
  to a quarter of one core (3 x 20 s): frame interval standard deviation
  14.5 to 5.8 ms, frames later than 83 ms 84 to 0, CPU 15.0 to 9.6 %.
  Unthrottled: 3.2 to 1.6 ms, CPU 6.8 to 5.1 %, wakeups 43 to 16 a second.
  The frames are pixel for pixel those of 0.45.0 (1366x768, 1920x1200 and
  3840x2160, prompt states, AFK and clock changes, two themes).
- **`layout = "haxxrain-calm"`**: haxxrain without the bands of text
  gliding by. The rain, the chrome logo and the prompt with the tagline,
  clock and date under it, as in haxxrain; the other monitors show the
  clock under the logo. Silent, 15 frames a second, the theme's colours.
- The lock's security is unchanged: the same grabs, authentication and
  fail-closed handling; drawing errors never end a lock.

## 0.45.0 (2026-12-14)

haxxrain texts. Built on NIRUKIT 0.13.0.

- **The rain and the decoded band spell NIRUX, A MINIMAL X11 DESKTOP and
  the time away** ("AFK 17 MIN", from one hour "AFK 1 H 05 MIN"). The clock
  is no longer one of the texts, since the prompt shows it.
- **The host name is gone from haxxrain**, from the bits and the bands.
  `show_hostname` is still accepted (other layouts use it) and ignored by
  `haxxrain`.
- **The time away counts from the last real input before the lock**:
  `NIRU_LAST_INPUT` (Unix seconds) from NIRUIDLE for the idle lock, else the
  X server's idle time when the lock started (a manual lock: the lock key).
  The wall clock counts, so a laptop's sleep is time away too.

## 0.44.0 (2026-12-13)

NIRUX haxxrain, a new lock look. Built on NIRUKIT 0.12.0.

- **`layout = "haxxrain"`.** Binary rain behind the chrome NIRUX logo: the
  bits are the real ASCII of NIRUX, A MINIMAL X11 DESKTOP, the time and the
  host name, in the suite's monospace, coloured with the theme's accent
  (head nearly white, tail fading to a dark ground). Columns vary in speed,
  length and brightness. Now and then a band resolves into one of the texts
  in the NIRUX retro font, glides slowly sideways and dissolves back. The
  chrome logo (NIRUKIT's copy of NIRULOGIN's) forms out of the rain and
  glints every twenty seconds; the tagline, clock, date, password field and
  status lines stand under it in the retro font, the rain dimmed behind
  them. The scene is NIRUKIT's `retro::haxxrain`, shared with
  NIRUSCREENSAVER 0.27.0.
- **Silent.** No pause music, no typing click, no lock, unlock or failure
  sound with this layout.
- **Light.** 15 frames a second, only the changed cells; nothing with the
  display off; still with reduced motion or the battery saver. The host name
  shows in plain letters only with `show_hostname = true`.
- `tests/resource-check.sh` checks its CPU budget, that it plays nothing and
  that it keeps still with reduced motion.

## 0.43.0 (2026-12-12)

Nirufont is the lock screen's font, with the old fonts as fallback. Built on
NIRUKIT 0.11.0.

- **Nirufont.** The clock, prompt and labels use Nirufont Mono when it is
  installed (NIRUKIT 0.11.0 puts it first in the suite's monospace pattern),
  else JetBrains Mono or DejaVu Sans Mono as before. The `cava` layout's
  quotes use Nirufont Sans. A `font_path` you set still wins, for the quotes
  too.
- **Icons.** With Nirufont the lock state reads with the `lock` icon, a
  wrong password or PAM's message with the solid `auth-fail` icon, Caps
  Lock with the solid `caps-lock` icon, and the pause music's note is the
  `music-note` icon. Each is checked against the font in use; without
  Nirufont the lines are the plain words as before.
- **Hávamál in runes.** The `runic` layout carves a Hávamál stanza in
  Nirufont Elderfuthark Carved, each line over the Latin line it spells and
  the source below, a new stanza every five minutes (only stanzas that fit
  the screen). The stanzas are the `havamal-*` collections and your own
  `~/.config/niru/quotes.txt`. The clock and prompt move down to make room.
  Without Nirufont Elderfuthark the stanza is plain Latin text and the old
  rune row ornament stays when another runic font is installed. New key
  `quote_runes` (default true); false keeps the old runic layout. The
  ornament row now prefers Nirufont Elderfuthark Carved over Noto Sans
  Runic.
- The transliteration (`src/runes.rs`, shared verbatim with NIRUSCREENSAVER,
  `tests/twin-drift.sh` compares the two) is a documented modern spelling in
  the 24 Elder Futhark runes: Swedish and Old Norse letters included (å as
  ᚨ, ä and æ as ᛖ, ö and ø as ᛟ, þ and ð as ᚦ), th, ng, ei and ck as one
  rune, a doubled letter carved once, words separated by ᛫, everything else
  left out.
- The rune font is looked up only for the `runic` layout, Nirufont Sans only
  for the layouts that use it.

## 0.42.2 (2026-12-11)

- **The ascii banner no longer drifts right after a repaint during the
  typing.** In the `ascii` and `ascii-cava` layouts, music starting (or a
  key) while the banner was being typed repainted it whole, and the rows
  typed after that sat up to a character right of the rows above them until
  the next repaint (Escape). A character typed alone was placed at its
  column times the width of one `#` rounded up, while a row drawn whole
  moves by the exact advances. Every cell (the typed `#`, its glow and
  scanlines, the cursor, the line under the banner and the area copied to
  the screen) now uses NIRUKIT 0.10.1's pen positions, the same pixels a
  whole row is drawn at, and each typing step draws the changed rows
  whole, as a repaint does, so a glyph whose ink reaches into the next
  cell (DejaVu Sans Mono) also looks the same either way. The banner is
  also centred on its exact width.
- `tests/ascii-repaint.sh` (CI): in a private Xvfb, at 1920x1080 with font
  size 22 and at 1366x768 with font size 13.7, with the default font and
  with DejaVu Sans Mono, the screen after the typing
  (with a repaint in the middle of it) must be pixel-identical to the
  screen after a full repaint. It fails on 0.42.1.
- NIRUKIT 0.10.1.

## 0.42.1 (2026-12-10)

- **Bad values in lock.toml are named, and only they fall back.** One bad
  value made the lock use the defaults for every key, and
  `nirulock --config` still exited 0 with a vague "using defaults". Now
  each key is checked on its own: a bad value (an unknown layout name, a
  wrong type, a number out of range, an unknown key in `[board]`, a colour
  that is not hex) keeps that key's default while the others apply, and the
  message names the key, the value and what is allowed, for example
  `layout = "amiga": must be ascii-cava, ascii, ...`. `--config` exits 1
  when there is such a value (also for an unreadable file or broken TOML)
  and lists unknown top-level and `[palette]` keys as ignored. A lock never
  fails open: it locks with the defaults for the bad keys and says so on
  stderr. Switches with a value that is not true or false are now reported
  instead of silently ignored; `font_size = 30` (no decimal point) is a
  number.
- Dead keys and Compose: the compose test also types the backtick
  (dead_grave twice) and a Compose (Multi_key) sequence for `ø`, with
  Compose on the Menu key of the Swedish layout; the CI test account's
  password is `Aé´^~¨`ø12`.
- Tests: `tests/config-check.sh` (CI): `--config` exit status and messages,
  unknown keys, broken TOML, and a lock with bad values in its own Xvfb
  that locks and stays locked. Config unit tests for every kind of bad
  value.

## 0.42.0 (2026-12-10)

- **Three new layouts.**
  - `hifi`: a 1970s hi-fi rack. Two VU needles follow the left and right
    channel from NIRUAUVI with real meter ballistics (about 300 ms, a slight
    overshoot, an even 60 fps clock on the audio's own time line), PEAK
    lamps light on loud peaks, and the cassette's reels turn while music
    plays. Still and free in silence; without NIRUAUVI the needles rest.
  - `board`: a split-flap departure board with the date and clock, AWAY
    SINCE, NOW PLAYING, NEXT (the next meeting from NIRUBAR's calendars) and
    a quote; changed rows fall letter by letter in a short cascade. English
    or Swedish labels from the locale.
  - `noir`: a 1940s film noir room in black and white: rain on the window,
    the blinds' stripes, a passing car's lights, a quote typed out on the
    wall, film grain and a vignette.
- New `[board]` table: `show_details = false` (the default) shows only
  times and generic words ("MEETING 14:00", "MUSIC PLAYING"); `true` shows
  meeting titles and track names. `flap_sound = false`; `true` lets the
  flaps rattle quietly.
- New `[noir]` table: `rain_sound = false`; `true` plays a quiet rain loop
  while locked, under the pause music's rules, never SID.
- The battery saver keeps these three layouts (still) instead of switching
  to `minimal`.
- The same three are NIRUSCREENSAVER scenes (0.25.0); the drawing lives in
  NIRUKIT 0.10.0.

## 0.41.0 (2026-12-10)

- **The NIRUAUVI spectrum is as smooth as CAVA's was, with less delay.**
  It is painted on an even 60 fps clock while music plays and moves through
  NIRUKIT's new glide (blur, adaptive settle, fast attack, gravity), placed
  on the audio's own time line. Frame to frame it moves less than CAVA did
  and a beat shows after about 40 ms (CAVA about 90 ms). New key
  `spectrum_smoothing`: `calm` (the default), `balanced` (more detail) or
  `direct` (least delay, about 27 ms). CAVA keeps its own smoothing.
- The bar colours blend between their tiers, so a bar at a tier's edge no
  longer flickers between two colours.
- The main loop waits with a timeout to the microsecond (`ppoll`), so the
  spectrum clock keeps its pace to a tenth of a millisecond.
- `tests/resource-check.sh` pins the fixture CAVA (an installed NIRUAUVI
  was preferred by `spectrum_source = "auto"` and failed the check).
- NIRUKIT 0.9.0.

## 0.40.0 (2026-12-10)

- **The spectrum can come from NIRUAUVI.** New `spectrum_source` key:
  `auto` (the default) uses NIRUAUVI's shared service when `niruauvi` is
  installed and CAVA otherwise; `niruauvi` and `cava` pin one. NIRUAUVI
  shares one capture with every other visualiser, levels the bands itself
  and sends nothing in silence. CAVA stays the fallback.
- NIRUKIT 0.8.0.

## 0.39.2 (2026-12-09)

- **A busy desktop no longer stops the lock.** An application holding the
  pointer or keyboard grab (an open Thunderbird, Firefox or GTK menu, a
  drag) made the lock fail at once with "cannot grab pointer:
  ALREADY_GRABBED", and the desktop stayed open. NIRULOCK now keeps trying
  for 5 seconds with a growing pause and asks the holder to let go in
  rising order of force: it releases mouse buttons that are down and then
  presses Escape (both through XTest), and then unmaps open popups
  (override-redirect menus, dropdowns, tooltips, drag icons and input-only
  grab windows; never docks, the bar or notifications). X ends a grab
  whose window is no longer viewable. No program is killed. When the grab
  still cannot be taken the lock fails as before, says which grab and why,
  and gives the window manager its keyboard back. Found on a detached
  NIRUREMOTE own desktop.
- **`nirulock --check-password`** reads one line from standard input and
  checks it with PAM (the nirulock service) for the account of the
  process: exit 0 accepted, 1 refused, 2 error. Nothing is shown or
  locked. NIRUREMOTE 0.3.2 uses it before it shows an own desktop whose
  lock could not be confirmed.
- Tests: an open popup menu holding both grabs is broken and the lock gets
  ready; a root grab that ignores Escape makes the lock fail after its
  patience without readiness; CI checks `--check-password` against PAM.

## 0.39.1 (2026-12-08)

- **The full look on battery too** (owner decision 2026-12-08). Until now
  frugal mode (`_NIRUX_FRUGAL` = "1" on the root, set by NIRUWM on battery)
  always made the lock screen a still scene. That is now opt-in:
  `battery_saver = true` in lock.toml (or NIRUSETTINGS > Lock screen)
  brings the still scene on battery back. The default is `false`: the
  chosen layout, spectrum and motion run as on the charger. `--config`
  lists the key. Without frugal mode nothing changes.
  `tests/resource-check.sh` checks both cases with the demo layout, and its
  Xvfb display can be chosen with `XVFB_DISPLAY`.

- Tests: every test that starts helpers (Xvfb, dbus-daemon, dbus-monitor,
  fixtures) runs in a process group of its own (`tests/pgroup.sh`, with
  setsid). When the test ends, fails or is interrupted, whatever is still
  in that group is ended, so a run leaves no orphans behind. Only that
  group is signalled.

## 0.39.0 (2026-12-07)

Needs NIRUKIT 0.6.0.

### Changed

- **HiDPI.** The text of the lock screen grows with the suite's scale
  (`nirukit::look`): `NIRU_UI_SCALE` (0.75 to 2.5, `1` turns it off), else
  `ui_scale` at the top of `~/.config/niruwm/appearance.toml`, else
  `Xft.dpi` / 96. At scale 1 nothing changes.
- The font is found with the suite's one monospace pattern
  (`nirukit::look::MONO_PATTERN`).
- The suite's in-app key standard (`?`/`F1` help, `Ctrl+Q` quit, `/` find)
  deliberately does not apply here: every typed character belongs to the
  password, and the lock cannot be quit. `Esc` keeps clearing the password
  and `MappingNotify` (a layout change) was already followed.

## 0.38.0 (2026-12-07)

Needs nirux-ipc 0.2.0.

### Changed

- **Lock readiness and lock messages come from the NIRUX registry
  (`nirux-ipc`).** `_NIRU_LOCK_READY`, `_NIRUWM_LOCK` and the launcher's
  names are interned once at start instead of on every use. The names and
  formats are unchanged, so this release works with older and newer
  NIRUWM, niructl, NIRUIDLE and NIRUNOTIFY.
- Before locking, the launcher is found under its corrected selection name
  `_NIRULAUNCHER_SELECTION` (NIRULAUNCHER 0.25) and, failing that, under the
  old `_NIRULANCHER_SELECTION`, and is sent the close request that matches.
  Older launchers keep closing before the lock as before.
- **Frugal mode.** When NIRUWM 0.40 (and later) sets the root property
  `_NIRUX_FRUGAL` to "1" (on battery, `[battery] frugal`), the lock screen
  shows a still scene: an animated layout (the demos, the radio, the board,
  the banners, the spectrum) becomes `minimal`, there is no spectrum or quote
  panel, and motion is reduced. The clock layouts stay as chosen. Without the
  property (an older NIRUWM, or on AC) nothing changes.

## 0.37.0 (2026-12-07)

### Changed

- **Built on NIRUKIT's `retro` feature.** The CAVA spectrum, the quote
  panel and collections, the audio detector, the pause-music player (SID
  headers, song lengths, lock reasons), the palette, the text renderer and
  the 8x8 pixel font (about 7 900 lines, which NIRUSCREENSAVER carried as
  verbatim copies) now come from NIRUKIT, shared with NIRUSCREENSAVER; the
  built-in quote collections moved with them. Nothing changes on screen or
  in behaviour: 30 golden images (the minimal, terminal, corner, cava with
  quotes and with a spectrum, ascii, satie, jussi and bbs layouts and a
  typed password, in three palettes) match the 0.36.0 build, 28 pixel for
  pixel and the two spectrum shots within the jitter two 0.36.0 runs also
  show (at most 0.006 % of the pixels). First frame 35.1 -> 34.4 ms (median
  of 35 starts each, under load from other builds), CAVA frame pacing the
  same (mean interval 34.1 to 36.4 ms either way, standard deviation 0.6 to
  1.6 ms before and 0.1 to 1.6 ms after), binary 2 034 000 -> 2 098 624
  bytes (+3.2 %: the moved code is the same size, the rest is inlining
  across the crate boundary).
- The PAM conversation, input grab, keyboard and unlock paths are
  untouched; their X11 regression tests, the pause-music, typing-sound and
  resource checks all pass.
- Building from source needs Rust 1.85 (NIRUKIT's minimum; Debian 13 ships
  it), up from 1.75. Two lints for newer syntax are allowed so the reviewed
  code stays as it was.

## 0.36.0 (2026-12-06)

### Added

- **A crashed lock locks again.** `nirulock` now runs the lock in a child
  process and watches it. If the lock panics, aborts or is killed by a fatal
  signal (SIGKILL from the OOM killer, SIGSEGV, SIGBUS, ...), a new lock is up
  within about 0.1 s instead of the desktop staying open; right after a crash
  it waits for the X server to release the old grabs. A normal unlock, a lock
  that cannot start (another lock, no display, no account) and SIGTERM,
  SIGINT or SIGHUP end it as before, and killing `nirulock` still ends the
  lock. The second lock is quiet (no pause music). After five crashes within
  a minute it gives up rather than flash in a loop.

## 0.35.0 (2026-12-05)

### Added

- **`layout = "jussi"`, a 1950s radio broadcast**, a tribute to Jussi
  Björling (1911-1960) made for the NIRUX Jussi theme. A valve radio stands
  under an oval portrait like those of the concert posters and radio
  magazines of the time. The radio warms up: the dial glass lights, the
  green magic eye (an EM34-style tuning tube) begins to glow, and the
  needle sweeps over the long and medium wave stations (Luxembourg,
  Motala, Oslo, Hilversum, Köpenhamn, Stockholm, Göteborg, Hörby), the
  eye's shadow narrowing at each one, until it settles on Stockholm.
  Meanwhile the portrait comes in line by line as a halftone print in six
  tones of the active theme, and rests. The text strip under the radio
  reads RADIOTJÄNST, the station while tuning, then the tune that plays (or
  the away time), and the clock; JUSSI BJÖRLING 1911-1960 is the caption.
  It tunes in again every five minutes. While music plays the eye closes a
  little and glows on the beat; a failed attempt makes it flicker open in
  the warning colour and the dial flicker. Every monitor shows the radio;
  the clock, prompt, away time, keyboard layout, Caps Lock and failure
  messages sit below it in the theme font on the prompt monitor.
  `[motion] reduced` shows the tuned radio and the portrait at once.
- The portrait is the owner's own artwork (the NIRUX Jussi theme's
  wallpaper, by Nicklas Rudolfsson, used with permission for NIRUX; see
  `docs/CREDITS.md`), converted offline by the new `tools/jussi-picture.py`
  to a 240x176 brightness map (42 KB in the binary). RADIOTJÄNST is period
  flavour only: no logo is drawn and nothing claims to be official.
- With `layout = "jussi"`, NIRUX's O helga natt (Adolphe Adam's Cantique de
  Noël, `nirux-13-ohelganatt.ogg` in the NIRUX music folder, NIRUDEMO 0.3.0)
  is the pause music, played on its own again and again, when it is
  installed; otherwise the usual pause music plays. The `[pause_music]`
  rules are unchanged, and the tune shows as "Adolphe Adam - O helga natt"
  from its tags.
- Drawn at the screen's own resolution with antialiased shapes; the still
  parts once per layout, then only what changes (the needle's band, the
  eye, the new rows of the portrait, the strip) with PutImage, from a kept
  frame, so a key press only puts the picture again. In Xvfb at 1920x1080
  the lock used about 2 to 4 % of one core while the radio tunes in (the
  first 18 seconds), 0.05 to 0.2 % at rest, and about 17 MB of memory;
  nothing is drawn with the display off. `tests/pause-music-reason.sh`
  covers the tune.
- `niru-jussi-salvia-nocturne` is among the built-in theme colours.

## 0.34.0 (2026-11-27)

- The bbs and hacker screens show Å, Ä, Ö, É and Ü (Swedish quotes kept
  their letters only as A and O before; in a wrapped quote they were dropped).

### Added

- **`layout = "hacker"`, the NIRUX intrusion console: a hacker's terminal
  of the 1980s and 90s films and cyberpunk fiction, left running.** A
  100x31 text screen. On lock it boots fast: the banner, `[ OK ]` lines for
  the ICE breaker, the keyring and the cloak, a handshake with BIFROST/7, a
  deep trace, a burst of hex dump and the `DECRYPTING` and `UPLINK`
  progress bars, then `PASSPHRASE REQUIRED.` Its panes open one by one and
  it settles into a calm, animated console: MEMORY (a scrolling hex dump
  with a scan cursor), TRACE (a slowly turning wire-frame globe with a mesh
  of the nine realms and a trace that runs hop by hop, with its hop table),
  PACKET SNIFFER (made-up traffic between the realms), CLOCK (dot-matrix
  digits, the date and the time sealed), INTERCEPT (a quote from the
  `quotes` collections as the message of the day), SIGNAL (a carrier wave,
  or an analyser that follows the pause music and brightens on the beat,
  with `NOW PLAYING  ARTIST - TITLE`) and AUTHENTICATION
  (`ENTER PASSPHRASE:`). A title bar and a status bar (ICE ACTIVE, the
  keyboard layout, Caps Lock, the link, the time sealed, TX and RX lights)
  frame it.
- The password entry honours `prompt_echo` with a blinking block cursor; a
  failed attempt flashes `ACCESS DENIED` in big letters in the warning
  colour with a short glitch (slipping rows, noise blocks, an inverted
  flash), and `ACCESS DENIED: INVALID PASSPHRASE`, PAM's messages,
  `CAPS LOCK IS ON` and the failed attempts show under the prompt. Grabs,
  PAM, multi-monitor (every monitor shows the console), display off and
  DPMS work as in every layout. Nothing private is shown: only Norse node
  names, no addresses, places, user or host names. Typing skips the boot.
- Theme colours throughout, mapped like `bbs`: the console is drawn in the
  accent, so a green theme gives green phosphor, niru-satie sepia,
  niru-nord ice and niru-noir grey. At twice the size and more every second
  screen line is darker, like a CRT's scanlines. `[motion] reduced` shows
  the console at once and keeps it still (no boot, glitch or scanlines;
  only the clock changes). No sound of its own: the pause music plays under
  its usual rules.
- Frugal: only changed cells, changed pixel panes and the changed parts of
  the screen are drawn and sent, four times a second at rest. In Xvfb at
  1920x1080 the lock used about 1 % of one core while booting, about 0.3 %
  at rest, 0 % with reduced motion, and about 10 MB of memory.
  `tests/resource-check.sh` and `tests/pause-music-reason.sh` cover it.

### Changed

- `bbs` shares its text screen with the new layout: grids of any size,
  messages of the day for any box, and a faster path for plain ASCII text.

## 0.33.0 (2026-11-26)

### Added

- **`layout = "bbs"`, NIRUX BBS: a dial-up bulletin board of the modem
  era.** The lock screen is a terminal on an 80x30 text screen. The modem
  is reset (`ATZ`, `OK`), dials (`ATDT 555-64789`, `RINGING`), gets its
  carrier (`CARRIER 14400`, `PROTOCOL: LAP-M`, `COMPRESSION: V.42BIS`,
  `CONNECT 14400/ARQ/V42BIS`), and the board's ANSI screen arrives cell by
  cell at the speed of the line: an ANSI picture of Yggdrasil under the
  moon in a double frame, a NIRUX logo in half blocks with a shine and a
  drop shadow, a system box (node, connection, date, time, time online and
  status), the message of the day (a quote from the `quotes` collections,
  its source on the box's bottom line), `NOW PLAYING  ARTIST - TITLE` while
  pause music plays, and the `LOGIN: SYSOP` and `PASSWORD:` prompt. A
  terminal status bar shows NIRUTERM, the keyboard layout, the line, the
  time online, Caps Lock and the modem's lights (HS AA CD OH RD SD TR MR):
  SD lights when a key is typed, RD flickers on the beat. Every five
  minutes the line drops (`NO CARRIER`) and the board is called again,
  unless someone typed in the last minute or a login failed. Typing skips
  the call and shows the board at once.
- The password entry honours `prompt_echo` (stars or the pulse) with a
  blinking cursor; a failed attempt says `ACCESS DENIED: INVALID PASSWORD`
  in the warning colour, the status reads ACCESS DENIED, and then
  `1 FAILED LOGIN ATTEMPT`, PAM's own message and `CAPS LOCK IS ON` stay
  under the prompt. Grabs, PAM, multi-monitor (every monitor shows the
  board), display off and DPMS work as in every layout. No user or host
  name is shown: the login is always SYSOP.
- The static board is a real ANSI file, `assets/nirux-bbs.ans` (CP437,
  ANSI colours, iCE colours, a SAUCE record), drawn reproducibly by the
  new `tools/bbs-art.py`, which paints the tree from shapes and fits it
  cell by cell to the block and shade characters. Block, shade and box
  characters are drawn as exact pixel patterns, so they need no font and
  always join; text is NIRUSID's 8x8 font at double height, as on a CGA
  screen. The 16 ANSI colours are roles on the active NIRUX theme (the
  accent and its cool and warm neighbours in three shades, the warning
  colour and greys), so niru-satie gives a sepia board and a brown tree.
- **A modem handshake in SID style.** With `layout = "bbs"` the pause
  music starts with about six seconds of dial tone, touch tones, a ring,
  the answer tone and the training hiss, synthesized by NIRULOCK itself
  from square, triangle and noise voices through a gentle low-pass (peak
  about -20 dBFS), written as a WAV file to the runtime directory (mode
  0600, removed afterwards) and played by the usual audio player; the
  dialing on screen follows it. It plays only when the pause music plays
  (by default for manual locks), and Esc stops it like the music.
- `[motion] reduced = true` in the appearance contract is now read: the
  bbs layout then shows its board at once, the cursor does not blink and
  the line never drops.
- Frugal: only the character cells that changed are drawn (PutImage of
  their rows). In Xvfb at 1920x1080 the lock used about 0.3 % of one core
  while calling and 0.1 to 0.2 % online (the cursor blinks), 0 % with
  reduced motion, and about 11 MB of memory; nothing is drawn with the
  display off. `tests/resource-check.sh` and `tests/pause-music-reason.sh`
  cover it.

## 0.32.0 (2026-11-26)

### Added

- The info line under the clock names a tagged tune by its own title and
  artist when the artist is not NIRUX: "♪ Gymnopedie No. 1 · Erik Satie"
  instead of "♪ Gymnopedie · NIRUX 12".

- **`layout = "satie"`, a C64 tape loading screen of Erik Satie.** PRESS
  PLAY ON TAPE, SEARCHING, FOUND ERIK SATIE, and the portrait loads
  character cell by cell, first in greys while coloured loader stripes
  flicker in the wide border, then in colour, until READY. and the border
  settles; it loads again every five minutes. A text strip in NIRUSID's 8x8
  font shows ERIK SATIE 1866-1925, GYMNOPEDIES, the clock and the tune as
  `ARTIST - TITLE`. The clock, prompt, away time, keyboard layout, Caps Lock
  and failure messages stay on black below; a failed attempt turns the
  border to the warning colour; the settled border brightens on the beat.
- The picture is Henri Manuel's public domain photograph of Satie (about
  1920, Wikimedia Commons, `docs/CREDITS.md`), converted offline by the new
  `tools/satie-picture.py` to a 160x200 multicolour bitmap with six
  brightness levels and ordered dithering (16 KB in the binary), coloured
  from the active theme at run time.
- With `layout = "satie"`, NIRUX's Gymnopedie No. 1
  (`nirux-12-gymnopedie.ogg` in the NIRUX music folder) is the pause music,
  played on its own again and again, when it is installed; otherwise the
  usual pause music plays. The `[pause_music]` rules are unchanged.
- Frugal: only changed rows are drawn (PutImage); about 1 % of one core
  while loading and 0.1 % at rest in Xvfb at 1920x1080, nothing with the
  display off. `tests/resource-check.sh` and `tests/pause-music-reason.sh`
  cover it.

## 0.31.0 (2026-11-26)

### Added

- **`layout = "attract"`, an arcade cabinet in attract mode.** NIRUX RAID,
  an original C64 style vertical scrolling shoot 'em up made for NIRULOCK,
  plays itself: a rune craft flown by a small AI that looks a few moments
  ahead (dodging bullets and wisps, lining up under targets, picking up
  power runes for a wider shot or a shield) flies up a river through a
  Norse forest with runestones and the roots of Yggdrasil, against
  will-o'-wisp formations, iron drones, rune towers and longships, with
  particle explosions, a score, three lives and a high score. Like a C64
  game left alone it cycles title screen (raster bars behind the logo),
  HALL OF HEROES high score table, a game until GAME OVER, and round again
  with a new seed; a game that makes the table is added to it for the rest
  of the lock.
- A 320x200 picture with 16 colours derived from the active theme (the
  accent, a neighbour of it on the colour wheel for the river and one for
  the forest, from the warning colour when the accent is grey, the warning
  colour, the text colour and greys), in NIRUSID's 8x8 font, scaled by a
  whole number with sharp pixels inside a frame. The clock, prompt, away
  time, keyboard layout, Caps Lock and failure messages stay on plain black
  below it; a failed attempt turns the frame to the warning colour. Typing
  never reaches the game. While pause music plays, the bottom strip shows
  `NOW PLAYING  ARTIST - TITLE` and explosions flash on the beat. Every
  monitor shows the same game.
- Frugal: only the rows of the picture that changed are drawn, as merged
  rectangles, at 25 frames a second (fewer on very large screens), and
  nothing with the display off. In Xvfb at 1920x1080 the lock used about
  1 % of one core and 10 MB of memory.
- `tests/resource-check.sh` checks the attract layout's frame rate and CPU.

## 0.30.1 (2026-11-26)

### Fixed

- **The demo scroller names the tune by artist and title only.** It showed
  the whole info line (`NOW PLAYING: GIMLE * NIRUX 11 * ESC STOPS THE
  MUSIC`), and the quote that came right after it, separated like every
  other segment, read as a description of the song. The tune is now its
  own segment, `NOW PLAYING  NIRUX - GIMLE`, placed after the quote and
  before the password hint, and the quote is in quotation marks with its
  source. An Ogg Vorbis, Opus or FLAC file shows its `ARTIST` and `TITLE`
  tags (read from the first 64 KiB; a `COMMENT` or `DESCRIPTION` tag never
  shows), otherwise its file name (`nirux-11-gimle.ogg` is `NIRUX -
  GIMLE`); a SID tune shows `AUTHOR - TITLE` from its header. The
  info line of the other layouts is unchanged.

## 0.30.0 (2026-11-26)

### Changed

- **Pause music is on by default, for manual locks only.**
  `[pause_music] enabled` now defaults to `true`, and `on` still defaults
  to `["manual"]`: locking by hand plays NIRUX's own music, while a lock by
  idle, suspend, the lid or a script stays silent (a laptop that locks
  itself during a meeting plays nothing). Add reasons with, for example,
  `on = ["manual", "idle"]`; `enabled = false` turns the music off.
- **The tunes play shuffled.** A random first tune, then every tune once in
  a random order per round, never the same tune twice in a row. The new
  `shuffle` key (default `true`) brings back the natural order with
  `shuffle = false`. A SID tune plays its default subtune.
- The folder scan reads directory entries only (no `stat` per file, no
  sorting when shuffling), stops after 1.5 seconds and plays what it found,
  and allows up to 150,000 tunes and eight levels: a whole HVSC
  (`folder = "~/Music/SID"`, about 60,000 tunes) is listed in about 50 ms on
  a warm cache, in the background, so it never delays the lock or makes the
  music miss its start.

### Added

- **`layout = "demo"`, a C64 demo lock screen.** A big chunky NIRUX logo
  built from NIRUSID's own 8x8 pixel font (not the Commodore character set)
  wobbles over four moving raster bars and a parallax starfield; a sine
  scroller along the bottom carries the date and time, the away time, the
  hostname (only with `show_hostname = true`), the tune and a quote, between
  copper lines. Colours come from the active NIRUX theme (accent, two
  neighbouring hues, warning and text colour) on black. While music plays
  the bars and the logo flash on the beat, from the CAVA spectrum. The
  clock, prompt, away time, keyboard layout, Caps Lock and failure messages
  stay in the theme font in a calm black middle; a failed attempt also turns
  the bars to the warning colour. Every monitor shows the logo and the
  scroller. 25 frames a second (down to 15 on very large screens), only the
  animated bands are drawn, and nothing at all with the display off.
  `ascii-cava` stays the default.
- `docs/screenshots/demo.png`, unit tests for the shuffle, the scan budget,
  the demo scene (inside its bands on every monitor geometry), its colours,
  beat flash and frame rate, the pixel font and `config.example.toml`.

### Fixed

- `config.example.toml` had a stray `layout = "cava".` line that made the
  file invalid TOML when copied as it was.
- `tests/resource-check.sh` runs with a private `HOME` and XDG tree and a
  free display, takes screenshots with ffmpeg when `xwd` is missing, and
  checks the demo layout's CPU use.

## 0.29.0 (2026-11-21)

### Changed

- **NIRUX's own music is the default pause music.** `[pause_music]` now
  plays from `~/.local/share/nirux/music`, where NIRUX installs eleven
  original SID-style chiptunes (`nirux-1-ginnungagap.ogg` ...), instead of
  `~/Music/SID`. Your own SID collection still plays with
  `folder = "~/Music/SID"`. `enabled` stays `false` by default.

### Added

- The folder may hold audio files (`.ogg`, `.oga`, `.opus`, `.flac`, `.wav`,
  any case) as well as `.sid` tunes, mixed, in natural order. Audio files
  play to their end (30 minutes at most) with the first of `pw-play`
  (PipeWire), `ffplay` and `mpv`; two quick failures in a row hand them to
  the next player. `track_seconds` and `Songlengths.md5` apply to SID tunes
  only. The player is isolated exactly like sidplayfp: its own session, no
  terminal or input, `PR_SET_PDEATHSIG`, TERM then KILL on Esc, unlock,
  suspend and display off.
- The lock's own audio file stream carries the player's pid, so it never
  counts as other audio: pw-play gets `application.process.id` as a stream
  property (it sends none by itself), and mpv prefers its PulseAudio output.
- The info line of an audio file: `♪ Ginnungagap  ·  NIRUX 1  ·  Esc stops
  the music` for NIRUX's music, otherwise the file name.
- Ready means at least one tune with its player: an `.ogg` folder needs no
  sidplayfp. Tunes without a player are skipped with one log line, and the
  messages name what is missing ("no tunes in FOLDER", "no player for 3
  .sid tunes (sidplayfp is not installed)").

## 0.28.0 (2026-11-19)

### Added

- **`ascii-cava`, the new default layout.** NIRUX ascii with the CAVA
  spectrum under it: the banner and "A MINIMAL X11 DESKTOP" on every
  monitor, and on the prompt monitor the spectrum, exactly as wide as the
  banner, while music plays, then the clock, the password prompt and the
  away time. With `visual = "auto"` (the default) the panel stays empty
  when nothing plays: no quote competes with the banner. `layout = "cava"`
  brings back the previous default.
- `visual = "music"`: the spectrum while music plays, otherwise nothing, in
  `cava` too.

### Changed

- **Both ascii layouts are typed slowly and look like an old terminal.**
  The banner is typed one `#` at a time at NIRUSCREENSAVER's pace (about
  seven seconds with the line), the character just typed glows white and
  settles into the accent colour, a large banner has a dark scanline
  through every third pixel row, and a block cursor blinks after "A MINIMAL
  X11 DESKTOP" once the text is done (it stops while the display is off).
  The prompt works from the first moment. Only what changes is drawn and
  copied: one character while typing, the cursor's cell when it blinks.

## 0.27.0 (2026-11-19)

### Added

- A new layout, `ascii` ("NIRUX ascii"), the lock screen's twin of
  NIRUSCREENSAVER's `ascii` scene. When the screen locks, the large NIRUX
  banner is typed out behind a block cursor on every monitor, centred and
  sized for each one, with "A MINIMAL X11 DESKTOP" under it. The prompt
  monitor has the clock, the password entry and the away time below. The
  typing takes about two seconds and never delays the prompt: you can type
  the password at once. Afterwards the screen is still and the loop wakes
  once a minute, as before. The banner takes the theme's accent colour when
  it reads well on the background (WCAG contrast 4.5), otherwise the text
  colour. Choose it with `layout = "ascii"` in `~/.config/niruui/lock.toml`;
  `layout = "cava"` (the default) goes back.

## 0.26.0 (2026-11-12)

### Added

- A typewriter click while you type the password: each key that changes the
  entry (a character or Backspace) asks NIRUNOTIFY 0.6.0 or later for the
  new NIRUX sound `lock-typing` (category `system`, on by default; off with
  `nirux sounds` or `lock-typing = false` under `[sounds.system]` in
  `~/.config/nirux/sounds.toml`). Enter, Esc, modifiers, arrows and
  Backspace on an empty entry stay silent. A held key's auto-repeat does not
  click again (the same key within 100 ms), and there is at most one click
  per 35 ms. The request goes to one sender thread through a small queue
  that drops a click rather than wait, so input and PAM are never delayed;
  without NIRUNOTIFY nothing happens. Nothing about the keys is logged.

### Tests

- `tests/typing-sound.sh` (in CI): in its own Xvfb with a fake NIRUNOTIFY
  socket, typed characters and Backspace click, Esc, Enter, modifiers and
  Backspace on an empty entry do not.

## 0.25.0 (2026-11-09)

There is no 0.24.0 release: its tag was pushed by mistake on the 0.23.1
commit and its release build was cancelled. 0.25.0 is the first release with
these changes.

### Changed

- The pause music plays only when you lock by hand. The lock now knows why
  it was started: `nirulock --reason manual|idle|suspend|script|session`, or
  the `NIRULOCK_REASON` environment variable for callers that must also work
  with older releases (the argument wins). `[pause_music]` starts only for
  the reasons in the new `on` setting, by default `["manual"]`. An idle lock,
  the lock before suspend, a script's or SSH lock (`niructl lock --silent`)
  and an older caller that gives no reason stay quiet; after a rollout locked
  five machines at once, all five had started playing. Existing configs work
  unchanged and get the new default. A missing or unknown reason never stops
  the lock from starting; it only means no music. Esc still stops the music
  and returns to the quote. Authentication, the grabs and PAM are unchanged.
- `nirulock --help` describes the options. `--config` names the reasons the
  music plays for.

### Tests

- `tests/pause-music-reason.sh` (in CI): in its own Xvfb with isolated XDG
  directories, no sound server and a fake `sidplayfp`, the music starts for
  `manual` (argument or environment) and the configured reasons only, never
  without a reason, and Esc still stops it.

## 0.23.1 (2026-11-08)

### Fixed

- Esc during the pause music now returns the panel to a quote promptly, as
  when no music plays. The audio detector still heard "playing" for its
  5 s silence window, so the spectrum lingered, flat, for about six seconds
  (measured on othala) before the quote faded in. With no other stream the
  quote now fades in at once. With other streams (an idle synthesizer, or
  real music) the detector is rearmed once the player's last sound has
  left, and the spectrum is held for under a second while it decides:
  music that really plays keeps the spectrum without a flicker, and anything
  else fades to the quote within about 1.3 s. A stopped player stays
  excluded from "other audio", so its lingering stream cannot flip the
  panel back. The info line already disappeared at once, and its row stays
  reserved, so nothing moves.

## 0.23.0 (2026-11-08)

### Changed

- The lock screen's layout is cleaner and properly centred. Same elements,
  same colours and fonts:
  - Every centred line is centred by its ink, measured from the glyphs. The
    pen now follows the font's exact advances (and kerning) instead of
    rounding each advance up, which pushed long lines right of their
    measured centre (the clock by 5–8 px, quote lines by up to 4 px), and a
    trailing space no longer pulls "password:" 3 px left.
  - The `cava` layout is one column with an even vertical rhythm: clock,
    hostname, panel, pause-music line, `locked`, entry, away time. The block
    sits at the optical centre of the prompt output (47 % of its height).
  - Rows that come and go are reserved: a failure or PAM message, the
    failed-attempt count, Caps Lock and the pause-music line never move the
    entry or anything above it. Typing never slides the entry either: the
    label stays put and the echo grows to the right (`count` shows at most
    32 stars).
  - Long PAM messages wrap to two balanced lines in the text column and are
    cut with an ellipsis after that; the music line and the hostname are
    cut to the panel's width. Quote lines wrap evenly (no lone last word).
  - The spectrum is centred on the text column and as wide as its bars, so
    its guides end where the outer bars do.
- The runic layout leaves its ornament out when no installed font has the
  runes, instead of drawing missing-glyph boxes.

CAVA pacing is unchanged (each frame painted as it arrives, `draw_cava_frame`
with `present_rect`); input, PAM, grabs, Esc and pause music are untouched.

## 0.22.2 (2026-11-08)

### Fixed

- Pause music was silent on sessions started from a text console (void's
  `startx` login) although the lock showed the tune. sidplayfp opens
  `/dev/tty` for its keyboard controls, and as a background process group on
  the session's controlling terminal it was stopped by SIGTTOU/SIGTTIN. The
  player now starts in its own session without a controlling terminal
  (`setsid`); its pid is still its process group, so stopping it is
  unchanged. A player that stays stopped for 2 s is ended and the music gives
  up for this lock instead of showing a tune that does not play.

## 0.22.1 (2026-11-08)

### Fixed

- The CAVA spectrum no longer stutters. It was repainted on a 30 fps timer of
  its own, which drifted against CAVA's clock (29.8 frames a second measured):
  every second or so a frame was shown twice and another skipped, and each
  frame was shown up to 34 ms late. Each CAVA frame is now painted as it
  arrives, like NIRUAMP: no repeated or skipped frames, 0.1 ms from arrival
  to paint. A 100 ms fallback keeps the silence pause and a dead child
  noticed; silence, display-off and pause-music behaviour are unchanged.
- `NIRU_CAVA_TRACE` lines carry the CAVA frame's sequence number and age.

## 0.22.0 (2026-11-08)

### Added

- `[pause_music]`, off by default: Commodore 64 SID tunes from `~/Music/SID`
  (setting `folder`) through `sidplayfp` while the screen is locked.
  - Starts only when no other audio plays in the first 2 s after locking (5 s
    with a quiet stream present). The lock's own player stream never counts as
    other audio, but CAVA visualises it.
  - Natural order (`1-`, `2-`, `10-`), looping. Each tune plays for its length
    from the HVSC `Songlengths.md5` in the folder, otherwise for
    `track_seconds` (default 180).
  - A subtle info line from the PSID/RSID header: `♪ Title — Author · Year  ·
    Esc stops the music`.
  - Stops on unlock, on Esc, before suspend (logind/elogind
    `PrepareForSleep`) and, with `stop_on_display_off = true` (the default),
    when the display goes off. Once stopped it stays stopped for that lock.
  - The player is an unprivileged child in its own process group with no
    input, killed with TERM and then KILL, and it dies with the lock. The lock
    never waits for it, and a crashing player does not affect it.
  - Without `sidplayfp`, one line is logged and the lock stays silent.
- `tests/fixtures/make-test-sid.py` writes a small original test tune.

### Changed

- Escape still clears the password entry and now also stops the pause music.
  It never dismisses the lock.

Authentication, PAM and the grabs are unchanged.
