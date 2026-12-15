# How NIRULOCK behaves

Technical details behind the [README](../README.md): authentication, input,
the CAVA spectrum and the music/quote switch.

## Authentication

Only successful PAM authentication unlocks. The account is the owner of the
process, from the password database; if it cannot be found the lock refuses to
start rather than fall back to `$USER` or `root`. Messages from PAM modules are
shown under the prompt after a failed attempt, for example `pam_faillock`'s
"The account is locked due to 3 failed logins", so a lockout no longer looks
like a wrong password. A failure is shown for two seconds in the theme's
warning colour together with the number of failed attempts since locking; the
entry stays usable the whole time. With NIRUNOTIFY running, a rejected password
also plays the soft NIRUX `auth-fail` sound, and locking and unlocking can play
a near-silent chime (`lock`/`unlock`, off by default in
`~/.config/nirux/sounds.toml`). The request is one line on NIRUNOTIFY's socket,
sent after PAM has answered; it never affects authentication. Each key that
changes the password entry (a character or Backspace, not Enter, Esc,
modifiers or arrows) asks for a quiet typewriter click, `lock-typing` (category
`system`, on by default; turn it off with `nirux sounds` or
`lock-typing = false` under `[sounds.system]`). The request goes to one sender
thread through a small queue that drops rather than waits, so typing and PAM
never wait for it. A held key's auto-repeat stays silent (the same key again
within 100 ms) and clicks are at most one per 35 ms. Every copy of the password (the entry, the
authentication worker and the PAM response) is wiped after use. NIRULOCK publishes
`_NIRU_LOCK_READY` after verified keyboard/pointer grabs and mapping, and clears
it on unlock; `niructl suspend` requires that readiness. Content follows the
selected suite theme on an opaque black background. The prompt stays on its
selected output and falls back if that output disappears. Authentication runs on
one worker while X11 remains responsive.

## Input

Keys are translated like in a normal X session: through libxkbcommon's XKB
state (Shift, AltGr/Level3, Level5, NumLock and layout groups) and the locale's
compose table, so dead keys (`´ ` ^ ~ ¨` on the Swedish layout), composed
letters such as `é`, Compose (Multi_key) sequences such as `ø` and keypad digits all reach PAM as the same characters a
terminal produces. libxkbcommon, libxkbcommon-x11 and libxcb are loaded at
runtime; without them the lock still starts and uses the core keymap with a
built-in compose table that matches libX11 for the Latin-1 dead keys. Escape
clears the entry, Backspace first cancels a pending dead key. Input methods
(IBus, Fcitx) are not used: the lock holds the keyboard grab itself. X11
cannot isolate the lock from hostile clients on the same display server.


## The CAVA spectrum

The `cava` layout samples system audio through [CAVA](https://github.com/karlstav/cava)
at 30 frames per second with the same smoothing as NIRUAMP. Like NIRUAMP it
paints each CAVA frame the moment it arrives, so every frame is shown exactly
once and without delay (a separate 30 fps timer drifted against CAVA's clock
and repeated or skipped a frame every second or so). Between full lock
frames only the spectrum rectangle is repainted, and CopyArea exposures are
disabled. The spectrum pauses whenever it cannot be seen or has nothing to
show: with the display off (DPMS standby, suspend or off) CAVA is stopped and
restarted as soon as the display is on, and after two seconds of silence the
repaint stops on a flat frame until the first sound. A locked machine with no
audio then only wakes for the minute clock. When sound returns, the bars rise
from the flat frame with the normal attack instead of jumping to the first
sample, and quiet sounds just above the noise floor grow from zero. (With the
default `visual = "auto"`, CAVA only runs while music plays.) Bars follow the active
NIRUX theme's focus colour and lighter peak. Set `visualizer = false` to
keep the cava composition without the spectrum. If CAVA is not installed, the
lock still works and simply omits the bars; the password prompt never moves
behind or captures the visualizer.

With NIRUAUVI (`spectrum_source = "auto"` and `niruauvi` installed, or
`"niruauvi"`) the spectrum is painted on an even 60 fps clock of its own
while music plays, not when a frame arrives. NIRUAUVI's frames carry the
capture time of their newest sample, and the bars are placed on that audio
time line: the sound server hands over audio in blocks that do not match
the frame rate (with a 512-sample quantum every fourth frame has no new
audio and the next one twice as much), so a picture per arrival moved
unevenly. The heights are interpolated between the frames around the shown
moment, a few milliseconds behind the newest sound, then smoothed by
`spectrum_smoothing`: a light blur with the neighbouring bars, an adaptive
settle that passes a beat at once but lets the small flicker of the
analysis drift over a few hundred milliseconds, a 12 ms attack and a
gravity fall that speeds up the longer a bar falls. `calm` (the default)
moves less than CAVA did frame to frame and shows a beat about 40 ms after
it sounds (CAVA about 90 ms); `balanced` keeps more of the music's detail
and `direct` shows the analysis almost as it is (about 27 ms). The colour
tiers blend into each other, so a bar at a tier's edge no longer flickers
between two colours. When nothing moves and no new frame has come, the clock
stops and only new sound wakes the lock, so silence still costs no
repaints.

## Music detection (`visual = "auto"`)

With `auto`, a small PulseAudio client (PipeWire serves the same API through
`pipewire-pulse`; libpulse is loaded at run time, so it is not a build or run
dependency) watches the playback streams through subscription events. Only
while a stream is playing (not corked) does it open a peak monitor on the
default sink's monitor, at ten peaks a second delivered five times a second;
with no stream nothing is polled at all. CAVA is started when the peak has
stayed above about -54 dBFS for 300 ms, so an always-present but silent stream
(an idle MIDI synthesizer) never starts it, and it is stopped and reaped, not
just paused, after 5 s of silence. The change fades the quote out and the
spectrum in; the bars still rise from flat with the usual attack. Without a
sound server the panel shows quotes and the client retries in the background
(every 2 s, backing off to once a minute). With the display off nothing runs:
no CAVA, no peak monitor, no quote changes.

A quote changes to another, chosen at random, every minute with a soft fade;
between changes nothing is redrawn. It is drawn in the NIRUX theme font and
colours, centred where the spectrum would be, wrapped to about 64 characters,
with a smaller size (down to half, at least 11 px) when it is long and an
ellipsis when it still does not fit. Attributions are muted.

The quote collections themselves are described in [QUOTES.md](QUOTES.md).

## Pause music (`[pause_music]`)

On by default since 0.30.0 (`enabled = true`), for manual locks only. When
it is enabled and the lock's reason (`--reason` or `NIRULOCK_REASON`; see
the README's Usage) is in `on` (default `["manual"]`), a `nirulock-music`
thread scans
`folder` (default `~/.local/share/nirux/music`, where NIRUX installs its own
music; recursively, at most eight levels and 150,000 tunes, hidden entries
and symlinked directories skipped; directory entries only, the file type
comes with the entry and only a symbolic link costs a `stat`; the scan stops
after 1.5 s and plays what it found, which a 60,000-tune HVSC tree on a warm
cache needs about 50 ms for) for `.sid` tunes and audio files (`.ogg`,
`.oga`, `.opus`, `.flac`, `.wav`, any case) and looks for their players on
`PATH` (`sidplayfp`; the first of `pw-play`, `ffplay` and `mpv`), while the
lock is already shown. The lock itself only
reads atomics and a mutex-guarded info line; it never waits for the thread or
the player.

**Why the lock was started.** For any other reason (idle, suspend, script,
session, or a caller that gave none) the music thread is not started at all:
no folder scan, no player, no audio detector for the gate. The trace log
says `pause music not started: lock reason idle`. The reason is read once at
start, the variable is removed from the lock's environment so CAVA and the
player do not inherit it, and an unknown or missing value is
`unspecified`: the lock starts exactly as before, only without music. The
reason never changes authentication, the grabs or how the lock is dismissed.

**Starting.** The start gate looks at what the audio detector hears from
streams *other than the lock's own player*: sink inputs are matched to the
player by `application.process.id`, so CAVA may visualise the tune while it
never counts as other audio. Because the detector measures peaks on the sink's
mix, other audio means "another stream is playing and the mix is loud"; with
no other stream there is certainly none. The music starts when nothing else
played during the first 2 s after locking, or after 5 s when a quiet stream
(an idle synthesizer) is present but never loud. Any other music in that
window means no pause music for this lock. A display that is off only holds
the decision; if it stays off for 5 s, there is no music. The music is ready
when at least one tune has its player: a folder of audio files needs no
sidplayfp, a folder of SID tunes no audio player. Tunes without a player are
skipped with one log line (`no player for 3 .sid tunes (sidplayfp is not
installed); they are skipped`). Without any tune it can play (`no tunes in
FOLDER`, `...; no music`) the lock stays silent.
When `visual` is not `auto`, the music runs its own detector for the gate
and drops it once the decision is made.

**Playing.** With `shuffle = true` (the default) the tunes play from a
shuffled deck: a Fisher-Yates permutation of their indices (four bytes a
tune, made when the first tune plays) from an xorshift generator seeded with
the time and the process id, so the first tune is random; every tune plays
once per round, and a new round never starts with the tune that ended the
last one. With `shuffle = false` they play in natural order of their path
(digit runs compare as numbers, letters without case). Either way SID tunes
and audio files are mixed, looping.
A SID tune runs as `sidplayfp -q -os -o<start song> -t<seconds> FILE`, where
the length comes from the HVSC `Songlengths.md5` (by the MD5 of the whole
file, or by an unambiguous file name) for the header's start song, otherwise
`track_seconds`. An audio file plays to its natural end, 30 minutes at most,
with the first player found:

- `pw-play FILE` (PipeWire), started as `sh -c 'exec "$0" -P "{
  application.process.id = $$ }" "$1"' pw-play FILE`: a pw-play stream
  carries no process id of its own in the PulseAudio view, so it is given
  the player's pid, which the shell keeps through `exec`;
- `ffplay -nodisp -autoexit -loglevel quiet FILE` (a PulseAudio client, which
  sends its pid);
- `mpv --no-video --really-quiet --no-terminal --ao=pulse, FILE` (PulseAudio
  first, for the pid, then mpv's own choice).

A player that does not end on its own is stopped 3 s after its time. A player
that crashes just moves on to the next tune; five tunes in a row that end
within a second end the music for this lock. Two audio files in a row that
end within a second (pw-play without a PipeWire server) hand the audio files
to the next player found. The info line under the clock or panel comes from
the PSID/RSID header for a SID tune (Latin-1, control characters removed):
`♪ Title — Author · Year  ·  Esc stops the music`, with the file name when the
title is unknown. For an audio file it comes from the file name:
`nirux-1-ginnungagap.ogg` is `♪ Ginnungagap  ·  NIRUX 1  ·  Esc stops the
music`, any other file its name with `-` and `_` as spaces.
With Nirufont the note is its `music-note` icon. Otherwise, when the theme font has no `♪`, it is drawn from DejaVu Sans, or left out.

**Isolation.** The player is a child of the lock owned by the same user (the
lock has no privileges), in its own session and process group without a
controlling terminal (so its `/dev/tty` keyboard handling cannot stop it with
SIGTTOU on a console-started session), with stdin, stdout and
stderr on `/dev/null`, and `PR_SET_PDEATHSIG` set to `SIGKILL`, so it dies
with the music thread even if the lock itself is killed. Its arguments are
only fixed options, a time, a subtune and a path: nothing typed on the lock screen reaches it
or any log. Authentication, the grabs and the PAM service are unchanged; the
music adds no way to dismiss the lock.

**Stopping.** Unlock, Esc, suspend and (with `stop_on_display_off = true`, the
default) the display going off send `SIGTERM` to the player's process group
from the lock's event loop, which never blocks; the music thread follows with
`SIGKILL` after 0.5 s and reaps the player. Suspend is seen through
`dbus-monitor --system` watching logind's (or elogind's) `PrepareForSleep`;
either value stops the music, and a gap between the boot and monotonic clocks
catches a sleep that was not announced. Once stopped, the music stays stopped
until the next lock.

## The demo layout (`layout = "demo"`)

Each monitor gets two animated bands: the logo band at the top (stars, four
raster bars, the NIRUX logo with an outline and a drop shadow) and the
scroller band at the bottom (stars, copper lines, the sine scroller). The
middle stays black; on the prompt monitor it holds the clock, the entry,
the away time and the status lines in the theme font. When the prompt lines
need more room (a small screen, a large font), the logo band gives way.

A frame is a list of solid rectangles per colour, computed without I/O
(`demo::scene`) and sent as a few dozen `PolyFillRectangle` requests into the
backing pixmap; black is filled only where no bar covers the band, and only
the two bands are copied to the screen. Nothing else on the screen is
redrawn between frames. The frame interval is 40 ms (25 frames a second)
and grows to at most 66 ms when the bands of all monitors together exceed
two full HD screens' worth of pixels, keeping the cadence (a late frame does
not shift the following ones). With the display off (DPMS) the scene is not
drawn and the loop sleeps until the next clock minute or a DPMS change.

The scroller's text is built when the previous text has scrolled out: the
date and time, the away time, the hostname with `show_hostname = true`, the
next quote in quotation marks with its source, and the tune as its own
segment, `NOW PLAYING  ARTIST - TITLE` (Vorbis comment `ARTIST` and `TITLE`
tags, read from the first 64 KiB of an Ogg Vorbis, Opus or FLAC file, else
the file name; a SID tune's author and title from its header), followed by
the password hint, so the quote never reads as the tune's description. It
is shown in NIRUSID's 8x8 font,
upper case, with accents and Swedish letters reduced to their plain letters
and characters the font lacks left out. With `visual = "auto"` the panel's
audio detector starts CAVA while music plays; the demo reads the spectrum in
its own frames and flashes when the bass jumps above its running average,
fading in about a third of a second.

## The attract layout (`layout = "attract"`)

The game (`arcade.rs`) runs in fixed ticks, 25 a second, on a 320x200
canvas of 16 palette indices (`chunky.rs`). It is fully determined by its
seed: the lock takes a new seed from the clock at start, and every new game
derives its own from it. The loop is title (8 s), high scores (7 s), the
game until the last of three lives is lost, GAME OVER (4 s). The AI picks,
every tick, one of fifteen moves by looking twelve ticks ahead at the
bullets and the flying enemies (the wisps along their wave), plus a pull
towards the lowest target or a power rune; now and then it has a short
lapse and flies straight on, more often as the game gets harder (one level
every 40 seconds), so every game ends. The high score table lives as long as
the lock; a game that beats an entry is added as `NRX`.

Each frame the canvas is compared row by row with the previous one; the rows
that changed become runs of one colour, merged down the rows while they
repeat, and are sent as at most 16 `PolyFillRectangle` requests (one per
colour) per monitor into the backing pixmap, scaled by the whole number
that fits (the playfield and the prompt lines together on the prompt
monitor, the playfield alone, centred, on the others). Only the rows that
changed are copied to the screen; the frame around the playfield is drawn
when its colour changes (the warning colour after a failed attempt). The
frame interval follows the demo layout's rule. The game time is the time
between frames, at most 0.2 s at once, so a slow frame never makes the game
jump, and with the display off nothing is drawn and the game waits. A typed
key repaints the screen with the game as it is at that moment; it never
changes the game. The music's beat (the same spectrum path as the demo)
only changes how bright the explosions and the muzzle flash are drawn.

## The satie layout (`layout = "satie"`)

A load follows a fixed timeline (`satie::Stage`): PRESS PLAY ON TAPE (1.5
s), SEARCHING (2 s), FOUND ERIK SATIE (1.5 s), the bitmap (13 s) and the
colours (6 s), each 1,000 character cells of 4 by 8 wide pixels, left to
right and top to bottom, then READY. A new load starts five minutes after
the last one began. The canvas is 320x224: the 160x200 picture with every
pixel doubled across, and a two-line text strip.

The picture (`assets/satie.bin`, 16,000 bytes, see `docs/CREDITS.md`) holds
six brightness levels; while the bitmap loads they are drawn in greys, and
the colour pass maps them to black, the muted colour darkened, and the
accent dark, as it is and light, and white. Each frame the canvas rows that
changed since the last one are sent with PutImage, scaled by the whole
number that fits (at most 200 KB a request): during the load that is one
band of cells, at rest nothing (the clock in the strip changes once a
minute). The border is drawn as rectangles around the picture: random
stripes in five theme colours every frame while loading, then one settled
colour that brightens a little on the beat while music plays, the warning
colour after a failed attempt. Loading and following the beat run at the
demo layout's frame rate; at rest the layout looks four times a second.
With the display off nothing is drawn.

With `layout = "satie"` and `~/.local/share/nirux/music/nirux-12-gymnopedie.ogg`
present and playable, the music thread plays that one file again and again
instead of scanning the folder; the start gate, the lock reasons, Esc and
the display-off stop work as for any pause music. Without it the folder
plays as usual.

## The jussi layout (`layout = "jussi"`)

The scene is 1000x1010 units, drawn at `s` pixels a unit: the largest
that fits 94 % of the monitor's width and, on the prompt monitor, the
height above the prompt block, at most 1.35 (`jussi::arrange`). A monitor
too small for 0.18 shows the prompt only.

A cycle follows a fixed timeline (`jussi::look`), restarting every 300 s:
the dial glass lights over the first 2.5 s of the lock (only the first
cycle), the eye glows from 0.6 s; the needle (`jussi::needle`) moves from
the left end (later cycles: from Stockholm) to 95 % of the scale between
2.2 and 6.2 s, then back with a small decaying wobble and settles on
Stockholm (52 %) at 11 s. A station comes in with a Gaussian strength over
its place on the scale (`jussi::signal`); the eye's two shadows narrow
with it, from 82 and 52 degrees to 6 and 3 when tuned, and the strip names
the strongest station while it is above 0.35. The portrait comes in from
3 to 18 s, one pixel row at a time from the top, with a bright scan line at
its edge. Tuned, the beat flash (the demo layout's beat detector on the
spectrum) narrows the shadows to 2 and 1 degrees and brightens the eye.
In the warning state the eye opens to 120 and 90 degrees in the warning
colour and flickers, and the dial glass dims and flickers. Reduced motion
uses the tuned, loaded scene at all times and ignores the beat.

The halftone: the brightness map (`assets/jussi.bin`, 240x176 bytes, see
`docs/CREDITS.md`) is sampled bilinearly under the oval, given a little
more contrast and a vignette into the frame, and split into five steps
between six theme tones (dark ground, border to accent in two steps, the
accent, accent to foreground, near white). On a 45 degree screen of cells
about 7 units apart (at least 4 pixels), each pixel takes the lower tone,
or the higher one inside a dot whose area is the step's remainder,
antialiased at the dot's edge.

Drawing: the cabinet, the frame, the caption and the knobs are drawn once
into a still layer; the printed portrait and the lit dial glass into their
own layers. A frame is kept per monitor with the look it shows
(`Scene::update`): each tick computes the look (quantised: glass in 16
steps, the eye's glow in 32 and its shadows in whole even degrees, the
needle in 1/4096) and composes only the rectangles that differ: the whole
glass while it lights, otherwise the band the needle left and entered, the
eye, the strip when its text changes, the portrait rows between the old
and new edge. Those are put with PutImage (at most 200 KB a request) and
copied to the window. A full repaint (a key press) puts the kept frame
again without composing. Moving parts run at the demo layout's frame rate;
at rest the layout looks once a second and finds nothing to draw until the
clock's minute or the tune changes. With the display off nothing is drawn.

With `layout = "jussi"` and `~/.local/share/nirux/music/nirux-13-ohelganatt.ogg`
present and playable, the music thread plays that one file again and again
instead of scanning the folder, exactly as the satie layout does with the
Gymnopedie; the start gate, the lock reasons, Esc and the display-off stop
work as for any pause music. Without it the folder plays as usual.

## The hifi, board and noir layouts (`layout = "hifi"`, `"board"`, `"noir"`)

The scenes are drawn by NIRUKIT (`nirukit::retro::{hifi, board, noir}`,
shared with NIRUSCREENSAVER's scenes of the same names); `src/vintage.rs`
places them and feeds them. Each monitor gets the scene at the largest
scale that leaves room for the prompt block (at most 1.5, 1.7 and 1.4
pixels a unit of the 1000x800, 1047x462 and 1000x730 scenes;
`paint::arrange`); the other monitors show it centred without a prompt. A
monitor too small for a scale of 0.18 shows the prompt alone.

Frames: the board and the rack draw at 60 fps only while something moves,
the film at 24 fps; frames sit on an even clock (each due one interval
after the last, never in a burst after a delay) and the loop waits for the
next one to the microsecond. The changed rectangles reach the backing
pixmap through MIT-SHM (`nirukit::retro::paint::Upload`, one per monitor,
two segments the picture's size taking turns), so no image bytes go
through the X socket; without MIT-SHM (a remote display, a server without
it, `NIRU_NO_SHM`) they go out with PutImage as before 0.47, the same
pixels. At rest no frame is due and the loop sleeps
until a minute changes, an X event, or a helper's wake-up (the audio
detector, NIRUAUVI's first sound after silence, the quote loader, the
calendar look-up, the media follower). With the display off no frame is
drawn, the audio detector pauses, the NIRUAUVI connection and the media
follower stop. `[motion] reduced` (and the battery saver, which keeps
these three layouts rather than switching to `minimal`) draws still scenes.

### hifi

- Levels: NIRUAUVI's per-channel RMS and peak (`Hello` with no bands,
  60 fps, stereo), sampled one presentation delay back on the capture time
  line and interpolated between frames (`nirukit::retro::levels`). The
  connection is made only while the audio detector hears a stream and the
  display is on; a lost service is retried every 2 s. Without NIRUAUVI, or
  with `spectrum_source = "cava"`, the needles rest.
- Ballistics: a second-order meter movement (natural frequency 13.43 rad/s,
  damping 0.81): 99 % of a step in about 290 ms, 1.3 % overshoot, simulated
  in 2 ms steps so it is the same at any frame rate. 0 VU = -14 dBFS RMS,
  full scale +3 VU. PEAK: above -2 dBFS, held 120 ms, faded over 250 ms.
- Reels: they turn while the detector hears music (`Playing`), spin up in
  0.35 s and down in 0.22 s, at a constant tape speed.

### board

- Rows: header, AWAY SINCE, NOW PLAYING, NEXT, a quote over four rows;
  32 flaps each (`board::lines`). A character the drum lacks becomes its
  nearest drum letter or a blank.
- Privacy: `[board] show_details = false` (default) shows `MUSIC PLAYING`
  and `MEETING HH:MM`; `true` shows the tune, the MPRIS track (through
  `playerctl --follow`, only while music plays and the display is on) and
  the event's title.
- NEXT: NIRUBAR's cache in `~/.cache/nirubar/calendar/` for the calendars
  named in `~/.config/nirubar/calendars.toml` (their names only; the URL is
  never read further), expanded with NIRUBAR's own recurrence rules; the
  first timed event starting now or later within 8 days; looked up on a
  thread at start and every 15 minutes; a cache older than 7 days is
  ignored.
- Flips: a changed flap passes at most 5 drum characters, 72 ms each; the
  cascade starts at a row's first changed flap and moves 32 ms a column,
  rows 110 ms apart.
- `flap_sound`: a synthesised rattle (`$XDG_RUNTIME_DIR/nirukit/`), played
  once per change with the first audio player, dying with the lock; its
  stream is excluded from music detection.

### noir

- The film: 24 fps; grain, flicker and specks change every 2nd frame
  (whole picture), in between the glass, the typed text and the light
  patch only.
- Quotes: from the collections in `quotes`, at most about 170 characters;
  typed in 75 to 160 ms a key, slower after punctuation, held 50 s, faded
  1.6 s, then the next.
- `[noir] rain_sound = true`: `Rain on the window.wav` (24 s, synthesised,
  written once to `$XDG_RUNTIME_DIR/nirukit/`) plays again and again as
  this layout's pause music, under `[pause_music]`'s start, stop and lock
  reason rules (`enabled` does not matter). Without it the layout plays
  nothing, and never a SID tune.

## The haxxrain layouts (`layout = "haxxrain"`, `"haxxrain-calm"`)

The scene is drawn by NIRUKIT (`nirukit::retro::haxxrain`, shared with
NIRUSCREENSAVER's `haxxrain` scene); `src/haxxrain.rs` makes one scene per
monitor (the prompt's monitor with `Role::Prompt`, the others with
`Role::Logo`) and feeds it the prompt: the date, the label (PASSWORD, or
CHECKING... during a check), the echo as `prompt_echo` says, the keyboard
layout when there are several, the failure (PAM's message or "wrong
password"), the failed attempts and Caps Lock.

- Cells: the rain is a grid of cells about 1/54 of the monitor's height.
  Each frame computes every cell's key (bit, shade, column depth, dim) and
  draws only the cells whose key changed or whose overlay (the logo, the
  band, the prompt) changed; the changed cells go out as merged rectangles.
- Frames: 15 a second on an even clock (absolute deadlines: a late frame
  does not shift the next ones) while the display is on. Each frame is
  drawn one frame ahead (with MIT-SHM), for its own deadline, onto the backing pixmap; at
  the deadline the loop wakes (to the microsecond) and only copies it to
  the window, then draws the next one. A key, an expose or a failure
  repaints at once (the scene's clock never goes back, so a frame drawn
  ahead is shown a little early then). With the display off nothing is
  drawn; when it comes back the scenes are made again and drawn whole.
- Upload: the changed cells go to the backing pixmap through MIT-SHM
  (`nirukit::retro::paint::Upload`): two segments the size of the monitor
  take turns, private 0600, removed as soon as the server has attached
  them read-only; a segment is written again only after the server has
  confirmed reading it (asked at the start of the previous frame, so the
  answer is there and nothing waits). Without MIT-SHM (a remote display, a
  server without it, a refused attach, `NIRU_NO_SHM` set) the same
  rectangles go out with PutImage and each frame is drawn at its deadline
  as before 0.46: the same pixels either way.
- Reduced motion and the battery saver: the rain is still, no band, no
  glint; the next paint is due at the next minute (the clock), and keys
  repaint the prompt.
- Sound: none. No pause music starts, and the lock, unlock, auth-fail and
  typing sounds are not requested.
- Texts: NIRUX, A MINIMAL X11 DESKTOP and the time away (AFK 17 MIN,
  AFK 1 H 05 MIN), counted from the last input before the lock
  (`NIRU_LAST_INPUT` from NIRUIDLE, else the X idle time when the lock
  started). The clock is in the prompt only.
- Privacy: the host name is never shown; `show_hostname` is ignored here.
- `haxxrain-calm`: `Scene::new_calm`. No decoded bands. On the `Role::Logo`
  monitors the clock (HH:MM) stands under the logo in the retro font,
  centred on its letters, and forms and dissolves with it; the logo and
  the clock are placed as one block. The prompt's monitor is as in
  `haxxrain` (its clock is in the prompt). Everything else is the same.

## The bbs layout (`layout = "bbs"`)

The screen is 80 columns by 30 rows of 8x16 character cells (a 640x480
canvas), shown at the largest whole scale that fits each monitor, centred,
on every monitor; the prompt is part of it. A call follows a timeline
(`bbs::Phase`). The first call types `ATZ` and `AT&F1 M1 L1` (each answered
`OK`) in its first 2.2 seconds, then waits, at most until the pause music's
start gate decides (two to five seconds after locking), so that the dialing
and the handshake sound begin together. From the dial: `ATDT 555-64789`
(typed at once), `RINGING` at 2 s, `CARRIER 14400`, `PROTOCOL: LAP-M`,
`COMPRESSION: V.42BIS` and `CONNECT 14400/ARQ/V42BIS` at 5.75 s, and from
6.45 s the board arrives row by row at 1,440 characters a second (14400
bps, ten bits a character), about 1.7 seconds for the whole screen. A key
that reaches the lock (anything typed, Backspace, Escape) skips to the
board, and so does a check or a failed attempt.

Five minutes after a call began a new one starts (`NO CARRIER`, then the
dial again, without the reset and without sound) if the entry is empty, no
key came in the last minute and no attempt has failed in this lock; the
message of the day changes with it. With `[motion] reduced = true` in
`~/.config/niruwm/appearance.toml` (the appearance contract, schema 1) the
board shows at once, the cursor and the lights stay still and the line
never drops.

The board's static part is `assets/nirux-bbs.ans`, read once: CP437 bytes,
CR and LF, and SGR colour codes (bold for a bright foreground, blink for a
bright background as with iCE colours), up to the end-of-file mark before
the SAUCE record; a line wraps after the 80th column. The values, the
message of the day, the tune, the prompt, the lines under it and the status
bar are written into a copy every frame. Block elements, the three shades,
the single and double box lines and a few symbols (`·`, `■`, the notes) are
drawn from fixed pixel patterns; printable ASCII uses NIRUSID's 8x8 font
with every row doubled; any other code is a small block, so nothing ever
depends on a font.

The ANSI colours map to the theme palette of the chunky layouts (accent,
its cool and warm neighbours, warning and greys, each from the active
theme): 0 black, 1 red the warning colour, 2 green the warm neighbour,
3 brown the accent dark, 4 blue the cool neighbour dark, 5 magenta the warm
neighbour dark, 6 cyan the cool neighbour, 7 light grey, 8 dark grey,
9 light red the warning light, 10 light green the warm neighbour light,
11 yellow the accent light, 12 light blue the accent, 13 light magenta the
muted grey, 14 light cyan the cool neighbour light, 15 white.

Each frame the cells that differ from the last frame are drawn into the
canvas, and the canvas rows they cover are sent with PutImage (at most 200
KB a request) and copied to the screen. While a call runs the layout looks
every 40 ms; online it wakes for the cursor's blink (every 0.53 s), while
pause music plays every 80 ms for the RD light (the bass of the CAVA
spectrum, as in the demo), and for the SD light going out 150 ms after a
key. With the display off nothing is drawn.

### The modem handshake

With `layout = "bbs"`, `modem::wav` makes a 5.9 second mono WAV file
(22,050 Hz, 16 bit): 0.3 s of silence, a dial tone (350 and 440 Hz), the
touch tones of 555-64789, one ring back (440 and 480 Hz), the 2100 Hz
answer tone with a phase reversal, two short tones, and the training hiss
from a 23-bit noise register like the SID's, over a faint carrier. Square
and triangle voices with 8 ms attack and release go through a one-pole
low-pass at 3.5 kHz; the peak is 0.16 of full scale. The music thread
writes it, when the start gate has opened, to
`$XDG_RUNTIME_DIR/nirulock-intro-PID.wav` (a new file, mode 0600, never
following a link; the temporary directory without a runtime directory),
plays it once with the first audio player found, as an isolated child like
every tune (its own session, no terminal, killed with the lock, excluded
from "other audio"), removes it, and goes on with the pause music. Esc,
suspend and the display going off stop it like the music. Without an audio
player, or when the file cannot be written, the music starts without it.

## The hacker layout (`layout = "hacker"`)

The screen is 100 columns by 31 rows of 8x16 character cells (an 800x496
canvas), shown at the largest whole scale that fits each monitor, centred,
on every monitor; the prompt is part of it. Characters are drawn as in
`bbs`: block, shade and box characters from fixed pixel patterns, printable
ASCII in NIRUSID's 8x8 font with every row doubled, in capitals.

**Boot** (`hacker::Phase::Boot`, 5.3 seconds from the lock): the banner
with the version, a copyright line, `> BOOT --SILENT /DEV/ICE0` typed at 28
ms a character, three `[ OK ]` lines, `> HANDSHAKE BIFROST/7`, the SYN and
cipher lines, `> TRACE YGGDRASIL --DEEP`, ten hex dump lines at 55 ms each,
`DECRYPTING` (0.7 s) and `UPLINK` (0.4 s) progress bars of 30 cells,
`LINK ESTABLISHED. CONSOLE SEALED, OPERATOR AWAY.` and
`PASSPHRASE REQUIRED.`, with a blinking block cursor. A key that reaches
the lock, a check or a failed attempt skips to the open console; reduced
motion never shows the boot.

**Console** (`hacker::Phase::Console`): the title bar, then the panes open
90 ms apart (MEMORY, TRACE, SNIFFER, CLOCK, INTERCEPT, SIGNAL,
AUTHENTICATION), with the status bar at once. All made-up data comes from a
per-lock random seed through a hash, so a moment is always drawn the same:

- MEMORY: ten lines of eight bytes; the dump moves up a line every second;
  one line in four holds a Norse word, one in eight trails off in zeros; a
  scan cursor steps across the newest line every 0.25 s.
- TRACE: a globe of radius 72 canvas pixels tilted 22 degrees, parallels
  every 30 degrees and twelve meridians turning 4 degrees a second in
  one-second steps, the far side faint; eleven nodes (YGGDRASIL, ASGARD,
  ALFHEIM, VANAHEIM, BIFROST, MIDGARD, JOTUNHEIM, NIDAVELLIR, NIFLHEIM,
  MUSPELHEIM, HEL) and 19 links. Every 12 seconds a new route of four to six
  nodes along the links (never one twice) is traced, a hop each 1.2
  seconds; the table lists the hops with made-up round trip times, then
  TRACE COMPLETE and the last node blinks in a ring.
- PACKET SNIFFER: one in three half-second slots carries a packet; the
  newest five are listed with the time of day, source and destination
  (node and port), protocol (TCP, UDP, TLS, DNS, ICMP), length and flags;
  a line is bright for its first second.
- CLOCK: the time in the 8x8 font as dots of 3x3 pixels on a 4 pixel
  pitch, the colon blinking each second; the date and SEALED with the time
  since the lock.
- INTERCEPT: up to four lines of 58 columns from the `quotes` collections
  (a cut quote ends in `...`), the source on the frame (a parenthesis the
  quotes reader cut off is dropped); a short NIRUX text without quotes. A
  new quote every five minutes of the console, unless a key came in the
  last minute or the entry is not empty.
- SIGNAL: without music a carrier sine under a slow envelope that moves in
  steps of 0.25 s; while pause music plays (the CAVA spectrum, as in
  `demo`) an analyser of bars of 2 pixel segments, brighter while the beat
  flash is lit; `NOW PLAYING  ARTIST - TITLE` on its last line, or the tune
  alone with NOW PLAYING in the pane's title when it does not fit.
- AUTHENTICATION: `ENTER PASSPHRASE:` and the entry as `prompt_echo` shows
  it with a block cursor blinking each 0.5 s (hidden while checking),
  `N FAILED ATTEMPTS` on the right, and one line of messages:
  `VERIFYING PASSPHRASE...`, `ACCESS DENIED: <reason>` (INVALID PASSPHRASE
  for a wrong password, otherwise PAM's message or the error), PAM's
  message while prompting, `CAPS LOCK IS ON`, or a calm default.

While the attempt shows as failed (`State::Wrong`, two seconds), a double
frame in the warning colour covers the middle with ACCESS DENIED at three
times the font size, the reason and `ATTEMPT N LOGGED`; the prompt's frame
and label turn to the warning colour. In its first 0.45 s the frame flashes
inverted every 80 ms, five rows slip up to four columns sideways, 40 cells
turn to noise blocks and the big letters jitter, a new pattern every 40 ms;
with reduced motion the box shows without any of it.

The 16 ANSI colours map to the theme palette as in `bbs`; the console uses
brown (the accent dark) for frames and quiet text and as the bars'
background, light blue (the accent) for its text, yellow (the accent
light) for titles and what is new, cyan and light cyan (the cool
neighbour) for addresses and labels, red and light red (the warning colour
and its flash) for ACCESS DENIED and Caps Lock, and white. The pixel panes
use the same palette slots directly. At a scale of two and more the last
screen line of every canvas row uses the palette at 70 % (scanlines),
except with reduced motion.

Each frame the cells that differ from the last are drawn into the canvas;
the globe, the clock and the signal are drawn again only when their
picture changes (and after a full redraw); the ACCESS DENIED box is drawn
last. The canvas is compared with what the screen shows, and for each row
of cells the runs of changed cell columns (gaps under four cells joined,
the same runs on the next row merged) are sent with PutImage (at most 200
KB a request) and copied to the window with one flush. While booting,
opening the panes and glitching the console wakes every 40 ms, while pause
music plays every 80 ms, otherwise on the next quarter second, and for the
TX light 150 ms after a key. With reduced motion it wakes only at the next
minute for the clock. With the display off nothing is drawn. The layout
plays no sound of its own; the pause music follows its usual rules.
