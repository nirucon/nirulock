# NIRULOCK

Native X11/PAM lock screen with clock, away time and a themed CAVA spectrum or quotes.

**Status: beta** · Part of the [NIRUX](https://github.com/nirucon/nirux) suite · [MIT License](LICENSE)

![NIRULOCK](docs/screenshots/main.png)

## About

NIRULOCK is the lock screen of NIRUX. It authenticates only through PAM, grabs
keyboard and pointer itself and draws a calm, opaque screen in the colours of
the active NIRUX theme: a large clock, how long you have been
away, the password prompt and, while music plays, a live CAVA spectrum. When
it is quiet, it shows a quote from Hávamál or the Stoics instead.

It also publishes `_NIRU_LOCK_READY` once its grabs are verified, which is what
NIRUWM's lock-then-suspend relies on, so the machine never suspends with an
unlocked screen.

An application that holds the grabs (an open menu, a drag) does not stop the
lock: NIRULOCK tries for 5 seconds, releases held mouse buttons, presses Escape
and then unmaps open popup menus so X ends their grabs. It never kills a
program; if the grabs still cannot be taken it fails and says why.

`nirulock --check-password` checks one line from standard input with PAM, as
the lock screen does (exit 0 accepted, 1 refused, 2 error). NIRUREMOTE uses it
before it shows an own desktop whose lock could not be confirmed.

`nirulock --boot-look DIR` writes the haxxrain-calm logo (`DIR/logo.png`, one
pixel a logical pixel) and its colours (`DIR/look.toml`) for the active theme.
NIRUX gives them to NIRUSPLASH, so GRUB and the boot splash show the logo of
the lock screen. Nothing is shown or locked.

## Features

- PAM-only unlock for the process owner; it refuses to start rather than fall
  back to `$USER` or `root`.
- PAM module messages (for example `pam_faillock` lockouts) shown under the
  prompt; failures counted and shown in the theme's warning colour.
- Caps Lock indicator and the active keyboard layout next to the prompt
  (`[SE] password:`) when more than one layout is configured.
- Real XKB input via libxkbcommon (dead keys, AltGr, keypad, compose), loaded
  at run time with a built-in fallback.
- Twenty layouts: `haxxrain-calm` (default since 0.50.0, see below), `ascii-cava` ("NIRUX ascii" with the spectrum), `ascii`, `demo` (a C64 demo: chunky pixel logo, raster bars, sine scroller), `attract` (a C64 shoot 'em up that plays itself, like an arcade game's attract mode), `satie` (a C64 loading screen of Erik Satie, with his Gymnopedie), `jussi` (a 1950s radio broadcast with Jussi Björling, with O helga natt), `bbs` (NIRUX BBS, a dial-up bulletin board in ANSI art, with a modem handshake), `hacker` (the NIRUX intrusion console, a retro hacker's terminal left running), `hifi` (a 1970s hi-fi rack whose VU needles follow the music), `board` (a split-flap departure board), `noir` (a 1940s film noir room in the rain), `haxxrain` (NIRUX haxxrain: binary rain behind the chrome NIRUX logo, silent), `haxxrain-calm` (the same without the bands of text), `afkclock` (a big phosphor segment clock with the time away, silent), `ready` (an 8-bit home computer start screen with the password as a BASIC prompt, silent), `cava`, `minimal`, `terminal`, `runic` and `corner`.
- `visual = "auto"`: CAVA spectrum only while music plays, otherwise rotating
  quotes; CAVA and audio monitoring stop completely with the display off.
- Password-length hiding with `prompt_echo = "pulse"`.
- Every copy of the password is wiped after use; nothing about keys is logged.
- Optional NIRUX sounds through NIRUNOTIFY (`auth-fail`, `lock`, `unlock`,
  and a quiet typewriter click for each password key, `lock-typing`).
- Pause music (`[pause_music]`, on by default, but only when you lock by
  hand: never on idle, suspend or a script's lock): NIRUX's own SID-style
  chiptunes from `~/.local/share/nirux/music` (or your own `.sid` collection,
  even a whole HVSC, or any `.ogg`, `.opus`, `.flac` or `.wav` files) in a
  shuffled order while the screen is locked and nothing else is playing. Esc
  stops it.

## Requirements

- Debian, Arch or Void Linux (glibc), x86_64, with X11.
- PAM and sudo once, to install `/etc/pam.d/nirulock`.
- Optional: [CAVA](https://github.com/karlstav/cava) for the spectrum,
  PipeWire (`pipewire-pulse`) or PulseAudio for music detection,
  libxkbcommon/libxkbcommon-x11 for full keyboard handling, a runic font for
  the `runic` layout.
- Optional, for `[pause_music]`: for audio files (NIRUX's own music is Ogg
  Vorbis) one of `pw-play` (PipeWire, preferred), `ffplay` (FFmpeg) or `mpv`;
  for `.sid` tunes `sidplayfp` (Debian `sidplayfp`, Void `sidplayfp`, Arch:
  the AUR package `sidplayfp` on top of `libsidplayfp` from `extra`); and
  `dbus-monitor` (stops the music before suspend).
- Building from source: Rust 1.85 or newer, a C linker, PAM development
  headers and a monospace font.

## Installation

### With NIRUX

NIRULOCK is a core component. `nirux install` installs it, including the PAM
service, and `nirux update` keeps it current. See the
[NIRUX README](https://github.com/nirucon/nirux#installation).

### Standalone

The released binary needs no Rust:

```sh
git clone https://github.com/nirucon/nirulock
cd nirulock
./install.sh
```

The installer puts `nirulock` in `~/.local/bin` and asks for sudo to write
`/etc/pam.d/nirulock`, which includes your distribution's normal
authentication stack (templates for Debian, Arch and Void are in `pam/`).

| Option | Effect |
|---|---|
| `--build` | Build from this checkout instead of downloading |
| `--check` | Verify what is installed |
| `--prefix DIR` | Install under `DIR` instead of `~/.local` |
| `--uninstall` | Remove what the installer installed |

## Usage

```sh
nirulock                      # lock now (--lock is accepted and does the same)
nirulock --reason manual      # lock now, saying why (see below)
nirulock --config             # print the effective settings; exit 1 on a bad value
nirulock --preview [--config-file PATH]  # show the layout in a normal window
nirulock --version
nirulock --help
```

`--preview` shows the lock screen's layout in an ordinary window, with the
settings in `PATH` (a complete lock.toml, as NIRUSETTINGS writes for its
Preview button) or the usual lock.toml. It never locks: no keyboard or
pointer grab, no password check, no sound or pause music, no lock marker.
Typing shows the echo and Enter the wrong-password look; Escape, a click or
closing the window ends it (exit 0). A bad value exits 2 and is named.

`--reason` (or the `NIRULOCK_REASON` environment variable; the argument
wins) tells the lock why it was started: `manual`, `idle`, `suspend`,
`script` or `session`. It only decides whether the [pause music](#pause-music)
may play; the lock itself, the grabs and PAM are the same for every reason.
No reason, or one this release does not know, locks normally without pause
music, so an older caller never gets noisier. In NIRUWM the reasons come from
the callers:

| Lock from | Reason |
|---|---|
| `Super+Escape` (NIRUWM `lock` action), the launcher's lock actions and Quick Settings | `manual` |
| `niructl lock` typed in a terminal, or `niructl lock --manual` | `manual` |
| `niructl lock` without a terminal (SSH command, cron, scripts) or `niructl lock --silent` | `script` |
| NIRUIDLE after the screensaver | `idle` |
| Lock before suspend, lid close, `niructl suspend`, `Super+Shift+Escape` | `suspend` |
| An older caller that passes nothing | `unspecified` |

In NIRUWM, `Super+Escape` locks and `Super+Shift+Escape` locks and then
suspends. `niruidle` locks automatically after the screensaver (see `[idle]`
in the NIRUWM config). In NIRUX, `nirux manual lock` describes locking, the
idle ladder and every lock setting.

On the lock screen: type the password and press Enter. Escape clears the
entry (and stops the pause music for the rest of this lock); Backspace first
cancels a pending dead key.

### Layouts

Choose one with `layout`:

| Layout | Composition |
|---|---|
| `ascii-cava` | "NIRUX ascii": the NIRUX banner typed out slowly on every monitor with "A MINIMAL X11 DESKTOP" and a blinking block cursor under it; on the prompt monitor the CAVA spectrum (as wide as the banner) while music plays, then the clock, prompt and away time |
| `ascii` | The same without the spectrum |
| `demo` | A Commodore 64 demo on every monitor: a big chunky NIRUX logo wobbling over moving raster bars and a starfield, and a sine scroller along the bottom with the time, the away time, the tune and a quote; the clock, prompt and away time in the calm black middle of the prompt monitor |
| `attract` | An arcade cabinet in attract mode: NIRUX RAID, an original C64 style shoot 'em up, plays itself in a framed playfield (title, high scores, a game, GAME OVER, again); the clock, prompt and away time on black below it |
| `satie` | A C64 tape loading screen: a portrait of Erik Satie loads cell by cell while loader stripes flicker in the border, then rests; NIRUX's Gymnopedie No. 1 plays as the pause music when installed; the prompt on black below |
| `jussi` | A 1950s radio broadcast: a valve radio warms up, its needle sweeps the stations and settles on Stockholm while the green magic eye closes, and a portrait of Jussi Björling comes in line by line as a halftone print above it, then rests; NIRUX's O helga natt plays as the pause music when installed; the prompt on black below |
| `bbs` | NIRUX BBS: the modem dials a bulletin board and its ANSI screen arrives at 14400 bps: an ANSI Yggdrasil, the NIRUX logo, the system box, a quote as the message of the day, the tune, and a `LOGIN:` and `PASSWORD:` prompt; a SID style modem handshake starts the pause music |
| `hacker` | The NIRUX intrusion console, a hacker's terminal of the films left running: it boots fast (ICE, handshake, trace, hex dump, progress bars), then settles into panes: a hex dump, a trace across a wire-frame globe of the nine realms, a packet sniffer, a dot-matrix clock, a quote as the intercepted message of the day, a signal that follows the music, and `ENTER PASSPHRASE:`; ACCESS DENIED flashes with a glitch |
| `hifi` | A 1970s hi-fi rack: two VU meters whose needles follow the left and right channel (from NIRUAUVI) with real meter ballistics and peak lamps, and a cassette deck whose reels turn while music plays; still in silence; the prompt on black below |
| `board` | A split-flap departure board: the date and clock, AWAY SINCE, NOW PLAYING, NEXT (your next meeting from NIRUBAR's calendars) and a quote, the letters falling in a short cascade when a row changes; only times and generic words by default (`[board]`); the prompt below |
| `noir` | A 1940s film noir room in black and white: rain runs down the window, the blinds throw their stripes on the wall, now and then a passing car's lights sweep across, and a quote is typed out on the wall; film grain and a soft vignette; silent unless `[noir] rain_sound = true`; the prompt below |
| `haxxrain` | NIRUX haxxrain: binary rain whose bits are real ASCII (NIRUX, A MINIMAL X11 DESKTOP, the time away such as AFK 17 MIN) in the theme's accent behind the chrome NIRUX logo; now and then a band of the rain resolves into plain text that glides by; the password field, clock and date under the logo in the retro font; no sound at all |
| `haxxrain-calm` | Default (since 0.50.0). NIRUX haxxrain calm: `haxxrain` without the bands of text gliding by; the rain, the logo, and the clock, date and password field under it; the other monitors show the clock under the logo; no sound at all |
| `afkclock` | NIRUX afkclock: a big segment clock (HH:MM) in dim phosphor with scanlines and faint unlit segments, the colon blinking, the time away under it (AFK 00:42), then the chrome NIRUX logo and the prompt; styles `vfd`, `amber`, `flip` (split-flap cards) and `accent` in `[afkclock]`; draws only what changes; no sound at all |
| `ready` | NIRUX ready: an 8-bit home computer start screen: a wide border in the theme's accent, the NIRUX logo in block graphics, `**** NIRUX BASIC V0.15 ****`, `READY.`, a program that prints the time every second and the time away, and the password as a BASIC prompt (`LOGIN`, `PASSWORD?` with a blinking block cursor, `?SYNTAX ERROR` when it is wrong); colours, border and CRT look in `[ready]`; no sound at all |
| `cava` | Large clock above the spectrum or a quote; lock state, away time and prompt below |
| `minimal` | Centred clock, lock state, away time and prompt |
| `terminal` | Left-aligned monospace screen with a `~$ lock` line |
| `runic` | The minimal composition under a Hávamál stanza carved in runes (Nirufont Elderfuthark Carved) over its Latin text; with `quote_runes = false`, or without Nirufont, see below |
| `corner` | Clock top-left, away time at the bottom, prompt centred |

The hostname is not shown unless you set `show_hostname = true`; it then
appears under the clock (`hostname:~$ lock` in `terminal`). The `haxxrain`
layouts never show it and ignore the key.

### Fonts and icons

The clock, prompt and labels use the theme's monospace font, Nirufont Mono
when Nirufont is installed (NIRUX installs it), else JetBrains Mono or
DejaVu Sans Mono as before; `font_path` still wins. The `cava` layout's
quotes and the runic stanzas' Latin lines use Nirufont Sans when it is
installed and no `font_path` is set, else the monospace font. With Nirufont
the lock state, a wrong password and Caps Lock carry Nirufont icons (lock,
auth-fail, caps-lock) and the pause music's note is the music-note icon;
without it they are the plain words as before.

### Hávamál in runes

In the `runic` layout (`quote_runes = true`, the default) a stanza of
Hávamál is carved line by line in Nirufont Elderfuthark Carved, each rune
line over the Latin line it spells, with the source below; a new stanza
comes every five minutes, and only stanzas that fit the screen are chosen.
The stanzas are the `havamal-*` collections and your own
`~/.config/niru/quotes.txt` (or the `havamal`/`quotes` patterns you list in
`quotes`). Without Nirufont Elderfuthark the stanza is shown as plain text
(the rune row ornament from another runic font stays, if one
is installed). `quote_runes = false` gives the old composition with the
ornamental rune row.

The transliteration is a readable modern spelling in the 24 runes of the
Elder Futhark: ᚠ f, ᚢ u (also ú, ü, y, ý), ᚦ th (also þ, ð), ᚨ a (also á,
å), ᚱ r, ᚲ k (also c, ck, q; x is ᚲᛊ), ᚷ g, ᚹ v and w, ᚺ h, ᚾ n, ᛁ i (also
í), ᛃ j, ᛇ ei, ᛈ p, ᛉ z, ᛊ s, ᛏ t, ᛒ b, ᛖ e (also é, ä, æ), ᛗ m, ᛚ l, ᛜ ng,
ᛞ d and ᛟ o (also ó, ö, ø). Case does not matter, a doubled letter is carved
once (`alla` is ᚨᛚᚨ), words are separated by ᛫, and digits, punctuation and
letters without a rune are left out. The table is in `src/runes.rs`.

The two ascii layouts look like an old terminal. The banner is typed one `#`
at a time (about seven seconds in all, the same pace as NIRUSCREENSAVER's
`ascii` scene); the character just typed glows white and settles into the
theme's accent colour (the text colour when the accent is too dim on the
background), and a large banner has a dark scanline through every third
pixel row. The password prompt works from the first moment. Only what changes
is drawn: one character while typing, the cursor's cell when it blinks. With
the display off the cursor stops.

### The demo layout

![The demo layout](docs/screenshots/demo.png)

`layout = "demo"` turns the lock screen into a small C64 demo. The NIRUX logo
is built from NIRUSID's own 8x8 pixel font (drawn for NIRUSID, not the
Commodore character set), one block per font pixel, and wobbles row by row
while four raster bars swing up and down behind it. A sine scroller along the
bottom carries the date and time, how long the screen has been locked, the
hostname (only with `show_hostname = true`), a quote from the `quotes`
collections in quotation marks with its source, and the tune that plays as
its own segment, artist and title only (`NOW PLAYING  NIRUX - GIMLE`; a SID
tune shows its author and title, another audio file its `ARTIST` and `TITLE`
tags or its file name); Swedish letters are shown as their plain
letters (Å and Ä as A, Ö as O). While music plays, the bars and the logo
flash on the beat (the CAVA spectrum is used for that and never drawn).

The colours come from the active NIRUX theme: its accent, two neighbours of
the accent on the colour wheel, the warning colour and the text colour, each
shaded from black to a light shine like a C64 raster bar. A grey theme such
as Niru Noir gives a chrome and gold demo; the background stays black.

The clock, the password prompt, the away time, the keyboard layout, Caps Lock
and every failure message sit in the black middle of the prompt monitor in
the theme font, where nothing animated passes behind them. A failed attempt
also turns the raster bars to the warning colour while its message shows.
Every monitor shows the logo and the scroller.

It animates at 25 frames a second and draws only the two animated bands. In a
software X server (Xvfb, the worst case) at 1920x1080 the lock used about 1 %
of one core and the X server about 4 %; with a GPU-accelerated X server the
server's part is much smaller. Very large screens (4K) drop to as low as 15
frames a second to stay frugal. With the display off (DPMS) nothing is drawn
at all. The other layouts stay as they were. Since 0.50.0 the default
layout is `haxxrain-calm`.

### The attract layout

![The attract layout](docs/screenshots/attract.png)

`layout = "attract"` makes the lock screen an arcade cabinet that nobody is
playing. Like a Commodore 64 game left alone, it shows its title screen, the
high score table and then a game that plays itself, until the last life is
lost: GAME OVER, and round again with a new game.

The game is NIRUX RAID, made for NIRULOCK (no existing game's name, look,
characters or music): a vertical scrolling shoot 'em up over a river through
a Norse forest, with runestones and the roots of Yggdrasil. A small rune
craft flies it, steered by a simple AI that looks a few moments ahead,
dodges bullets and wisps, lines up under its targets and picks up power
runes (`P` widens the shot, `S` gives a shield). It fights will-o'-wisp
formations, iron drones, rune towers on the banks and longships on the
river, with explosions of particle debris, a score, lives and a high score.
The AI is good but not perfect, so the games differ in length (one to a few
minutes, sometimes more), and every game has its own seed.

It is drawn like the real thing: a 320x200 picture with 16 colours in the
NIRUSID 8x8 font, scaled up by a whole number (three times on a full HD
screen) with sharp pixels, inside a frame. The colours come from the active
NIRUX theme: the accent, two neighbours on the colour wheel for the river
and the forest (turned from the warning colour when the accent is grey),
the warning colour for bullets and fire, the text colour and greys from the
muted colour, on black.

The clock, the password prompt, the away time, the keyboard layout, Caps
Lock and every failure message sit on plain black below the playfield in the
theme font; the game never draws there. A failed attempt turns the frame to
the warning colour while its message shows. Typing never reaches the game:
it runs on its own clock and seed. While pause music plays, the tune shows
in the bottom strip as `NOW PLAYING  ARTIST - TITLE` and explosions and the
muzzle flash light up on the beat. Every monitor shows the same game (one
game, drawn on each), centred; a screen too small for the playfield above
the prompt shows the prompt only.

It runs at 25 frames a second and draws only the rows of the picture that
changed. In Xvfb at 1920x1080 the lock used about 1 % of one core (the X
server 2 to 3 %) and about 10 MB of memory. Very large screens get fewer
frames a second, and with the display off nothing is drawn and the game
waits.

### The satie layout

![The satie layout](docs/screenshots/satie.png)

`layout = "satie"` is a Commodore 64 game loading from tape, except that
the game is Erik Satie. The screen says PRESS PLAY ON TAPE, searches, finds
ERIK SATIE and loads: the picture comes in character cell by character
cell, top to bottom, first in greys while coloured loader stripes flicker
in the wide border, then the colours, cell by cell, until it says READY. and
the border settles. Every five minutes it loads again. Under the picture a
text strip in NIRUSID's 8x8 font shows ERIK SATIE 1866-1925, GYMNOPEDIES,
the clock and, once loaded, the tune that plays (`ERIK SATIE - GYMNOPEDIE
NO. 1`) or READY. and the away time.

The picture is Henri Manuel's photograph of Satie from about 1920, which is
in the public domain (source and licence in [docs/CREDITS.md](docs/CREDITS.md)),
converted offline by `tools/satie-picture.py` to a C64 multicolour bitmap:
160x200 pixels twice as wide as tall, six brightness levels with ordered
dithering. The levels take the active theme's colours at run time (black, a
dark grey, the accent in three shades and white), so the niru-satie theme
gives a sepia portrait and a grey theme a black and white one.

When NIRUX has installed its arrangement of Gymnopedie No. 1
(`~/.local/share/nirux/music/nirux-12-gymnopedie.ogg`), it is the pause
music of this layout, played on its own again and again; the usual
`[pause_music]` rules decide whether music plays at all (by default for
manual locks). Without it the layout plays the usual pause music. While
music plays, the settled border brightens a little on the beat.

The clock, the password prompt, the away time, the keyboard layout, Caps
Lock and failure messages sit on black below the picture in the theme font;
a failed attempt turns the border to the warning colour. Every monitor
shows the same picture. Only the rows that change are drawn, so the loaded
picture costs next to nothing to keep: in Xvfb at 1920x1080 the lock used
0.1 to 0.2 % of one core at rest, about 1 % while loading, and about 11 MB
of memory. With the display off nothing is drawn.

### The jussi layout

![The jussi layout](docs/screenshots/jussi.png)

`layout = "jussi"` is a 1950s radio broadcast, a tribute to Jussi Björling
(1911-1960), made for the NIRUX Jussi theme (Jussi Salvia Nocturne). A
valve radio of the fifties stands under an oval portrait like the ones on
concert posters and in radio magazines of the time, with the caption JUSSI
BJÖRLING 1911-1960.

When the lock starts the radio warms up: the dial glass lights and the
green magic eye, an EM34-style tuning tube, begins to glow. The needle
sweeps across the long wave (LV: Luxembourg, Motala, Oslo) and medium wave
(MV: Hilversum, Köpenhamn, Stockholm, Göteborg, Hörby) scales, the eye's
shadow narrowing at each station, and settles on Stockholm. Meanwhile the
portrait comes in line by line, like a picture over the wire, as a halftone
print, and rests. Every five minutes the radio tunes in again. The text
strip under the radio reads RADIOTJÄNST, the station while tuning, then the
tune that plays (`Adolphe Adam - O helga natt`) or the away time, and the
clock. RADIOTJÄNST is period flavour: no logo is drawn and nothing claims
to be official.

The portrait is the owner's own artwork of Jussi Björling (the Jussi
theme's wallpaper, see [docs/CREDITS.md](docs/CREDITS.md)), converted
offline by `tools/jussi-picture.py` to a 240x176 brightness map. At run
time it becomes a halftone print on a 45 degree screen in six tones of the
active theme, and the radio takes its colours from the theme too: the Jussi
theme gives sage and cream, niru-satie sepia, niru-noir black and white.

When NIRUX has installed its arrangement of O helga natt, Adolphe Adam's
Cantique de Noël (`~/.local/share/nirux/music/nirux-13-ohelganatt.ogg`,
NIRUDEMO 0.3.0 and later), it is the pause music of this layout, played on
its own again and again; the usual `[pause_music]` rules decide whether
music plays at all (by default for manual locks). Without it the layout
plays the usual pause music. While music plays the magic eye closes a
little further and glows on the beat.

The clock, the password prompt, the away time, the keyboard layout, Caps
Lock and failure messages sit on black below the radio in the theme font;
a failed attempt makes the eye flicker open in the warning colour and the
dial glass flicker, as when a station is lost. Every monitor shows the
radio and the portrait. `[motion] reduced` shows the tuned radio and the
whole portrait at once and keeps the eye still.

Everything is drawn at the screen's own resolution with antialiased
shapes (at most 1.35 pixels a unit of the 1000x1010 scene, so a 4K screen
keeps a sane amount of memory). The still parts are drawn once per layout;
then only what changes is put with PutImage: the band the needle moves in,
the eye, the new rows of the portrait and the strip. In Xvfb at 1920x1080
the lock used about 2 to 4 % of one core while the radio tunes in (the
first 18 seconds), 0.05 to 0.2 % at rest, and about 17 MB of memory. With
the display off nothing is drawn.

### The bbs layout

![The bbs layout](docs/screenshots/bbs.png)

`layout = "bbs"` calls NIRUX BBS, a bulletin board of the modem era, on an
80x30 text screen. When the screen locks, the terminal resets the modem
(`ATZ`, `OK`), dials `ATDT 555-64789` (555 is the made-up exchange of
films, 64789 spells NIRUX on a phone), hears `RINGING`, gets its carrier
(`CARRIER 14400`, `PROTOCOL: LAP-M`, `COMPRESSION: V.42BIS`,
`CONNECT 14400/ARQ/V42BIS`), and the board's ANSI screen comes in cell by
cell at the speed of the line, in about two seconds:

- an ANSI picture of Yggdrasil, the world tree, under the moon and the
  stars, in a double frame;
- the NIRUX logo in half blocks with a shine and a drop shadow, over
  BULLETIN BOARD;
- the system box: node, connection, date, time, time online (since the
  screen locked) and status (LOCKED, SYSOP AWAY);
- the message of the day: a quote from the `quotes` collections, in
  quotation marks, its source on the box's bottom line (a welcome from the
  sysop without quotes);
- `♫ NOW PLAYING  ARTIST - TITLE` while pause music plays (only the artist
  and the title, as in `demo`);
- `LOGIN: SYSOP` and `PASSWORD:` with a blinking cursor.

The bottom line is the terminal's status bar: NIRUTERM, the keyboard layout
(when more than one is configured), the line, the time online, Caps Lock
and the modem's lights, HS AA CD OH RD SD TR MR. SD lights when a key is
typed; RD flickers on the beat while music plays.

The password entry honours `prompt_echo`. A failed attempt says
`ACCESS DENIED: INVALID PASSWORD` in the warning colour, and the status in
the box reads ACCESS DENIED; afterwards the failed attempts, PAM's own
message (a faillock lockout) and `CAPS LOCK IS ON` stay under the prompt.
The login is always SYSOP: no user or host name is shown. Typing skips the
call and shows the board at once. Every five minutes the line drops
(`NO CARRIER`) and the board is called again, unless someone typed in the
last minute or a login failed. With `[motion] reduced = true` in the NIRUX
appearance contract (`~/.config/niruwm/appearance.toml`) the board shows at
once, the cursor does not blink and the line never drops.

The board is a real ANSI file of the era, `assets/nirux-bbs.ans` (CP437
characters, ANSI colours with iCE colours, a SAUCE record), drawn by
`tools/bbs-art.py` (see [docs/CREDITS.md](docs/CREDITS.md)). The block,
shade and box characters (`░▒▓█▀▄▌▐` and the single and double lines) are
drawn as exact pixel patterns, so they need no font and always join up;
letters and digits are NIRUSID's 8x8 pixel font at double height, as on a
CGA screen, in capitals (Swedish and other letters lose their marks). The
16 ANSI colours are roles on the active NIRUX theme: the accent in three
shades (the logo, the bark), its cool neighbour (the boxes, the labels, the
status bar), its warm neighbour (the leaves), the warning colour (red) and
greys. niru-satie gives a sepia logo and a brown tree, niru-nord a frosty
one.

When the pause music plays (by default only for a manual lock), it starts
with a modem handshake in SID style: dial tone, the number in touch tones,
a ring, the answer tone and the training hiss, about six seconds, quiet
(peak about -20 dBFS), synthesized by NIRULOCK from square, triangle and
noise voices. It is written as a WAV file to the runtime directory and
played once by the same audio player as the music (`pw-play`, `ffplay` or
`mpv`), then the usual tunes follow; the dialing on screen waits for the
music's start decision so the two go together. Esc stops it like the music.
Without an audio player (only `sidplayfp`) the handshake is left out.

Only the character cells that change are drawn. In Xvfb at 1920x1080 the
lock used about 0.3 % of one core while calling, 0.1 to 0.2 % online (the
cursor blinks twice a second), nothing with reduced motion, and about 11 MB
of memory. With the display off nothing is drawn. The text screen is shown
at the largest whole scale that fits each monitor (twice at 1920x1080), on
every monitor.

### The hacker layout

![The hacker layout](docs/screenshots/hacker.png)

`layout = "hacker"` is the NIRUX intrusion console, a hacker's terminal in
the style of the 1980s and 90s films and cyberpunk novels that has been
left running. It is a 100x31 text screen. When the screen locks, the
console boots in about five seconds: the banner, `[ OK ]` lines for the ICE
breaker, the keyring and the cloak, a handshake with BIFROST/7, a deep
trace, a burst of hex dump and two progress bars (`DECRYPTING`,
`UPLINK`), then `PASSPHRASE REQUIRED.` Its panes open one after the other:

- MEMORY: a hex dump that scrolls a line a second, with a scan cursor on
  the newest line;
- TRACE: a wire-frame globe turning slowly, a mesh of the nine realms and
  the bridges between them (YGGDRASIL, ASGARD, BIFROST, MIDGARD and the
  others), and a trace that runs along the mesh hop by hop, with its hop
  table and round trip times;
- PACKET SNIFFER: made-up traffic between the realms (time, source and
  destination with a port, protocol, length, flags);
- CLOCK: the time in dot-matrix digits with a blinking colon, the date and
  how long the console has been sealed;
- INTERCEPT: the message of the day, a quote from the `quotes`
  collections with its source on the frame;
- SIGNAL: a calm carrier wave, or while pause music plays a spectrum
  analyser that brightens on the beat, and `NOW PLAYING  ARTIST - TITLE`
  (only the artist and the title);
- AUTHENTICATION: `ENTER PASSPHRASE:` with a block cursor, the failed
  attempts, and the line under it.

The top line names the console, the link, the date and the time; the
bottom line shows ICE ACTIVE, the keyboard layout (when more than one is
configured), Caps Lock, the link, the time sealed, and TX and RX lights
(TX after a key, RX for a packet or the beat).

Everything on the screen is made up: the names are Norse, there are no
addresses, no places and no real hosts, and no user or host name is shown.
The password entry honours `prompt_echo`. A failed attempt flashes
`ACCESS DENIED` in big letters in the warning colour, with a short glitch
(rows slip, noise blocks), and says `ACCESS DENIED: INVALID PASSPHRASE`
under the prompt; PAM's own message (a faillock lockout),
`VERIFYING PASSPHRASE...`, `CAPS LOCK IS ON` and the failed attempts show
there too. Typing skips the boot. A new quote comes every five minutes,
unless someone typed in the last minute.

All colours come from the active NIRUX theme, as in `bbs`: the console is
drawn in the accent in three shades, so a green theme gives green phosphor,
niru-satie sepia, niru-nord ice and niru-noir grey; the addresses and labels
use the accent's cool neighbour and ACCESS DENIED the warning colour. At
twice the size and more, every second screen line is a little darker, like
a CRT's scanlines. With `[motion] reduced = true` in the NIRUX appearance
contract the console shows at once and keeps still: no boot, no glitch, no
scanlines, and only the clock changes. The layout has no sound of its own:
the pause music plays as usual (by default only for a manual lock).

Only what changes is drawn: the cells that differ, the pixel panes when
their picture changes, and only those parts of the screen are sent. At
rest it wakes four times a second. In Xvfb at 1920x1080 the lock used about
1 % of one core while booting, 0.25 to 0.45 % at rest (about 0.3 % over a
minute), nothing with reduced motion, and about 10 MB of memory. With the
display off nothing is drawn. The text screen is shown at the largest whole
scale that fits each monitor (twice at 1920x1080), on every monitor.

### The hifi layout

![The hifi layout](docs/screenshots/hifi.png)

`layout = "hifi"` is a 1970s hi-fi rack in the theme's colours, an
original design with no real brand: a stereo amplifier with two backlit VU
meters, PEAK lamps, a POWER lamp and two knobs, and under it a cassette
deck with a tape counter, a PLAY lamp and piano keys.

The needles follow the left and right channel of what plays. The levels
come from NIRUAUVI's shared service (`niruauvi`, the same one the spectrum
uses), placed on the audio's own time line and sampled on an even 60 fps
clock. Each needle moves like a real VU meter: it takes about 300 ms to
reach a new level, overshoots by about 1 %, and rests on its pin at the
left. 0 VU is -14 dBFS RMS; the PEAK lamp lights for a peak above -2 dBFS,
holds briefly and fades. While music plays the PLAY key is down, its lamp
is lit and the reels turn at a constant tape speed (the full reel slower);
the counter counts. The cassette label shows the pause music's tune when
the lock plays one.

In silence nothing moves and nothing is drawn: the needles rest, the reels
stop, and the lock waits without waking until sound returns. Without
NIRUAUVI (not installed, or `spectrum_source = "cava"`) the needles stay on
their pins: CAVA's spectrum is mono and is never shown as two channels. The
reels still follow the audio detector. A failed attempt lights the PEAK
lamps and the POWER lamp in the warning colour. `[motion] reduced` and the
battery saver keep the rack still.

Only the parts that move are drawn again: a thin strip along each needle,
the lamps, the reels and the counter. In Xvfb at 1920x1080 the lock used
no CPU at all in silence and about 10 % of one core while music played
(needles at 60 fps), with frames 16.67 ms apart (5th to 95th percentile
16.63 to 16.70 ms).

### The board layout

![The board layout](docs/screenshots/board.png)

`layout = "board"` is a mechanical split-flap departure board: eight rows
of 32 flaps in a dark housing. The rows:

- NIRUX, the date (`THU 10 DEC`, `TOR 10 DEC` in Swedish) and the clock;
- AWAY SINCE: the time the lock started;
- NOW PLAYING: `MUSIC PLAYING` while music plays (the lock's own pause
  music or anything else), `-` otherwise;
- NEXT: the next timed event from the calendars NIRUBAR shows
  (`~/.config/nirubar/calendars.toml`), as `MEETING 14:00`, or
  `MEETING TUE 09:00` on another day, from NIRUBAR's cache (the lock never
  fetches a calendar or reads its address); `-` without one;
- a quote from your collections, with its source, changed every three
  minutes.

When a row changes, its flaps fall letter by letter in a short cascade
from the left, each passing a few characters of its drum before it stops
on the new one, with a soft shading as a flap turns. The labels follow the
locale: Swedish (`BORTA SEDAN`, `SPELAS NU`, `NÄSTA`, `MÖTE 14:00`, `MUSIK
SPELAS`) when `LC_ALL`, `LC_MESSAGES` or `LANG` starts with `sv`, English
otherwise.

Privacy: by default the board shows only times and generic words, never a
meeting's title or a track's name. `[board] show_details = true` shows
them (the next event's title, the tune, or the track an MPRIS player
reports). `[board] flap_sound = true` lets the flaps rattle quietly when a
row changes (off by default; only while the display is on).

At rest the board costs nothing; the flaps are drawn at 60 fps only while
they fall, and only the flaps that fall. A failed attempt turns the top
row's letters to the warning colour. `[motion] reduced` and the battery
saver set the flaps at once.

### The noir layout

![The noir layout](docs/screenshots/noir.png)

`layout = "noir"` is a 1940s film noir frame in black and white, in the old
Academy ratio: a dark office at night. Rain runs down the window: drops
stick, slip and run, leaving wet trails, while the city glows blurred
behind the glass and a hotel sign buzzes. Half-closed venetian blinds throw
their stripes on the wall, and every 46 seconds or so a passing car's
lights sweep slowly across the room. A quote is typed out on the wall key
by key, with a typewriter's uneven rhythm and ink, held for a while, faded
and followed by the next. A hat and a glass rest on the desk. The picture
has film grain, a faint flicker, the odd speck of dust and a soft
vignette; the theme only warms or cools its white. A failed attempt is a
flash of lightning. The clock, prompt and away time sit below the frame.

The room is silent. With `[noir] rain_sound = true` a quiet rain loop
(synthesised, about -30 dBFS) plays while locked instead of the pause music,
under the same rules: only for the lock reasons in `[pause_music] on` (by
default a manual lock), it stops on unlock, when the display goes off and
before suspend, and it never plays SID tunes.

The film runs at 24 frames a second while the display is on: the grain
changes every other frame and then the whole picture is drawn, in between
only what moves (the glass, the text being typed, the passing light). In
Xvfb at 1920x1080 that was about 7 to 18 % of one core. `[motion] reduced`
and the battery saver show one still frame with the whole quote.

### The haxxrain layout

![The haxxrain layout](docs/screenshots/haxxrain.png)

`layout = "haxxrain"` ("NIRUX haxxrain") is a digital rain made NIRUX's
own. Every column rains bits, 0 and 1 in the suite's monospace (Nirufont
Mono when installed), and the bits are real ASCII: each drop spells one of
"NIRUX", "A MINIMAL X11 DESKTOP" and the time away from the keyboard
("AFK 17 MIN", from one hour "AFK 1 H 05 MIN") from the top down, eight bits a character, the next drop the next text. Columns
differ in speed, length and brightness (dim ones read as further back). A
drop's head is nearly white and its tail fades through the theme's accent
to a dark ground: a green theme rains green, Nord ice blue, Niru Noir the
NIRUX amber.

Now and then one band of the rain locks: the rain there dims, the bits
resolve into one of the three texts in the NIRUX 8x8 retro font, it glides
slowly sideways for about nine seconds and dissolves back into bits. One
text at a time. The clock is not one of the texts, since the prompt shows
it. The host name is never shown: `show_hostname` is accepted and ignored
by this layout.

The time away counts from the last real input before the lock, not from
when the lock started: after the idle chain it reads at least the
screensaver's time plus the time to the lock (NIRUIDLE hands the moment of
the last input over in `NIRU_LAST_INPUT`); after a manual lock it starts at
0 from the lock key. The wall clock counts, so a laptop's sleep is time
away too.

In the middle stands the chrome NIRUX logo of NIRULOGIN's `chrome` look
(NIRUKIT's `chrome` module): it forms out of the rain when the screen
locks, and a glint sweeps across it every twenty seconds. Under it, in the
same retro font, the tagline, the clock, the date, the password field with
the keyboard layout and a block cursor, and the status lines (a wrong
password, PAM's message, the failed attempts, Caps Lock); the rain is
dimmed behind them. The other monitors show the rain and the logo.

The layout makes no sound at all: no pause music, no typing click and no
lock, unlock or failure sound. It draws 15 frames a second while the
display is on, and only the cells whose bit, shade or overlay changed;
nothing with the display off. `[motion] reduced` and the battery saver show
a still rain; only the prompt and the clock change. The same scene is
NIRUSCREENSAVER's `haxxrain` scene.

Each frame is drawn one frame ahead, for its own deadline, and sent to the
X server through MIT-SHM (shared memory) when the server has it; at the
deadline only the copy to the screen is left. So the rain keeps its even
15 frames a second on a slow CPU too, a laptop on battery in its power
saver for one, without dropping frames or drawing less. A remote display
or a server without MIT-SHM gets the same pixels over the X socket.

`layout = "haxxrain-calm"` ("NIRUX haxxrain calm") is the same rain and
logo without the bands of text: nothing glides by. The prompt's monitor
shows the tagline, the clock, the date and the password field under the
logo as in `haxxrain`; the other monitors show the clock under the logo,
forming and dissolving with it. Silent, 15 frames a second, the same
theme colours.

### The afkclock layout

![The afkclock layout](docs/screenshots/afkclock.png)

`layout = "afkclock"` ("NIRUX afkclock") is a big segment clock, HH:MM
about two thirds of the screen wide, in the dim glow of an old phosphor
display: scanlines, the unlit segments faintly behind the lit ones, a
soft glow, and the colon blinking once a second. Under it stands the time
away from the keyboard, `AFK 00:42` (hours and minutes since the last
input before the lock, as `haxxrain` counts it), and under that the chrome
NIRUX logo and the prompt as in `haxxrain-calm` (tagline, date, password
field; the big clock stands for the small one). The other monitors show
the logo above the clock.

```toml
layout = "afkclock"

[afkclock]
style = "vfd"   # vfd (cyan green, default), amber, flip or accent
afk = true      # false hides the time away
```

`flip` puts each digit on a split-flap card; when the minute changes, the
cards that change turn over in about 0.4 seconds (30 frames a second,
drawn ahead through MIT-SHM). `accent` takes the theme's accent colour.

Only what changes is drawn: the background, the faint segments and the
logo once; then the colon's two dots twice a second, the digits and the
time away once a minute. With reduced motion (or the battery saver) the
colon stays lit and the cards change without turning: one change a
minute. The clock moves a few pixels every ten minutes against burn-in.
Silent: no pause music, no typing click, no lock or unlock sound.
The scene itself is `src/afkclock.rs`, shared verbatim with
NIRUSCREENSAVER's `afkclock` scene (`tests/twin-drift.sh`).

### The ready layout

![The ready layout](docs/screenshots/ready.png)

`layout = "ready"` ("NIRUX ready") is an original 8-bit home computer
start screen: a wide border in the theme's accent around a 40 by 25 text
screen in the theme's dark background, the NIRUX logo in quarter blocks,
the banner `**** NIRUX BASIC V0.15 ****` (the installed NIRUX version),
`64K RAM SYSTEM  38911 BYTES FREE` and `READY.`. Then a small program runs:
`PRINT TI$:PRINT AFK$` prints the time (every second) and the time away
(`AFK 00:42`), and the lock asks as BASIC would:

```text
LOGIN NIRU
PASSWORD? ********
```

with a blinking block cursor. A wrong password prints `?SYNTAX ERROR` and
`READY.`; Caps Lock and other notes print as BASIC errors
(`?CAPS LOCK IS ON`), the keyboard layout stands at the end of the LOGIN
line when there are several. The other monitors show the same screen with
the cursor after `READY.`. The font is NIRUX's own 8x8 pixel font and the
texts are NIRUX's: nothing is taken from an old machine.

```toml
layout = "ready"

[ready]
palette = "theme"     # theme (default), classic, amber, green or mono
border = "wide"       # off, narrow or wide (default)
crt = "subtle"        # off, subtle (default) or strong
logo = true           # the NIRUX logo in block graphics
afk = true            # the time away under the time
banner = ""           # empty: **** NIRUX BASIC V0.15 ****; at most 38 characters
real_figures = false  # true: this machine's memory and uptime
```

`theme` follows the NIRUX theme (a light theme gets a deep shade of its
accent as the screen). `crt` gives a slight barrel curvature, scanlines
and a vignette inside the tube's dark bezel; `off` draws sharp square
pixels. Only what changes is drawn: the screen is kept as text cells and
only the cells that differ reach the screen, through the CRT only for
those rectangles. The time and the cursor change on the second and the
half second, so the lock wakes twice a second (about 0.1 % of a core at
1920x1200 under a 25 % CPU quota). The screen moves by one font pixel
every ten minutes against burn-in. Silent. The scene is NIRUKIT's
(`nirukit::retro::ready`), shared with NIRUSCREENSAVER's `ready` scene,
so the screensaver turns into the lock without a jump.

Try it without locking: `nirulock --preview` (or the Preview row in
NIRUSETTINGS' Lock screen section).

### Music or quotes

`visual` decides what the `cava` and `ascii-cava` layouts show where the
spectrum is drawn (in `demo`, `auto` means quotes in the scroller and the
beat flash while music plays, in `attract` and `satie` only the beat flash, in `jussi` the magic eye on the beat, in `bbs` the message of the day and the RD light on the beat, in `hacker` the message of the day and the analyser; `quotes` keeps the quotes and no flash,
`music` or `cava` the flash without quotes, `none` neither):

| Value | Shows |
|---|---|
| `auto` | Default. The CAVA spectrum only while music or radio plays, otherwise a quote in `cava` and nothing in `ascii-cava` |
| `music` | The spectrum while music plays, otherwise nothing |
| `cava` | The spectrum alone (CAVA runs whenever the display is on) |
| `quotes` | Quotes alone; CAVA never starts |
| `none` | Nothing; `visualizer = false` without `visual` also means `none` |

A quote changes every minute with a soft fade. The quotes are plain text files
in `~/.config/niru/quotes/`, shared with NIRUSCREENSAVER; see
[docs/QUOTES.md](docs/QUOTES.md) for the format, how to add your own and the
sources of the built-in collections. How the spectrum and music detection
work is described in [docs/BEHAVIOUR.md](docs/BEHAVIOUR.md).

### Pause music

The lock plays music while it is shown. This is on by default since 0.30.0,
but only for the lock reasons in `on` (default `["manual"]`: only when you
lock by hand; see [Usage](#usage)). An automatic lock (idle, before suspend,
a script or SSH) stays quiet, so a laptop that locks itself during a meeting
plays nothing, and a rollout that locks several machines at once does not
start music on all of them. To play for automatic locks too, list their
reasons, for example `on = ["manual", "idle"]`; `enabled = false` turns the
music off. It waits 2 seconds after locking (up to 5 while an idle
stream is present) and starts only if no other audio played in that time and
the folder holds a tune it can play.

The folder is `~/.local/share/nirux/music` by default, where NIRUX installs
its own music: eleven original SID-style chiptunes and arrangements of
Satie's Gymnopédie No. 1 and Adam's O helga natt (`nirux-1-ginnungagap.ogg`
to `nirux-13-ohelganatt.ogg`). It may hold Commodore 64 `.sid` tunes, played by
`sidplayfp`, and audio files (`.ogg`, `.oga`, `.opus`, `.flac`, `.wav`), played
by the first of `pw-play`, `ffplay` and `mpv` that is installed, in any mix. To
play your own SID collection instead, set `folder = "~/Music/SID"`; a whole
HVSC (about 60 000 tunes) is fine. The tunes play shuffled by default
(`shuffle = true`): a random first tune, then every tune once in a random
order before any plays again, never the same tune twice in a row, looping.
`shuffle = false` plays them in natural order (`1-`, `2-`, `10-`) instead.
The folder is listed, never read, while it is scanned (a tune is read just
before it plays), in the background and for 1.5 seconds at most, so even a
large collection on a slow disk never delays the lock. A SID tune plays its
default subtune. An audio file plays to its
end (30 minutes at most). A SID tune plays for its length from the HVSC
`Songlengths.md5` when that file is in the folder (or its `DOCUMENTS`
directory), otherwise for `track_seconds`. A tune whose player is missing is
skipped. While the spectrum is shown it visualises the tune.

A subtle line under the clock or panel names the tune, followed by `Esc stops
the music`: for a SID tune the title, author and year from its PSID/RSID
header, for NIRUX's music the title and its number (`♪ Ginnungagap  ·  NIRUX
1`), for any other audio file its file name.

The music stops, and stays stopped for the rest of the lock, on unlock, on
Esc, before suspend and (unless `stop_on_display_off = false`) when the display
goes off. The player is an ordinary child process in its own session (no
controlling terminal) with no input; nothing typed on the lock screen reaches
it, and the lock never waits for it. It cannot unlock anything: authentication
is untouched. Without tunes or a player for them the lock logs one line and
stays silent. Details are in
[docs/BEHAVIOUR.md](docs/BEHAVIOUR.md#pause-music-pause_music).

## Configuration

Settings live in `~/.config/niruui/lock.toml` (XDG respected); see
[config.example.toml](config.example.toml).

```toml
layout = "haxxrain-calm"   # haxxrain-calm (default), ascii-cava, ascii, demo, attract, satie, jussi, bbs, hacker, hifi, board, noir, haxxrain, afkclock, ready, cava, minimal, terminal, runic, corner
visualizer = true
visual = "auto"            # auto, music, cava, quotes, none
quotes = ["*"]             # collections by name; * and ? patterns
prompt_echo = "count"      # count: one * per character (at most 32 shown); pulse: hide the length
show_hostname = false      # true: show the machine name under the clock
battery_saver = false      # true: a still, simpler lock screen on battery
font_size = 22.0
# font_path = "/path/to/font.ttf"
# rune_font_path = "/path/to/runic.ttf"
quote_runes = true         # runic layout: a Hávamál stanza in runes over its Latin text

[pause_music]              # on by default, for manual locks only
enabled = true
folder = "~/.local/share/nirux/music"  # NIRUX's music; or "~/Music/SID". .sid, .ogg, .opus, .flac, .wav
shuffle = true             # false: natural order
track_seconds = 180        # per SID tune without Songlengths.md5 (5 to 3600)
stop_on_display_off = true
on = ["manual"]            # lock reasons that play: manual, idle, suspend, script, session, unspecified

[board]                    # the board layout
show_details = false       # true: meeting titles and track names; false: times and generic words only
flap_sound = false         # true: the flaps rattle quietly when a row changes

[noir]                     # the noir layout
rain_sound = false         # true: a quiet rain loop while locked (pause music rules, never SID)

[palette]                  # optional overrides; normally the NIRUX theme decides
background = "000000"
foreground = "e5e5e5"
```

The NIRUX theme controls colours; the layout only controls composition. The
background stays opaque.

`nirulock --config` checks the file: it prints the effective settings, lists
unknown keys as ignored, and when a key has a value that cannot be used it
names the key, the value and what is allowed on stderr and exits 1, for
example `layout = "amiga": must be ascii-cava, ascii, ...`. A lock started
with such a file still locks: each bad key uses its default, the other keys
apply, and the same message goes to stderr. A file that cannot be read or
is not valid TOML locks with all defaults.

On a HiDPI screen the text sizes grow with the suite's scale: `NIRU_UI_SCALE`
(0.75 to 2.5, `1` turns it off), else `ui_scale` at the top of
`~/.config/niruwm/appearance.toml` (a number, or `"auto"` for the monitor's
physical size), else `Xft.dpi` / 96.

## Files and paths

| Path | Purpose |
|---|---|
| `~/.config/niruui/lock.toml` | Lock settings |
| `~/.config/niru/quotes/*.txt` | Quote collections (shared with NIRUSCREENSAVER) |
| `~/.local/share/nirux/music/` | The default `[pause_music]` folder: NIRUX's own music, installed by NIRUX |
| `~/Music/SID/` | A common place for your own SID tunes (`folder = "~/Music/SID"`), optionally with `Songlengths.md5` |
| `/etc/pam.d/nirulock` | PAM service |
| `~/.local/state/nirulock/trace.log` | Diagnostics; never passwords, keycodes or modifiers |
| `~/.local/bin/nirulock` | Program |

## Troubleshooting

- **The right password is rejected.** Check the layout shown next to the
  prompt and the Caps Lock indicator. A PAM lockout message is shown under
  the prompt.
- **The lock refuses to start.** Check `/etc/pam.d/nirulock` exists
  (`./install.sh --check`) and read `~/.local/state/nirulock/trace.log`.
- **No spectrum.** CAVA is not installed, `visual` is `quotes` or `none`, or
  (with `auto`) nothing is playing loud enough.
- **No pause music.** Check `enabled = true`, that the folder has tunes
  (NIRUX installs its music in `~/.local/share/nirux/music`) and that their
  player is installed (`pw-play`, `ffplay` or `mpv` for audio files,
  `sidplayfp` for `.sid`); the lock's output and `trace.log` say why it did
  not start (for example "other audio is playing").
- **Suspend does not happen after `Super+Shift+Escape`.** Suspend waits for
  `_NIRU_LOCK_READY`; if the lock could not grab the keyboard, it is refused.
- **Security note.** X11 cannot isolate a lock screen from hostile clients on
  the same display server. Input methods (IBus, Fcitx) are not used while
  locked.

## Uninstall

With NIRUX, use `nirux uninstall`. A standalone install is removed with:

```sh
./install.sh --uninstall
```

## Building from source

```sh
cargo build --release --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
sh tests/installer.sh
sh tests/resource-check.sh target/release/nirulock
```

`NIRU_CAVA_TRACE=/path/to/file` appends one line per spectrum frame (the
milliseconds since start, `L`ive, `S`ilent or display `O`ff, the sequence
number of the CAVA or NIRUAUVI frame shown, how many milliseconds ago it
arrived, and the 48 bar heights) for measuring motion and frame pacing: with
CAVA a repeated or jumping sequence number is a repeated or skipped frame.
The first line, `# monotonic_ns N`, is the CLOCK_MONOTONIC time of the
trace's zero, to line the trace up with a test signal. It records nothing
else. Measure the motion, not only the pacing: the mean second difference of
the bar heights from frame to frame (jerk) showed what even frame intervals
and a low latency did not.

`tests/compose-unlock.sh` types a password with dead keys and keypad digits in
its own Xvfb; run it as a disposable test account whose password is the
fixture described in the script.

## Status, disclaimer and how it's made

**Status: beta.** NIRULOCK locks all my machines every day; it is
security-sensitive software written for my own use, so read the code and
keep another way to log in while you try it.

NIRUX and every niru* project are made by me, Nicklas Rudolfsson
([@nirucon](https://github.com/nirucon)), for me. They are tailored to my own
needs, preferences and workflows, on my own machines. If they fit yours too,
that's a nice bonus.

- **Free and open source.** Anyone is free to use, study, change and share
  it under the [MIT License](LICENSE).
- **No guarantees.** There is no warranty of any kind. Use it at your own
  risk, read what you install and keep backups of anything that matters.
- **How it's made.** Some of these projects I built from scratch by hand. In
  more recent releases I have used Claude, Anthropic's AI, to do much of the
  heavy lifting under my direction: I decide what to build and how it should
  behave, and I test it on my own machines. It saves me a lot of time, and
  the result is quite OK.
- **Alpha, beta, dev, and maybe forever.** Most things here are alpha, beta
  or dev, and may stay that way. Maybe one day there will be a real stable
  release, but given how fast development moves, and how I am as a person,
  maybe never :)

| Label | Meaning |
|---|---|
| dev | Under active construction; may not build, install or work yet. |
| alpha | Works on my machines, but incomplete or rough; expect breaking changes. |
| beta | In daily use on my machines and mostly complete; rough edges remain. |

## License

MIT License, see [LICENSE](LICENSE). Copyright (c) 2026 Nicklas Rudolfsson.
