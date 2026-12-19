//! Nirulock: the Niru Noir lock screen.
//!
//! Shows the same clock (and optional hostname) as NIRUSCREENSAVER, plus how long the
//! machine has been away and a prompt. The screen stays covered until the
//! password is accepted by PAM.
//!
//! Security properties, in order of importance:
//!   1. An opaque override-redirect surface follows root geometry, with stacking
//!      repairs for ordinary session windows. The prompt follows one output.
//!   2. Every key press and button press on the screen is grabbed, so focus
//!      cannot be moved to another window by clicking.
//!   3. PAM decides; a missing PAM, a failed conversation or an unexpected
//!      prompt all fail closed.
// The rust-version rose from 1.75 to 1.85 with NIRUKIT, which turns on
// lints for newer syntax (`c"..."` literals, `Option::is_none_or`). The
// lock's code, the PAM conversation above all, stays as it was reviewed.
#![allow(clippy::manual_c_str_literals, clippy::unnecessary_map_or)]

mod afkclock;
mod arcade;
mod ascii;
mod attract;
mod bbs;
mod chunky;
mod config;
mod core;
mod demo;
mod display;
mod grabs;
mod hacker;
mod haxxrain;
mod jussi;
mod keyboard;
mod layout;
mod modem;
mod pam;
mod runes;
mod satie;
mod secret;
mod sound;
mod vintage;
// The SID, CAVA, quote and text parts NIRUSCREENSAVER shares, and the 8x8
// pixel font, come from NIRUKIT (feature `retro`).
use nirukit::icons as nf;
use nirukit::pixfont;
use nirukit::retro::{audio, cava, music, palette, quotes, reason, visual};

#[derive(Debug)]
pub struct Error(String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! from_display {
    ($($t:ty),*) => {$(
        impl From<$t> for Error {
            fn from(e: $t) -> Self { Error(e.to_string()) }
        }
    )*};
}
from_display!(
    String,
    std::io::Error,
    x11rb::errors::ConnectError,
    x11rb::errors::ConnectionError,
    x11rb::errors::ReplyOrIdError,
    x11rb::errors::ReplyError,
    Box<dyn std::error::Error + Send + Sync>
);

impl From<nirukit::retro::Error> for Error {
    fn from(e: nirukit::retro::Error) -> Self {
        Error(e.0)
    }
}

impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error(s.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

use chrono::Local;
use std::{
    io::Write,
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::mpsc,
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{randr::ConnectionExt as _, xproto::*, Event},
    wrapper::ConnectionExt as _,
};

/// How long a failure is shown in the warning colour.
const WRONG_FEEDBACK: Duration = Duration::from_secs(2);

/// "1 failed attempt", "2 failed attempts".
fn failed_text(n: u32) -> String {
    if n == 1 {
        "1 failed attempt".to_string()
    } else {
        format!("{n} failed attempts")
    }
}

/// Width of the `pulse` echo.
const PULSE_CELLS: usize = 8;
/// The most stars the `count` echo shows.
const ENTRY_MAX_STARS: usize = 32;
/// The runic layout's ornament.
const RUNES: &str = "ᚠ  ᚢ  ᚦ  ᚨ  ᚱ  ᚲ  ᚷ  ᚹ";

/// The entry as shown on the prompt line.
///
/// `count` shows one `*` per character. `pulse` shows a fixed row of eight
/// cells with one lit `*` that moves to a different cell on every key, so
/// neither the width nor the position reveals the length; only an empty
/// entry is distinguishable (no row at all).
fn echo(mode: config::Echo, chars: usize, pulse: usize) -> String {
    match mode {
        config::Echo::Count => "*".repeat(chars),
        config::Echo::Pulse if chars == 0 => String::new(),
        config::Echo::Pulse => (0..PULSE_CELLS)
            .map(|cell| {
                if cell == pulse % PULSE_CELLS {
                    '*'
                } else {
                    '.'
                }
            })
            .collect(),
    }
}

/// A different, random cell. xorshift64: not cryptographic, only
/// unpredictable enough to look at.
fn next_pulse(pulse: usize, rng: &mut u64) -> usize {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 7;
    *rng ^= *rng << 17;
    let step = 1 + (*rng % (PULSE_CELLS as u64 - 1)) as usize;
    (pulse + step) % PULSE_CELLS
}

fn seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    (nanos ^ (u64::from(std::process::id()) << 32)) | 1
}

/// Text shown while a password is being checked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Prompt,
    Checking,
    Wrong,
}

struct Authentication {
    result: mpsc::Receiver<std::result::Result<pam::Outcome, String>>,
    wake: UnixStream,
    worker: std::thread::JoinHandle<()>,
}

impl Authentication {
    /// The password moves into the worker in its zeroizing buffer and is
    /// wiped when the worker drops it.
    fn start(user: String, password: zeroize::Zeroizing<String>) -> Result<Self> {
        let (wake, mut notify) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        notify.set_nonblocking(true)?;
        let (send, result) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("nirulock-auth".into())
            .spawn(move || {
                let outcome = pam::authenticate(&user, &password);
                drop(password);
                let _ = send.send(outcome);
                let _ = notify.write_all(&[1]);
            })?;
        Ok(Self {
            result,
            wake,
            worker,
        })
    }
}

struct Lock {
    surface: core::Surface,
    /// The NIRUX registry atoms (lock readiness, WM and launcher messages),
    /// interned once.
    atoms: nirux_ipc::Atoms,
    cfg: config::Config,
    renderer: core::TextRenderer,
    clock_renderer: core::TextRenderer,
    rune_renderer: Option<core::TextRenderer>,
    /// The `runic` layout's Hávamál stanza (`quote_runes`).
    carving: Option<runes::Carving>,
    /// The `cava` layout's panel: the spectrum or a quote.
    visual: Option<visual::Visual>,
    /// Display power, followed only while the panel or the music needs it.
    power: Option<cava::DisplayPower>,
    /// `[pause_music]`, when enabled.
    music: Option<music::Music>,
    /// Why this lock was started (`--reason`, `NIRULOCK_REASON`).
    reason: reason::Reason,
    /// The music's own audio detector when the panel has none; dropped once
    /// the start is decided.
    music_audio: Option<audio::Audio>,
    /// The info line of the tune that plays.
    music_info: Option<String>,
    /// The tune that plays as "Artist - Title", for the demo scroller.
    music_tune: Option<String>,
    info_renderer: core::TextRenderer,
    /// The note for the info line from another font, when the theme font
    /// has none.
    note_renderer: Option<core::TextRenderer>,
    state: State,
    input: zeroize::Zeroizing<String>,
    /// Typewriter clicks for keys that change the entry.
    typing: sound::Typing,
    started: Instant,
    message: String,
    wm_notified: bool,
    authentication: Option<Authentication>,
    wrong_until: Option<Instant>,
    prompt_output: Option<u32>,
    prompt_area: display::Area,
    /// Every active output, for the `ascii` layout's banner on each screen.
    outputs: Vec<display::Area>,
    /// The `ascii` layouts' banners, typing and cursor.
    ascii: ascii::State,
    /// The `demo` layout's scene.
    demo: demo::State,
    attract: attract::State,
    satie: satie::State,
    jussi: jussi::State,
    bbs: bbs::State,
    hacker: hacker::State,
    /// The `haxxrain` layout.
    haxxrain: haxxrain::State,
    /// The `hifi`, `board` and `noir` layouts.
    vintage: vintage::State,
    /// One of their helpers wrote to its wake-up socket.
    vintage_woke: bool,
    spectrum_rect: Option<(i16, i16, u16, u16)>,
    ready: bool,
    caps: bool,
    keyboard: keyboard::Keyboard,
    user: String,
    /// What PAM said during the last failed attempt (sanitized, never logged).
    pam_message: Option<String>,
    /// Failed attempts since locking.
    failed: u32,
    /// The `pulse` echo's lit cell and its random state.
    pulse: usize,
    rng: u64,
    /// `nirulock --preview`: an ordinary window that shows the layout and
    /// never locks anything. Set only by [`Lock::preview`].
    preview: bool,
    /// The preview was closed (Escape, a click, the window manager).
    quit: bool,
}

impl Drop for Lock {
    fn drop(&mut self) {
        if self.wm_notified {
            let _ = self.tell_wm_locked(false);
        }
        if self.ready {
            let _ = self.publish_ready(false);
        }
    }
}

impl Lock {
    fn new(reason: reason::Reason) -> Result<Self> {
        Self::make(reason, None)
    }

    /// `nirulock --preview`: the layout of `cfg` in an ordinary window. No
    /// grab, no PAM, no lock marker or WM notice, no sound, no pause music,
    /// no display power: it locks nothing and unlocks nothing.
    fn preview(cfg: config::Config) -> Result<Self> {
        Self::make(reason::Reason::Unspecified, Some(cfg))
    }

    /// A real lock (`preview` is `None`) or the preview of a given config.
    fn make(reason: reason::Reason, preview: Option<config::Config>) -> Result<Self> {
        let is_preview = preview.is_some();
        // Resolve the account before anything is grabbed or shown: a lock
        // that cannot name its owner must not start at all.
        let user = pam::current_user().map_err(|e| format!("refusing to lock: {e}"))?;
        let mut cfg = match preview {
            Some(cfg) => cfg.for_preview(),
            None => config::Config::load()?,
        };
        nirukit::retro::cava::set_source(cfg.spectrum_source);
        nirukit::retro::cava::set_smoothing(cfg.spectrum_smoothing);
        let surface = if is_preview {
            core::Surface::window("NIRULOCK preview", "nirulock-preview", 1280, 800)?
        } else {
            core::Surface::new("NIRULOCK")?
        };
        // HiDPI: NIRU_UI_SCALE, ui_scale or Xft.dpi, as every NIRUKIT app.
        cfg = cfg.scaled(nirukit::look::detect_scale(&surface.c, surface.screen_num));
        let atoms = nirux_ipc::Atoms::new(&surface.c)?;
        // On battery only with `battery_saver = true`; by default the
        // chosen look runs on battery as on the charger.
        if cfg.battery_saver && core::frugal(&surface.c, surface.screen_num) {
            cfg.make_frugal();
        }
        let font = core::find_font(cfg.font_path.as_deref());
        if font.is_empty() {
            return Err("no monospace font found; set font_path in the config".into());
        }
        let setup = surface.c.setup().clone();
        let renderer = core::TextRenderer::new(&font, cfg.font_size, &setup)?;
        let clock_renderer = renderer.at_size((cfg.font_size * 2.4).max(cfg.font_size + 8.0));
        // Nirufont Sans for the `cava` layout's quotes and the runic
        // stanzas' Latin lines. Without Nirufont, or with a `font_path` the
        // user chose, they stay in the theme font as before.
        let wants_sans = cfg.font_path.is_none()
            && match cfg.layout {
                config::Layout::Cava => cfg.panel_mode() != visual::Mode::None,
                config::Layout::Runic => cfg.quote_runes,
                _ => false,
            };
        let sans = wants_sans
            .then(core::find_sans_font)
            .flatten()
            .and_then(|font| core::TextRenderer::new(&font, cfg.font_size, &setup).ok())
            .filter(|sans| "ÅÄÖåäöAz".chars().all(|c| sans.has_glyph(c)));
        // No file or sound-server I/O here: the quote collections and the audio
        // detector are read on their own threads.
        let visual =
            (cfg.layout.has_panel() && cfg.panel_mode() != visual::Mode::None).then(|| {
                visual::Visual::new(
                    cfg.panel_mode(),
                    true,
                    sans.as_ref()
                        .filter(|_| cfg.layout == config::Layout::Cava)
                        .unwrap_or(&renderer),
                    cfg.font_size,
                    "nirulock",
                    &cfg.quotes,
                )
            });
        // The music thread scans the folder and looks for sidplayfp itself;
        // nothing here waits for it. Only the lock reasons in
        // `pause_music.on` (by default a manual lock) start it at all.
        let music = if is_preview {
            // The preview is silent.
            None
        } else if cfg.layout.is_haxxrain() {
            // NIRUX haxxrain is silent: no pause music, no sound at all.
            None
        } else if cfg.layout == config::Layout::Noir {
            // The noir room has no pause music: only its rain, when
            // `[noir] rain_sound = true`, for the reasons in `pause_music.on`.
            let settings = music::Settings {
                enabled: true,
                ..cfg.pause_music.clone()
            };
            (cfg.noir.rain_sound && settings.plays_for(reason))
                .then(vintage::rain_file)
                .flatten()
                .and_then(|rain| music::Music::start(&settings, Some(rain), None))
        } else {
            cfg.pause_music
                .plays_for(reason)
                .then(|| {
                    music::Music::start(
                        &cfg.pause_music,
                        layout_tune(cfg.layout),
                        (cfg.layout == config::Layout::Bbs)
                            .then_some(modem::wav as fn() -> Vec<u8>),
                    )
                })
                .flatten()
        };
        let music_audio = (music.is_some() && visual.as_ref().and_then(|v| v.audio()).is_none())
            .then(|| audio::Audio::start("nirulock", None));
        // The ascii layouts follow it too: the cursor does not blink for a
        // display that is off.
        let power = (!is_preview && (visual.is_some() || music.is_some() || cfg.layout.animates()))
            .then(|| cava::DisplayPower::new(&surface.c));
        let info_size = (cfg.font_size * 0.8).max(8.0);
        let info_renderer = renderer.at_size(info_size);
        let note_renderer = (music.is_some() && !info_renderer.has_glyph(NOTE))
            .then(core::find_note_font)
            .flatten()
            .and_then(|font| core::TextRenderer::new(&font, info_size, &setup).ok())
            .filter(|r| r.has_glyph(NOTE));
        let runic = cfg.layout == config::Layout::Runic;
        // The stanzas are carved only in Nirufont Elderfuthark Carved (and
        // only when it holds every rune the transliteration writes); else
        // their Latin text shows alone, in the larger size.
        let carving = (runic && cfg.quote_runes).then(|| {
            let carved = core::find_carved_font()
                .and_then(|font| core::TextRenderer::new(&font, cfg.font_size * 1.5, &setup).ok());
            let size = if carved.is_some() {
                info_size
            } else {
                cfg.font_size
            };
            let latin = sans.as_ref().unwrap_or(&renderer).at_size(size);
            runes::Carving::new(runes::Stanzas::new(&cfg.quotes), carved, latin)
        });
        let rune_renderer = (runic && carving.as_ref().is_none_or(|c| c.carved.is_none()))
            .then(|| core::find_rune_font(cfg.rune_font_path.as_deref()))
            .flatten()
            .map(|font| core::TextRenderer::new(&font, cfg.font_size * 2.0, &setup))
            .transpose()?
            // fc-match always names some font; one without the runes would
            // draw missing-glyph boxes, so the ornament is left out instead.
            .filter(|rune| {
                RUNES
                    .chars()
                    .filter(|c| *c != ' ')
                    .all(|c| rune.has_glyph(c))
            });
        let prompt_area = display::Area {
            x: 0,
            y: 0,
            width: surface.width,
            height: surface.height,
        };
        let caps = {
            let root = surface.c.setup().roots[surface.screen_num].root;
            surface
                .c
                .query_pointer(root)
                .ok()
                .and_then(|r| r.reply().ok())
                .map(|r| r.mask.contains(KeyButMask::LOCK))
                .unwrap_or(false)
        };
        let keyboard = keyboard::Keyboard::new(&surface.c);
        let mut lock = Self {
            surface,
            cfg,
            renderer,
            clock_renderer,
            rune_renderer,
            carving,
            visual,
            power,
            music,
            reason,
            music_audio,
            music_info: None,
            music_tune: None,
            info_renderer,
            note_renderer,
            state: State::Prompt,
            input: secret::new_entry(),
            typing: sound::Typing::default(),
            started: Instant::now(),
            message: String::new(),
            wm_notified: false,
            atoms,
            authentication: None,
            wrong_until: None,
            prompt_output: None,
            prompt_area,
            outputs: Vec::new(),
            ascii: ascii::State::default(),
            demo: demo::State::default(),
            attract: attract::State::default(),
            satie: satie::State::default(),
            jussi: jussi::State::default(),
            bbs: bbs::State::default(),
            hacker: hacker::State::default(),
            haxxrain: haxxrain::State::default(),
            vintage: vintage::State::default(),
            vintage_woke: false,
            spectrum_rect: None,
            ready: false,
            caps,
            keyboard,
            user,
            pam_message: None,
            failed: 0,
            pulse: 0,
            rng: seed(),
            preview: is_preview,
            quit: false,
        };
        if lock.preview {
            // Nothing of the lock below: no WM notice, no grabs, no
            // stacking, no readiness marker, no chime. The window is the
            // only output.
            lock.preview_area();
            lock.draw()?;
            return Ok(lock);
        }
        lock.trace("starting");
        lock.trace(&format!("reason: {}", lock.reason));
        if lock.cfg.pause_music.enabled && !lock.cfg.pause_music.plays_for(lock.reason) {
            lock.trace(&format!(
                "pause music not started: lock reason {}",
                lock.reason
            ));
        }
        lock.trace(&format!("keyboard: {}", lock.keyboard.backend()));
        if let Some(power) = lock.power.as_ref() {
            lock.trace(&format!("display power: {}", power.mode()));
            let on = power.on();
            if let Some(visual) = lock.visual.as_mut() {
                visual.set_display(on);
            }
        }
        // Ask the WM and suite overlays to yield their active grabs before the
        // lock takes over. The WM can release its own drag/keyboard grabs; the
        // launcher must close itself because its input grab belongs to another
        // X client and cannot be released by the locker.
        lock.tell_wm_locked(true)?;
        lock.wm_notified = true;
        lock.release_overlays()?;
        // Both grabs, with up to five seconds of patience: an application
        // with an open menu holds the pointer and keyboard, and is asked to
        // let go (see grabs.rs). A lock that cannot take them fails loudly.
        lock.grab_all()?;
        lock.watch_stacking()?;
        lock.keep_on_top()?;
        lock.update_prompt_area();
        lock.draw()?;
        // Readiness is an explicit property, not a guess from a child pid.
        // `niructl` uses it before suspending or reporting a lock as active.
        lock.publish_ready(true)?;
        lock.ready = true;
        // The NIRUX lock chime (off unless enabled in sounds.toml). NIRUX
        // haxxrain makes no sound at all.
        if !lock.silent() {
            sound::play("lock");
        }
        Ok(lock)
    }

    /// Publish or clear the lock-ready marker on the root window.
    ///
    /// The value is the lock window id. A caller must verify that the window
    /// still exists: a killed locker leaves the property behind when its X
    /// connection closes, but its window does not.
    fn publish_ready(&self, ready: bool) -> Result<()> {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        let ready_prop = nirux_ipc::prop::LOCK_READY;
        if ready {
            self.atoms
                .write_window(&self.surface.c, root, ready_prop, self.surface.win)?;
        } else {
            let _ = self.atoms.delete(&self.surface.c, root, ready_prop);
        }
        self.surface.c.flush()?;
        Ok(())
    }

    /// Ask to be told when the stacking order changes.
    ///
    /// The lock window is raised above everything; if something raises itself
    /// over it, this brings the lock back. A lock screen that can be covered is
    /// not a lock screen, and the keyboard grab alone would hide the problem:
    /// the keys would still be caught while the desktop stayed readable.
    fn watch_stacking(&self) -> Result<()> {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        self.surface.c.change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::SUBSTRUCTURE_NOTIFY | EventMask::STRUCTURE_NOTIFY),
        )?;
        // Root ConfigureNotify remains the fallback on servers without RandR.
        let _ = self
            .surface
            .c
            .randr_select_input(
                root,
                x11rb::protocol::randr::NotifyMask::SCREEN_CHANGE
                    | x11rb::protocol::randr::NotifyMask::CRTC_CHANGE
                    | x11rb::protocol::randr::NotifyMask::OUTPUT_CHANGE
                    | x11rb::protocol::randr::NotifyMask::RESOURCE_CHANGE,
            )
            .ok()
            .and_then(|r| r.check().ok());
        self.surface.c.flush()?;
        self.trace("watching the stacking order");
        Ok(())
    }

    /// Grab the keyboard and pointer so input cannot reach other windows.
    ///
    /// `OwnerGrabButton` keeps the buttons grabbed after a key press; without
    /// it X releases the pointer grab and a click could focus another window.
    /// Tell NIRUWM whether a lock screen owns the keyboard.
    ///
    /// The message goes to the WM's check window, the same way `niructl`
    /// addresses commands. A missing WM is not an error: the grabs simply stay
    /// as they are.
    /// Write a line to the diagnostic log.
    ///
    /// A lock screen that misbehaves gives no other evidence: it covers the
    /// screen, so nobody can read a terminal. The log is the only way to see
    /// what happened afterwards.
    ///
    /// It is always on. The earlier version only logged when
    /// `NIRULOCK_TRACE=1` was set in the session that started the lock, which a
    /// key press started by the window manager never inherited, so failures
    /// left no trace at all. Lines are small and the file is trimmed.
    fn trace(&self, message: &str) {
        if self.preview {
            return;
        }
        let dir = std::env::var("XDG_STATE_HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
                    .join(".local/state")
            })
            .join("nirulock");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("trace.log");
        // Keep the last few hundred lines: enough for a post mortem, small
        // enough to leave in place for months.
        if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 256 * 1024 {
            let _ = std::fs::remove_file(&path);
        }
        // Older releases logged raw keyboard codes. Remove that legacy log
        // rather than append lifecycle diagnostics to password-derived data.
        if std::fs::read_to_string(&path)
            .ok()
            .map(|s| s.lines().any(|l| l.contains("key code ")))
            .unwrap_or(false)
        {
            let _ = std::fs::remove_file(&path);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            use std::io::Write;
            let _ = writeln!(f, "{} {}", chrono::Local::now().format("%H:%M:%S"), message);
        }
    }

    fn tell_wm_locked(&self, locked: bool) -> Result<()> {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        let atom = |n: &str| -> Result<x11rb::protocol::xproto::Atom> {
            Ok(self
                .surface
                .c
                .intern_atom(false, n.as_bytes())?
                .reply()?
                .atom)
        };
        let check = self
            .surface
            .c
            .get_property(
                false,
                root,
                atom("_NET_SUPPORTING_WM_CHECK")?,
                x11rb::protocol::xproto::AtomEnum::ANY,
                0,
                1,
            )?
            .reply()?
            .value32()
            .and_then(|mut v| v.next());
        let Some(wm) = check else {
            self.trace("no window manager to notify");
            return Ok(());
        };
        self.trace(&format!("telling wm {wm:#x} locked={locked}"));
        self.atoms.send_message(
            &self.surface.c,
            wm,
            nirux_ipc::prop::WM_LOCK,
            [u32::from(locked), 0, 0, 0, 0],
        )?;
        self.surface.c.sync()?;
        self.trace("wm notified");
        Ok(())
    }

    /// Ask suite overlays that own input grabs to close before locking.
    ///
    /// NIRULOCK cannot ungrab another client's active pointer grab. The launcher
    /// owns one while open, so it receives a bounded close request and the
    /// selection owner is watched until the overlay is gone.
    fn release_overlays(&self) -> Result<()> {
        use nirux_ipc::prop;
        let c = &self.surface.c;
        // NIRULAUNCHER 0.25 owns both spellings of its selection; older ones
        // own only `_NIRULANCHER_SELECTION` and know only its lock message.
        let mut found = None;
        for (selection, request) in [
            (prop::LAUNCHER_SELECTION, prop::LAUNCHER_LOCK),
            (prop::LEGACY_LAUNCHER_SELECTION, prop::LEGACY_LAUNCHER_LOCK),
        ] {
            if let Some(owner) = self.atoms.selection_owner(c, selection)? {
                found = Some((selection, request, owner));
                break;
            }
        }
        let Some((selection, request, owner)) = found else {
            return Ok(());
        };
        self.trace(&format!("requesting launcher {owner:#x} to yield input"));
        self.atoms
            .send_message(c, owner, request, [1, 0, 0, 0, 0])?;
        c.flush()?;
        let deadline = Instant::now() + Duration::from_millis(800);
        while Instant::now() < deadline {
            if self.atoms.selection_owner(c, selection)?.is_none() {
                self.trace("launcher released its input grab");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Err("the launcher did not release its input grab; lock was not established".into())
    }

    /// Take the pointer and keyboard grabs (see [`grabs::acquire`]).
    fn grab_all(&self) -> Result<()> {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        let mut trace = |line: &str| self.trace(line);
        match grabs::acquire(
            &self.surface.c,
            root,
            self.surface.win,
            grabs::PATIENCE,
            &mut trace,
        ) {
            Ok(()) => {
                self.trace("input grabbed");
                Ok(())
            }
            Err(e) => {
                self.trace(&e);
                let _ = self.tell_wm_locked(false);
                Err(e.into())
            }
        }
    }

    /// Raise the lock window over everything and make it full screen again.
    ///
    /// Also used once at start, so the window is certainly above the bar and
    /// any override-redirect window that was there before.
    ///
    /// Returns true when the surface was resized and must be redrawn. A
    /// restack needs no redraw of its own: whatever was covered arrives as an
    /// Expose event.
    fn keep_on_top(&mut self) -> Result<bool> {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        let geometry = self.surface.c.get_geometry(root)?.reply()?;
        let resized = self.surface.resize(geometry.width, geometry.height)?;
        self.surface.c.map_window(self.surface.win)?;
        // Only change the stack if necessary: reconfiguring in response to our
        // own ConfigureNotify otherwise creates a self-triggered event storm.
        let children = self.surface.c.query_tree(root)?.reply()?.children;
        if children.last() != Some(&self.surface.win) {
            self.surface.c.configure_window(
                self.surface.win,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            )?;
        }
        self.surface.c.flush()?;
        Ok(resized)
    }

    /// The preview's only output: its window.
    fn preview_area(&mut self) {
        self.prompt_output = None;
        self.outputs = Vec::new();
        self.prompt_area = display::Area {
            x: 0,
            y: 0,
            width: self.surface.width,
            height: self.surface.height,
        };
    }

    /// A key in the preview: the echo follows the typing, Enter shows the
    /// wrong-password look (nothing is checked), Escape closes the window.
    fn preview_key(&mut self, e: KeyPressEvent) -> Result<bool> {
        self.caps = e.state.contains(KeyButMask::LOCK);
        match self.keyboard.key(&e) {
            keyboard::Key::Submit => {
                secret::clear(&mut self.input);
                self.state = State::Wrong;
                self.message = "wrong password".to_string();
                self.pam_message = None;
                self.wrong_until = Some(Instant::now() + WRONG_FEEDBACK);
            }
            keyboard::Key::Erase => {
                secret::erase_last(&mut self.input);
                self.move_pulse();
            }
            keyboard::Key::Clear => {
                self.quit = true;
                return Ok(true);
            }
            keyboard::Key::Text(text) => {
                secret::push(&mut self.input, text.as_str());
                self.move_pulse();
            }
            keyboard::Key::Nothing => {}
        }
        if self.cfg.layout == config::Layout::Bbs {
            self.bbs.key(Instant::now());
        }
        if self.cfg.layout == config::Layout::Hacker {
            self.hacker.key(Instant::now());
        }
        self.draw()?;
        Ok(true)
    }

    fn update_prompt_area(&mut self) {
        let root = self.surface.c.setup().roots[self.surface.screen_num].root;
        let fallback = display::Area {
            x: 0,
            y: 0,
            width: self.surface.width,
            height: self.surface.height,
        };
        (self.prompt_output, self.prompt_area, self.outputs) =
            display::prompt_area(&self.surface.c, root, self.prompt_output, fallback);
    }

    fn draw(&mut self) -> Result<()> {
        if self.cfg.layout == config::Layout::Bbs {
            // The board draws the prompt and everything else itself.
            self.spectrum_rect = None;
            return self.bbs_draw();
        }
        if self.cfg.layout == config::Layout::Hacker {
            // The console draws the prompt and everything else itself.
            self.spectrum_rect = None;
            return self.hacker_draw();
        }
        if self.cfg.layout.is_haxxrain() {
            // The rain draws the prompt under its logo itself.
            self.spectrum_rect = None;
            return self.haxxrain_draw();
        }
        let pal = self.cfg.palette.clone();
        self.surface.clear(pal.background)?;
        self.spectrum_rect = None;
        let area = self.prompt_area;
        let (centre, mid) = area.centre();
        let line = self.renderer.line_height();
        // The runic layout's stanza takes the upper part of the screen; the
        // clock, prompt and status move down to make room for it.
        let mid = if self.cfg.layout == config::Layout::Runic && self.carving.is_some() {
            mid.saturating_add(line.saturating_mul(3))
        } else {
            mid
        };
        let locked = with_icon(&self.renderer, nf::LOCK, "locked");
        let hostname = if self.cfg.show_hostname {
            core::hostname()
        } else {
            String::new()
        };
        let clock = core::clock_text(Local::now());
        let away = self.started.elapsed().as_secs();
        // `show_afk = false` leaves the time away's row empty.
        let away_line = if self.cfg.show_afk {
            core::away_text(away)
        } else {
            String::new()
        };
        // The entry stays usable during checking and failure feedback; the
        // reason for a failure is shown on its own line below.
        let (label, colour) = match self.state {
            State::Prompt | State::Wrong => ("password: ", pal.foreground),
            State::Checking => ("checking... ", pal.muted),
        };
        let chars = self.input.chars().count();
        let step = line.saturating_mul(3) / 2;
        // The active layout next to the prompt when several are configured.
        let indicator = match (self.state, self.keyboard.indicator()) {
            (State::Checking, _) | (_, None) => String::new(),
            (_, Some(layout)) => format!("[{layout}] "),
        };
        // `count` shows at most this many stars; the line stays inside
        // the column however long the password gets.
        let shown = chars.min(ENTRY_MAX_STARS);
        let password = format!(
            "{indicator}{label}{}",
            echo(self.cfg.prompt_echo, shown, self.pulse)
        );
        // The entry starts where the empty prompt is centred (its ink, so
        // the trailing space does not count). The echo then grows to the
        // right and "checking..." takes the label's place: nothing slides
        // while typing, and the idle screen is centred.
        let reference = format!(
            "{}password:",
            self.keyboard
                .indicator()
                .map(|l| format!("[{l}] "))
                .unwrap_or_default()
        );
        let width = i32::from(area.width);
        let height = i32::from(area.height);
        let column = (width * 2 / 3).min(width - i32::from(line) * 3).max(1);
        let left = |offset: i32| layout::clamp16(i32::from(area.x) + offset);
        let top = |offset: i32| layout::clamp16(i32::from(area.y) + offset);
        let right = |offset: i32| left(width - offset);
        let draw = |renderer: &mut core::TextRenderer,
                    surface: &mut core::Surface,
                    baseline: i16,
                    text: &str,
                    fg: u32|
         -> Result<()> {
            renderer
                .draw_centred(
                    &surface.c,
                    surface.gc,
                    surface.back,
                    surface.depth,
                    centre,
                    baseline,
                    text,
                    fg,
                    pal.background,
                )
                .map_err(Error::from)
        };
        let entry_x = {
            let ink = self.renderer.ink(&reference).map(|(l, _, r, _)| (l, r));
            let w = i32::from(self.renderer.width(&reference));
            layout::clamp16(layout::entry_left(i32::from(centre), ink, w))
        };
        let entry = |renderer: &mut core::TextRenderer,
                     surface: &mut core::Surface,
                     baseline: i16|
         -> Result<()> {
            renderer
                .draw_left(
                    &surface.c,
                    surface.gc,
                    surface.back,
                    surface.depth,
                    entry_x,
                    baseline,
                    &password,
                    colour,
                    pal.background,
                )
                .map_err(Error::from)
        };
        let cava_layout = (self.cfg.layout == config::Layout::Cava).then(|| {
            let clock_ink = self.clock_renderer.ink("0123456789-:");
            let metrics = layout::Metrics {
                line: i32::from(line),
                ascent: i32::from(self.renderer.ascent()),
                descent: i32::from(self.renderer.descent()),
                clock_ascent: clock_ink.map_or(i32::from(self.clock_renderer.ascent()), |i| -i.1),
                clock_descent: clock_ink.map_or(0, |i| i.3.max(0)),
                info_ascent: i32::from(self.info_renderer.ascent()),
                info_descent: i32::from(self.info_renderer.descent()),
            };
            layout::cava(
                area,
                &metrics,
                layout::Slots {
                    hostname: self.cfg.show_hostname,
                    music: self.music.is_some(),
                },
            )
        });
        let column = cava_layout.as_ref().map_or(column, |l| l.column);
        let extras = {
            let renderer = &self.renderer;
            let mut measure = |text: &str| i32::from(renderer.width(text));
            self.status_lines(&pal)
                .into_iter()
                .flat_map(|(text, fg)| {
                    layout::fit(&text, column, layout::MESSAGE_LINES, &mut measure)
                        .into_iter()
                        .map(move |l| (l, fg))
                })
                .take(layout::STATUS_ROWS)
                .collect::<Vec<_>>()
        };
        let mut ascii_info: Option<i16> = None;
        match self.cfg.layout {
            config::Layout::Minimal => {
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid - line * 4,
                    &clock,
                    pal.foreground,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid - line * 2,
                    &hostname,
                    pal.muted,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid,
                    &locked,
                    pal.focus,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid + line * 2,
                    &away_line,
                    pal.border.max(pal.focus),
                )?;
                entry(&mut self.renderer, &mut self.surface, mid + line * 4)?;
                for (index, (text, fg)) in extras.iter().enumerate() {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        (mid + line * 6).saturating_add(step.saturating_mul(index as i16)),
                        text,
                        *fg,
                    )?;
                }
            }
            config::Layout::Terminal => {
                let x = left((width / 10).max(24));
                let start = top((height / 3).max(i32::from(line) * 4));
                let line_at = |index: i32| start.saturating_add(line.saturating_mul(index as i16));
                let max = width - (width / 10).max(24) * 2;
                let mut measure = |text: &str| i32::from(self.renderer.width(text));
                let first = layout::ellipsize(&prompt_line(&hostname, "lock"), max, &mut measure);
                for (index, text, fg) in [
                    (0, first.as_str(), pal.muted),
                    (2, clock.as_str(), pal.foreground),
                    (3, away_line.as_str(), pal.border.max(pal.focus)),
                    (5, "[ locked ]", pal.focus),
                    (7, password.as_str(), colour),
                ] {
                    self.renderer.draw_left(
                        &self.surface.c,
                        self.surface.gc,
                        self.surface.back,
                        self.surface.depth,
                        x,
                        line_at(index),
                        text,
                        fg,
                        pal.background,
                    )?;
                }
                for (index, (text, fg)) in extras.iter().enumerate() {
                    self.renderer.draw_left(
                        &self.surface.c,
                        self.surface.gc,
                        self.surface.back,
                        self.surface.depth,
                        x,
                        line_at(9 + index as i32),
                        text,
                        *fg,
                        pal.background,
                    )?;
                }
            }
            config::Layout::Runic => {
                if let Some(carving) = self.carving.as_mut() {
                    // Above the ornament row when there is one, else above
                    // the clock.
                    let above = if self.rune_renderer.is_some() { 8 } else { 5 };
                    let bottom = i32::from(mid) - i32::from(line) * above - i32::from(line) / 2;
                    let top = i32::from(area.y) + i32::from(line) * 2;
                    carving.draw(
                        &self.surface,
                        centre,
                        top,
                        bottom,
                        i32::from(area.width) * 9 / 10,
                        self.started.elapsed().as_secs() / 60,
                        &pal,
                    )?;
                }
                if let Some(rune) = self.rune_renderer.as_mut() {
                    rune.draw_centred(
                        &self.surface.c,
                        self.surface.gc,
                        self.surface.back,
                        self.surface.depth,
                        centre,
                        mid - line * 6,
                        RUNES,
                        pal.border.max(pal.focus),
                        pal.background,
                    )?;
                }
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid - line * 4,
                    &clock,
                    pal.foreground,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid - line * 2,
                    &hostname,
                    pal.muted,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid,
                    &locked,
                    pal.focus,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid + line * 2,
                    &away_line,
                    pal.border.max(pal.focus),
                )?;
                entry(&mut self.renderer, &mut self.surface, mid + line * 4)?;
                for (index, (text, fg)) in extras.iter().enumerate() {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        (mid + line * 6).saturating_add(step.saturating_mul(index as i16)),
                        text,
                        *fg,
                    )?;
                }
            }
            config::Layout::Corner => {
                let margin = (width / 10).max(16);
                let left_x = left(margin);
                let right_x = right(margin);
                let top_y = top(margin + i32::from(line));
                let bottom_y = top(height - margin - i32::from(line));
                self.renderer.draw_left(
                    &self.surface.c,
                    self.surface.gc,
                    self.surface.back,
                    self.surface.depth,
                    left_x,
                    top_y,
                    &clock,
                    pal.foreground,
                    pal.background,
                )?;
                self.renderer.draw_left(
                    &self.surface.c,
                    self.surface.gc,
                    self.surface.back,
                    self.surface.depth,
                    left_x,
                    bottom_y.saturating_sub(line * 2),
                    &hostname,
                    pal.muted,
                    pal.background,
                )?;
                let away_text = away_line.clone();
                let away_right = self
                    .renderer
                    .ink(&away_text)
                    .map_or(i32::from(self.renderer.width(&away_text)), |i| i.2);
                self.renderer.draw_left(
                    &self.surface.c,
                    self.surface.gc,
                    self.surface.back,
                    self.surface.depth,
                    layout::clamp16(i32::from(right_x) - away_right),
                    bottom_y,
                    &away_text,
                    pal.border.max(pal.focus),
                    pal.background,
                )?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    mid,
                    &locked,
                    pal.focus,
                )?;
                entry(&mut self.renderer, &mut self.surface, mid + line * 2)?;
                for (index, (text, fg)) in extras.iter().enumerate() {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        (mid + line * 4).saturating_add(step.saturating_mul(index as i16)),
                        text,
                        *fg,
                    )?;
                }
            }
            config::Layout::Ascii | config::Layout::AsciiCava => {
                let spots = self.ascii_layout(area, self.cfg.layout == config::Layout::AsciiCava);
                self.ascii_paint(&pal)?;
                if let Some(rect) = spots.panel {
                    if let Some(visual) = self.visual.as_mut() {
                        visual.paint(&self.surface, &pal, rect)?;
                        self.spectrum_rect = Some(rect);
                    }
                }
                ascii_info = Some(spots.info);
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    spots.clock,
                    &clock,
                    pal.foreground,
                )?;
                entry(&mut self.renderer, &mut self.surface, spots.entry)?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    spots.away,
                    &away_line,
                    pal.border.max(pal.focus),
                )?;
                let mut row = spots.rows;
                if self.cfg.show_hostname && !hostname.is_empty() {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        layout::clamp16(row),
                        &hostname,
                        pal.muted,
                    )?;
                    row += spots.step;
                }
                for (text, fg) in extras.iter() {
                    if row > spots.limit {
                        break;
                    }
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        layout::clamp16(row),
                        text,
                        *fg,
                    )?;
                    row += spots.step;
                }
            }
            // Drawn by `bbs_draw` before any of this.
            config::Layout::Bbs
            | config::Layout::Hacker
            | config::Layout::Haxxrain
            | config::Layout::HaxxrainCalm
            | config::Layout::AfkClock
            | config::Layout::Ready => {}
            config::Layout::Demo
            | config::Layout::Attract
            | config::Layout::Satie
            | config::Layout::Jussi
            | config::Layout::Hifi
            | config::Layout::Board
            | config::Layout::Noir => {
                let spots = match self.cfg.layout {
                    config::Layout::Hifi | config::Layout::Board | config::Layout::Noir => {
                        let spots = self.vintage_layout(area);
                        self.vintage_paint(true)?;
                        spots
                    }
                    config::Layout::Demo => {
                        let spots = self.demo_layout(area);
                        self.demo_paint()?;
                        spots
                    }
                    config::Layout::Attract => {
                        let spots = self.attract_layout(area);
                        self.attract_paint(true)?;
                        spots
                    }
                    config::Layout::Jussi => {
                        let spots = self.jussi_layout(area);
                        self.jussi_paint(true)?;
                        spots
                    }
                    _ => {
                        let spots = self.satie_layout(area);
                        self.satie_paint(true)?;
                        spots
                    }
                };
                ascii_info = Some(spots.info);
                self.clock_renderer.draw_centred(
                    &self.surface.c,
                    self.surface.gc,
                    self.surface.back,
                    self.surface.depth,
                    centre,
                    spots.clock,
                    &clock,
                    pal.foreground,
                    pal.background,
                )?;
                entry(&mut self.renderer, &mut self.surface, spots.entry)?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    spots.away,
                    &away_line,
                    pal.border.max(pal.focus),
                )?;
                let mut row = spots.rows;
                if self.cfg.show_hostname && !hostname.is_empty() && row <= spots.limit {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        layout::clamp16(row),
                        &hostname,
                        pal.muted,
                    )?;
                    row += spots.step;
                }
                for (text, fg) in extras.iter() {
                    if row > spots.limit {
                        break;
                    }
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        layout::clamp16(row),
                        text,
                        *fg,
                    )?;
                    row += spots.step;
                }
            }
            config::Layout::Cava => {
                let l = cava_layout.as_ref().expect("the cava layout was computed");
                let y = layout::clamp16;
                self.clock_renderer.draw_centred(
                    &self.surface.c,
                    self.surface.gc,
                    self.surface.back,
                    self.surface.depth,
                    centre,
                    y(l.clock),
                    &clock,
                    pal.foreground,
                    pal.background,
                )?;
                if let Some(baseline) = l.hostname {
                    let mut measure = |text: &str| i32::from(self.renderer.width(text));
                    let host = layout::ellipsize(&hostname, l.column, &mut measure);
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        y(baseline),
                        &host,
                        pal.muted,
                    )?;
                }
                if let Some(visual) = self.visual.as_mut() {
                    let rect = l.panel.x11();
                    visual.paint(&self.surface, &pal, rect)?;
                    self.spectrum_rect = Some(rect);
                }
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    y(l.locked),
                    &locked,
                    pal.focus,
                )?;
                entry(&mut self.renderer, &mut self.surface, y(l.entry))?;
                draw(
                    &mut self.renderer,
                    &mut self.surface,
                    y(l.away),
                    &away_line,
                    pal.border.max(pal.focus),
                )?;
                for ((text, fg), baseline) in extras.iter().zip(l.status.iter()) {
                    draw(
                        &mut self.renderer,
                        &mut self.surface,
                        y(*baseline),
                        text,
                        *fg,
                    )?;
                }
            }
        }
        // The pause music's info line, subtle: in its own slot under the
        // panel, or under the clock.
        let info_max = cava_layout.as_ref().map_or((width * 9 / 10).max(1), |l| {
            l.panel.width.max(l.column * 3 / 4)
        });
        if let Some(info) = self.fitted_info(info_max) {
            let info = self.note_text(&info).into_owned();
            let at = match self.cfg.layout {
                config::Layout::Minimal | config::Layout::Runic => (None, mid - line * 3),
                config::Layout::Terminal => (
                    Some(left((width / 10).max(24))),
                    top((height / 3).max(i32::from(line) * 4)).saturating_add(line * 4),
                ),
                config::Layout::Corner => (
                    Some(left((width / 10).max(16))),
                    top((width / 10).max(16) + i32::from(line)).saturating_add(line),
                ),
                config::Layout::Cava => (
                    None,
                    layout::clamp16(cava_layout.as_ref().and_then(|l| l.info).unwrap_or(0)),
                ),
                config::Layout::Ascii
                | config::Layout::AsciiCava
                | config::Layout::Demo
                | config::Layout::Attract
                | config::Layout::Satie
                | config::Layout::Jussi
                | config::Layout::Bbs
                | config::Layout::Hacker
                | config::Layout::Haxxrain
                | config::Layout::HaxxrainCalm
                | config::Layout::AfkClock
                | config::Layout::Ready
                | config::Layout::Hifi
                | config::Layout::Board
                | config::Layout::Noir => (None, ascii_info.unwrap_or(mid - line * 3)),
            };
            let (x, baseline) = match at {
                (Some(x), baseline) => (x, baseline),
                (None, baseline) => (
                    centre.saturating_sub((self.info_width(&info) / 2) as i16),
                    baseline,
                ),
            };
            let s = &self.surface;
            let mut text = info.as_str();
            let mut x = x;
            if let Some(rest) = info.strip_prefix(NOTE) {
                if !self.info_renderer.has_glyph(NOTE) {
                    text = rest;
                    if let Some(note) = self.note_renderer.as_mut() {
                        note.draw_left(
                            &s.c,
                            s.gc,
                            s.back,
                            s.depth,
                            x,
                            baseline,
                            "♪",
                            pal.muted,
                            pal.background,
                        )?;
                        x = x.saturating_add(note.width("♪"));
                    } else {
                        text = rest.trim_start();
                    }
                }
            }
            self.info_renderer.draw_left(
                &s.c,
                s.gc,
                s.back,
                s.depth,
                x,
                baseline,
                text,
                pal.muted,
                pal.background,
            )?;
        }
        self.surface.present()?;
        Ok(())
    }

    /// Lines under the prompt: why the last attempt failed, then the
    /// keyboard indicators.
    fn status_lines(&self, pal: &palette::Palette) -> Vec<(String, u32)> {
        let mut lines = Vec::new();
        match (self.state, self.pam_message.as_ref()) {
            // For two seconds after a failure: the reason, in the warning
            // colour. PAM's own words win over the generic message.
            (State::Wrong, Some(message)) => lines.push((
                with_icon(&self.renderer, nf::solid(nf::AUTH_FAIL), message),
                self.cfg.warning,
            )),
            (State::Wrong, None) => lines.push((
                with_icon(&self.renderer, nf::solid(nf::AUTH_FAIL), &self.message),
                self.cfg.warning,
            )),
            // Afterwards PAM's message (a faillock lockout) stays readable.
            (State::Prompt, Some(message)) => lines.push((message.clone(), pal.muted)),
            _ => {}
        }
        if self.failed > 0 {
            lines.push((failed_text(self.failed), pal.muted));
        }
        if self.caps {
            lines.push((
                with_icon(&self.renderer, nf::solid(nf::CAPS_LOCK), "Caps Lock"),
                pal.focus,
            ));
        }
        lines
    }

    /// Repaint only the CAVA panel (spectrum or quote) between full frames.
    /// The clock, prompt and lock state are static until an event or the next
    /// minute, so clearing and uploading the whole screen at 30 fps would burn
    /// CPU for no visual gain.
    fn draw_cava_frame(&mut self) -> Result<()> {
        let Some((x, y, width, height)) = self.spectrum_rect else {
            return Ok(());
        };
        let Some(visual) = self.visual.as_mut() else {
            return Ok(());
        };
        visual.paint(&self.surface, &self.cfg.palette, (x, y, width, height))?;
        self.surface.present_rect(x, y, width, height)?;
        Ok(())
    }

    fn submit(&mut self) -> Result<()> {
        if self.authentication.is_some() {
            return Ok(());
        }
        self.wrong_until = None;
        let user = self.user.clone();
        let password = std::mem::replace(&mut self.input, secret::new_entry());
        match Authentication::start(user, password) {
            Ok(worker) => {
                self.authentication = Some(worker);
                self.state = State::Checking;
                self.pam_message = None;
            }
            Err(_) => {
                self.state = State::Wrong;
                self.message = "cannot start authentication".into();
                self.wrong_until = Some(Instant::now() + WRONG_FEEDBACK);
            }
        }
        self.draw()
    }

    fn check_authentication(&mut self) -> Result<bool> {
        let Some(authentication) = &self.authentication else {
            return Ok(false);
        };
        let outcome = match authentication.result.try_recv() {
            Ok(outcome) => outcome,
            Err(mpsc::TryRecvError::Empty) => return Ok(false),
            Err(mpsc::TryRecvError::Disconnected) => Err("authentication worker stopped".into()),
        };
        if let Some(authentication) = self.authentication.take() {
            // The worker's only remaining work is a nonblocking one-byte wakeup.
            let _ = authentication.worker.join();
        }
        match outcome {
            Ok(outcome) if outcome.accepted => {
                self.trace("password accepted");
                // TERM to the player's process group; never waited for. The
                // player also gets SIGKILL when this process exits.
                self.stop_music("unlock");
                // Accepted: give the keyboard back, then release the grabs so
                // the session can continue.
                let _ = self.tell_wm_locked(false);
                let _ = self.publish_ready(false);
                self.ready = false;
                self.surface.release_input()?;
                // An active keyboard grab swallows synthetic key events, and
                // those are how the idle clock is told the user is here.
                self.surface.c.ungrab_keyboard(x11rb::CURRENT_TIME)?;
                self.surface.c.sync()?;
                self.surface.c.destroy_window(self.surface.win)?;
                self.surface.c.flush()?;
                self.touch_idle_clock();
                self.trace("password accepted, idle clock told");
                // The unlock chime (off unless enabled), after the session is
                // already back: delivering the request is bounded.
                if !self.silent() {
                    sound::play_before_exit("unlock", std::time::Duration::from_millis(150));
                }
                // process::exit skips destructors: stop CAVA and remove its
                // temporary config explicitly. The audio detector is told to
                // stop and is not waited for.
                self.visual = None;
                std::process::exit(0);
            }
            // The entry is not cleared: it was taken at submit, and anything
            // in it now was typed during the check.
            Ok(outcome) => {
                self.state = State::Wrong;
                self.message = "wrong password".to_string();
                // Shown under the prompt, for example pam_faillock's lockout.
                self.pam_message = outcome.message;
                self.failed = self.failed.saturating_add(1);
                // A low, soft thud for a rejected password.
                if !self.silent() {
                    sound::play("auth-fail");
                }
            }
            Err(e) => {
                self.state = State::Wrong;
                self.message = format!("cannot verify: {e}");
                self.pam_message = None;
            }
        }
        // Keep event handling and verified grabs active during failure feedback.
        self.wrong_until = Some(Instant::now() + WRONG_FEEDBACK);
        Ok(true)
    }

    /// Light another cell of the `pulse` echo, chosen at random so that its
    /// position says nothing about the length.
    fn move_pulse(&mut self) {
        self.pulse = next_pulse(self.pulse, &mut self.rng);
    }

    /// Reset X11's real idle clock; synthetic root key events do not do that.
    fn touch_idle_clock(&self) {
        let _ = self.surface.c.force_screen_saver(ScreenSaver::RESET);
        let _ = self.surface.c.flush();
    }

    /// The typing click, only when the key changed the entry. It is queued
    /// for another thread and never delays the key or PAM.
    /// The layouts that make no sound at all: NIRUX haxxrain.
    fn silent(&self) -> bool {
        self.cfg.layout.is_haxxrain()
    }

    fn typed(&mut self, keycode: u8, time: u32, before: usize) {
        if self.input.len() != before && !self.silent() {
            self.typing.key(keycode, time);
        } else {
            self.typing.other_key(keycode, time);
        }
    }

    fn handle_key(&mut self, e: KeyPressEvent) -> Result<bool> {
        if self.preview {
            return self.preview_key(e);
        }
        self.caps = e.state.contains(KeyButMask::LOCK);
        // Never log keycodes, modifiers, characters or password lengths.
        // The server does not start the X11 idle clock for keys it delivered
        // through a grab. On a machine whose idle timer locks after a short
        // time, that means the screen locks again moments after the password
        // is accepted. Announcing each key the lock screen takes keeps the
        // clock honest the whole time, not only when it unlocks.
        self.touch_idle_clock();
        // Input stays enabled while a password is checked and while the
        // failure is shown; Enter during a check is ignored by submit().
        // Keysyms, XKB levels and compose come from the keyboard module.
        match self.keyboard.key(&e) {
            keyboard::Key::Submit => {
                self.submit()?;
                return Ok(true);
            }
            keyboard::Key::Erase => {
                let before = self.input.len();
                secret::erase_last(&mut self.input);
                self.typed(e.detail, e.time, before);
                self.move_pulse();
            }
            // Escape clears the entry and stops the pause music for the rest
            // of this lock; it never dismisses the lock.
            keyboard::Key::Clear => {
                self.typing.other_key(e.detail, e.time);
                secret::clear(&mut self.input);
                self.stop_music("from the lock screen");
            }
            keyboard::Key::Text(text) => {
                let before = self.input.len();
                secret::push(&mut self.input, text.as_str());
                self.typed(e.detail, e.time, before);
                self.move_pulse();
            }
            keyboard::Key::Nothing => self.typing.other_key(e.detail, e.time),
        }
        if self.cfg.layout == config::Layout::Bbs {
            self.bbs.key(Instant::now());
        }
        if self.cfg.layout == config::Layout::Hacker {
            self.hacker.key(Instant::now());
        }
        self.draw()?;
        Ok(true)
    }

    fn run(&mut self) -> Result<()> {
        let mut minute = String::new();
        let mut away_minute = u64::MAX;
        let mut repair_display = false;
        let mut pending = None;
        // The spectrum is drawn when CAVA delivers a frame (a fade at 30
        // fps), not once per loop iteration: other clients' ConfigureNotify
        // events (several a second on a busy session) must not add extra
        // frames in between.
        loop {
            let mut repaint = self.check_authentication()?;
            let mut drained = false;
            // Bound each batch so a burst cannot starve authentication or repair.
            for _ in 0..256 {
                let event = match pending.take() {
                    Some(event) => Ok(Some(event)),
                    None => self.surface.c.poll_for_event(),
                };
                if let Ok(Some(event)) = &event {
                    if let Some(changed) = self.keyboard.handle_event(&self.surface.c, event) {
                        if let Some(caps) = self.keyboard.caps() {
                            self.caps = caps;
                        }
                        repaint |= changed;
                        continue;
                    }
                    if let Some(power) = self.power.as_mut() {
                        let changed = match event {
                            Event::KeyPress(_) | Event::ButtonPress(_) | Event::MotionNotify(_) => {
                                power.input(&self.surface.c, Instant::now())
                            }
                            event => power.event(event),
                        };
                        if let Some(on) = changed {
                            self.display_power(on);
                            repaint = true;
                        }
                    }
                }
                match event {
                    Ok(Some(Event::KeyPress(e))) => {
                        if let Err(e) = self.handle_key(e) {
                            eprintln!("nirulock: input handling: {e}");
                        }
                    }
                    Ok(Some(Event::Expose(_))) => repaint = true,
                    // The preview closes on a click or the window manager's
                    // close; it follows its window's size.
                    Ok(Some(Event::ButtonPress(_)))
                    | Ok(Some(Event::ClientMessage(_)))
                    | Ok(Some(Event::DestroyNotify(_)))
                        if self.preview =>
                    {
                        self.quit = true
                    }
                    Ok(Some(Event::ConfigureNotify(e))) if self.preview => {
                        if e.window == self.surface.win
                            && self.surface.follow_size(e.width, e.height)?
                        {
                            self.preview_area();
                            self.haxxrain_display(true);
                            repaint = true;
                        }
                    }
                    Ok(Some(_)) if self.preview => {}
                    Ok(Some(Event::MapNotify(_)))
                    | Ok(Some(Event::CirculateNotify(_)))
                    | Ok(Some(Event::ConfigureNotify(_)))
                    | Ok(Some(Event::RandrScreenChangeNotify(_)))
                    | Ok(Some(Event::RandrNotify(_))) => repair_display = true,
                    Ok(Some(Event::Error(e))) => eprintln!("nirulock: X11 error: {e:?}"),
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        drained = true;
                        break;
                    }
                    Err(x11rb::errors::ConnectionError::IoError(e)) => {
                        return Err(format!("lost the X connection: {e}").into())
                    }
                    Err(e) => eprintln!("nirulock: {e}"),
                }
            }
            if self.quit {
                return Ok(());
            }
            if repair_display && !self.preview {
                // Other clients configure their windows all the time (a
                // session on othala did so four times a second); only a
                // changed size or prompt output needs a full repaint.
                match self.keep_on_top() {
                    Ok(resized) => {
                        let before = (self.prompt_output, self.prompt_area);
                        self.update_prompt_area();
                        repair_display = false;
                        repaint |= resized || before != (self.prompt_output, self.prompt_area);
                    }
                    Err(e) => eprintln!("nirulock: coverage repair will retry: {e}"),
                }
            }
            let m = Local::now().format("%Y-%m-%d %H:%M").to_string();
            let away = self.started.elapsed().as_secs() / 60;
            // Nobody sees the clock with the display off; it is redrawn when
            // the display comes back on.
            let display_on = self.power.as_ref().map_or(true, cava::DisplayPower::on);
            if display_on && (m != minute || away != away_minute) {
                minute = m;
                away_minute = away;
                repaint = true;
            }
            if self
                .wrong_until
                .is_some_and(|until| Instant::now() >= until)
            {
                self.wrong_until = None;
                self.state = State::Prompt;
                repaint = true;
            }
            if let Some(on) = self
                .power
                .as_mut()
                .and_then(|power| power.poll(&self.surface.c, Instant::now()))
            {
                self.display_power(on);
                repaint = true;
            }
            repaint |= self.music_tick();
            // The panel follows the audio detector, the quotes loader and its
            // own fade and rotation timers; this reads atomics only.
            let mut panel_dirty = false;
            if let Some(visual) = self.visual.as_mut() {
                visual.tick(Instant::now());
                panel_dirty = visual.take_repaint();
            }
            let frame_due = self
                .visual
                .as_ref()
                .and_then(visual::Visual::next_frame)
                .is_some_and(|due| Instant::now() >= due);
            if repaint {
                // Rendering/resource errors never dismiss an established lock.
                if let Err(e) = self.draw() {
                    eprintln!("nirulock: repaint: {e}");
                }
            } else if self.cfg.layout.is_ascii() {
                if let Err(e) = self.ascii_tick(display_on) {
                    eprintln!("nirulock: ascii: {e}");
                }
            } else if self.cfg.layout == config::Layout::Demo {
                if let Err(e) = self.demo_tick(display_on) {
                    eprintln!("nirulock: demo: {e}");
                }
            } else if self.cfg.layout == config::Layout::Attract {
                if let Err(e) = self.attract_tick(display_on) {
                    eprintln!("nirulock: attract: {e}");
                }
            } else if self.cfg.layout == config::Layout::Satie {
                if let Err(e) = self.satie_tick(display_on) {
                    eprintln!("nirulock: satie: {e}");
                }
            } else if self.cfg.layout == config::Layout::Jussi {
                if let Err(e) = self.jussi_tick(display_on) {
                    eprintln!("nirulock: jussi: {e}");
                }
            } else if self.cfg.layout == config::Layout::Bbs {
                if let Err(e) = self.bbs_tick(display_on) {
                    eprintln!("nirulock: bbs: {e}");
                }
            } else if self.cfg.layout == config::Layout::Hacker {
                if let Err(e) = self.hacker_tick(display_on) {
                    eprintln!("nirulock: hacker: {e}");
                }
            } else if self.cfg.layout.is_haxxrain() {
                if let Err(e) = self.haxxrain_tick(display_on) {
                    eprintln!("nirulock: haxxrain: {e}");
                }
            } else if self.cfg.layout.keeps_still() {
                if let Err(e) = self.vintage_tick(display_on) {
                    eprintln!("nirulock: {}: {e}", self.cfg.layout.as_str());
                }
            }
            // The demo has no panel to paint: it reads the spectrum in its
            // own frames.
            let demo = matches!(
                self.cfg.layout,
                config::Layout::Demo
                    | config::Layout::Attract
                    | config::Layout::Satie
                    | config::Layout::Jussi
                    | config::Layout::Bbs
                    | config::Layout::Hacker
                    | config::Layout::Haxxrain
                    | config::Layout::HaxxrainCalm
                    | config::Layout::AfkClock
                    | config::Layout::Ready
                    | config::Layout::Hifi
                    | config::Layout::Board
                    | config::Layout::Noir
            );
            if !repaint && !demo && (frame_due || panel_dirty) {
                if let Err(e) = self.draw_cava_frame() {
                    eprintln!("nirulock: cava repaint: {e}");
                }
            }
            self.surface.c.flush()?;
            if !drained {
                continue;
            }
            // Round trips above may have queued events in x11rb, away from the fd.
            pending = self.surface.c.poll_for_event()?;
            if pending.is_some() {
                continue;
            }
            // The next spectrum frame normally wakes the loop through its
            // descriptor; the deadline covers fades and a stalled CAVA.
            let panel_frame = self
                .visual
                .as_ref()
                .and_then(visual::Visual::next_frame)
                .filter(|_| !demo)
                .or_else(|| self.vintage_due(display_on))
                .or_else(|| self.haxxrain_due(display_on));
            let idle = Duration::from_millis(self.idle_timeout().max(0) as u64);
            let timeout = match panel_frame {
                // Rounded up to the microsecond: waking just before the
                // frame is due would spin once.
                Some(due) => Duration::from_micros(
                    due.saturating_duration_since(Instant::now())
                        .as_nanos()
                        .div_ceil(1000) as u64,
                )
                .min(idle),
                None => idle,
            };
            let [cava_wake, visual_wake] = self
                .visual
                .as_ref()
                .map_or([None, None], visual::Visual::wake_fds);
            let [scene_wake, levels_wake] = self.vintage_fds();
            let ready = wait_readable(
                [
                    Some(self.surface.c.stream().as_raw_fd()),
                    self.authentication
                        .as_ref()
                        .map(|auth| auth.wake.as_raw_fd()),
                    cava_wake,
                    visual_wake,
                    self.music.as_ref().and_then(music::Music::wake_fd),
                    scene_wake,
                    levels_wake,
                ],
                timeout,
            );
            self.vintage_wake([ready[5], ready[6]]);
            if ready[4] {
                if let Some(music) = self.music.as_mut() {
                    music.woke();
                }
            }
            if ready[2] || ready[3] {
                if let Some(visual) = self.visual.as_mut() {
                    visual.woke([ready[2], ready[3]]);
                }
            }
        }
    }

    /// Stop the pause music for the rest of this lock. Never blocks.
    fn stop_music(&mut self, why: &str) {
        if let Some(music) = self.music.as_mut() {
            let playing = music.info().is_some();
            music.stop();
            if playing {
                self.trace(&format!("pause music stopped: {why}"));
            }
        }
        self.music_audio = None;
        self.music_info = None;
        self.music_tune = None;
        // Back to the quote now, unless other music is playing.
        if let Some(visual) = self.visual.as_mut() {
            visual.own_audio_stopped();
        }
    }

    /// Follow the start gate and the info line. True when the screen needs
    /// a repaint.
    fn music_tick(&mut self) -> bool {
        let Some(music) = self.music.as_mut() else {
            return false;
        };
        let other = self
            .visual
            .as_ref()
            .and_then(visual::Visual::audio)
            .or(self.music_audio.as_ref())
            .or(self.vintage.audio())
            .map_or(audio::Heard::Silent, audio::Audio::other_heard);
        let exclusions = self
            .visual
            .as_ref()
            .and_then(visual::Visual::audio)
            .or(self.vintage.audio())
            .map(audio::Audio::exclusions);
        // With stop_on_display_off = false the display state does not matter.
        let display_on = !self.cfg.pause_music.stop_on_display_off
            || self.power.as_ref().map_or(true, cava::DisplayPower::on);
        let tick = music.tick(other, display_on, exclusions);
        let info = music.info();
        let tune = music.tune();
        let stopped = music.stopped();
        match tick {
            music::Tick::Nothing => {}
            music::Tick::Started => {
                self.music_audio = None;
                self.trace("pause music started");
            }
            music::Tick::Skipped(why) => {
                self.music_audio = None;
                self.trace(&format!("pause music not started: {why}"));
            }
        }
        if info != self.music_info {
            // Only the sleep watcher stops the music behind the lock's back;
            // stop_music clears the line itself.
            if info.is_none() && stopped {
                self.trace("pause music stopped: before suspend");
            }
            self.music_info = info;
            self.music_tune = tune;
            return true;
        }
        false
    }

    /// The info line with its note as Nirufont's music-note icon when the
    /// info font has that icon (Nirufont); else as it was.
    fn note_text<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        match text.strip_prefix(NOTE) {
            Some(rest) if self.info_renderer.has_glyph(nf::MUSIC_NOTE) => {
                format!("{}{rest}", nf::MUSIC_NOTE).into()
            }
            _ => text.into(),
        }
    }

    /// The info line's width. Without the note in the theme font it comes
    /// from `note_renderer`, or is left out when no font has one.
    fn info_width(&self, text: &str) -> i32 {
        let text = self.note_text(text);
        let text = text.as_ref();
        match text.strip_prefix(NOTE) {
            Some(rest) if !self.info_renderer.has_glyph(NOTE) => {
                match self.note_renderer.as_ref() {
                    Some(note) => {
                        i32::from(note.width("♪")) + i32::from(self.info_renderer.width(rest))
                    }
                    None => i32::from(self.info_renderer.width(rest.trim_start())),
                }
            }
            _ => i32::from(self.info_renderer.width(text)),
        }
    }

    /// The info line, shortened from the left part to fit `max` pixels.
    fn fitted_info(&self, max: i32) -> Option<String> {
        let info = self.music_info.as_ref()?;
        if self.info_width(info) <= max {
            return Some(info.clone());
        }
        let (head, tail) = info
            .rsplit_once("  ·  ")
            .map_or((info.as_str(), String::new()), |(h, t)| {
                (h, format!("  ·  {t}"))
            });
        let mut head: Vec<char> = head.chars().collect();
        while !head.is_empty() {
            head.pop();
            let text = format!("{}…{tail}", head.iter().collect::<String>().trim_end());
            if self.info_width(&text) <= max {
                return Some(text);
            }
        }
        None
    }

    /// Follow a display power change: stop or restart the spectrum, the
    /// audio detector and the quote changes.
    fn display_power(&mut self, on: bool) {
        if let Some(visual) = self.visual.as_mut() {
            visual.set_display(on);
        }
        if !on && self.cfg.pause_music.stop_on_display_off {
            self.stop_music("display off");
        }
        self.vintage_display(on);
        if self.cfg.layout.is_haxxrain() {
            self.haxxrain_display(on);
        }
        self.trace(if on { "display on" } else { "display off" });
    }

    /// Without animation the loop only has to wake for the next clock or
    /// away-time minute, the end of failure feedback and a due DPMS poll.
    fn idle_timeout(&self) -> i32 {
        use chrono::Timelike;
        let now = Local::now();
        let into_minute = u64::from(now.second()) * 1000 + u64::from(now.timestamp_subsec_millis());
        let mut ms = 60_000u64.saturating_sub(into_minute.min(59_999));
        let away = (self.started.elapsed().as_millis() % 60_000) as u64;
        ms = ms.min(60_000 - away);
        let instant = Instant::now();
        for deadline in [
            self.wrong_until,
            self.power.as_ref().and_then(cava::DisplayPower::deadline),
            self.visual.as_ref().and_then(visual::Visual::deadline),
            self.music.as_ref().and_then(music::Music::deadline),
        ]
        .into_iter()
        .flatten()
        {
            ms = ms.min(deadline.saturating_duration_since(instant).as_millis() as u64);
        }
        let display_on = self.power.as_ref().map_or(true, cava::DisplayPower::on);
        if let Some(next) = self.ascii_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.demo_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.attract_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.satie_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.jussi_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.bbs_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.hacker_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        if let Some(next) = self.haxxrain_timeout(display_on) {
            ms = ms.min(next.as_millis() as u64);
        }
        // A few milliseconds late is better than waking just before a boundary.
        (ms + 5).clamp(1, 60_000) as i32
    }
}

/// The `satie` layout plays NIRUX's Gymnopedie and the `jussi` layout
/// NIRUX's O helga natt on its own when NIRUX has installed it in its
/// music folder.
fn layout_tune(layout: config::Layout) -> Option<std::path::PathBuf> {
    let tune = match layout {
        config::Layout::Satie => satie::TUNE,
        config::Layout::Jussi => jussi::TUNE,
        _ => return None,
    };
    Some(music::Settings::default().folder_path().join(tune)).filter(|path| path.is_file())
}

/// The pause music's note.
const NOTE: char = '♪';

/// `label` after `icon` when `renderer` draws the icon (the theme font is
/// Nirufont), else `label` alone, as before Nirufont.
fn with_icon(renderer: &core::TextRenderer, icon: char, label: &str) -> String {
    if renderer.has_glyph(icon) {
        format!("{icon} {label}")
    } else {
        label.to_string()
    }
}

/// Wait on X, the bounded authentication worker, the CAVA silence wake-up and
/// the panel's detector/loader wake-up without periodic polling. Returns which
/// descriptors became readable.
fn wait_readable<const N: usize>(
    fds: [Option<std::os::fd::RawFd>; N],
    timeout: Duration,
) -> [bool; N] {
    let mut poll = fds.map(|fd| libc::pollfd {
        fd: fd.unwrap_or(-1),
        events: libc::POLLIN,
        revents: 0,
    });
    // To the microsecond: a millisecond timeout would put up to a
    // millisecond of jitter on the 60 fps spectrum clock.
    let timeout = libc::timespec {
        tv_sec: timeout.as_secs().min(86_400) as libc::time_t,
        tv_nsec: timeout.subsec_nanos() as libc::c_long,
    };
    // SAFETY: N valid pollfd values (ppoll ignores a negative unused fd)
    // and a valid timespec; no signal mask.
    let n = unsafe {
        libc::ppoll(
            poll.as_mut_ptr(),
            poll.len() as libc::nfds_t,
            &timeout,
            std::ptr::null(),
        )
    };
    if n <= 0 {
        return [false; N];
    }
    poll.map(|p| p.fd >= 0 && p.revents & libc::POLLIN != 0)
}

/// The terminal layout's first line: `host:~$ lock`, or `~$ lock` while
/// the hostname is hidden.
fn prompt_line(hostname: &str, word: &str) -> String {
    if hostname.is_empty() {
        format!("~$ {word}")
    } else {
        format!("{hostname}:~$ {word}")
    }
}

/// `--boot-look DIR`: the logo and the colours of haxxrain-calm for the
/// boot look, from the theme as the lock has it. 0: written, 1: an error.
fn boot_look(dir: &std::path::Path) -> i32 {
    let (cfg, _) = config::Config::load_checked();
    let colours = nirukit::retro::haxxrain::Colours::new(&cfg.palette, cfg.warning);
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        std::fs::write(dir.join("logo.png"), colours.logo_png(1))?;
        std::fs::write(
            dir.join("look.toml"),
            format!(
                "# The haxxrain-calm boot look, written by NIRULOCK {}.\n{}",
                env!("CARGO_PKG_VERSION"),
                colours.boot_look_toml()
            ),
        )
    };
    match write() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("nirulock: --boot-look {}: {e}", dir.display());
            1
        }
    }
}

const USAGE: &str =
    "Usage: nirulock [--lock] [--reason REASON] | --preview [--config-file PATH] | --check-password | --boot-look DIR | --version | --config | --help

  --preview        show the lock screen's layout in an ordinary window, with
                   the settings in PATH (a complete lock.toml) or the usual
                   lock.toml. It locks nothing: no grab, no password check,
                   no sound. Typing shows the echo, Enter the wrong-password
                   look; Escape, a click or closing the window ends it.
                   Exit 2 when the settings have a bad value.

  --check-password read one line from standard input and check it as this
                   account's password with PAM (the nirulock service), as
                   the lock screen does. Exit 0: accepted, 1: refused,
                   2: error. Nothing is shown or locked. NIRUREMOTE uses it
                   for a desktop whose lock could not be confirmed.

  --boot-look DIR  write the haxxrain-calm look for the boot (NIRUSPLASH):
                   DIR/logo.png, the chrome NIRUX logo one pixel a logical
                   pixel, and DIR/look.toml, its colours, both from the
                   theme as the lock has it. Nothing is shown or locked.

  --reason REASON  why the screen is locked: manual, idle, suspend, script or
                   session (also read from NIRULOCK_REASON; the argument wins).
                   [pause_music] plays only for the reasons in pause_music.on,
                   by default only for manual. No reason or an unknown one
                   locks the same way, without pause music.";

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Version,
    Config,
    Help,
    CheckPassword,
    /// `--boot-look DIR`.
    BootLook(String),
    /// `--preview`, with the `--config-file` path if one was given.
    Preview(Option<String>),
    /// Lock, with the `--reason` argument if one was given.
    Lock(Option<String>),
}

/// The command line. Only an unknown option is an error: a missing or
/// unknown reason still locks (see [`reason::Reason::resolve`]).
fn parse_args(args: &[String]) -> std::result::Result<Command, String> {
    match args.first().map(String::as_str) {
        Some("--version") if args.len() == 1 => return Ok(Command::Version),
        Some("--config") if args.len() == 1 => return Ok(Command::Config),
        Some("--help" | "-h") if args.len() == 1 => return Ok(Command::Help),
        Some("--check-password") if args.len() == 1 => return Ok(Command::CheckPassword),
        Some("--boot-look") => {
            return match &args[1..] {
                [dir] if !dir.is_empty() && !dir.starts_with("--") => {
                    Ok(Command::BootLook(dir.clone()))
                }
                _ => Err("--boot-look takes one directory".into()),
            }
        }
        Some("--preview") => {
            return match &args[1..] {
                [] => Ok(Command::Preview(None)),
                [flag, path] if flag == "--config-file" => Ok(Command::Preview(Some(path.clone()))),
                [one] => match one.strip_prefix("--config-file=") {
                    Some(path) if !path.is_empty() => Ok(Command::Preview(Some(path.to_string()))),
                    _ => Err(format!("--preview: unknown argument {one:?}")),
                },
                _ => Err("--preview takes only --config-file PATH".into()),
            }
        }
        _ => {}
    }
    let mut reason = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--lock" => {}
            "--reason" => match rest.next() {
                Some(value) => reason = Some(value.clone()),
                None => {
                    eprintln!("nirulock: --reason needs a value; locking without pause music");
                    reason = Some(String::new());
                }
            },
            other => match other.strip_prefix("--reason=") {
                Some(value) => reason = Some(value.to_string()),
                None => return Err(format!("unknown argument {other:?}")),
            },
        }
    }
    Ok(Command::Lock(reason))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match parse_args(&args) {
        Ok(command) => command,
        Err(e) => {
            eprintln!("nirulock: {e}\n{USAGE}");
            std::process::exit(2)
        }
    };
    match command {
        Command::Version => println!("NIRULOCK {}", env!("CARGO_PKG_VERSION")),
        Command::Help => println!("{USAGE}"),
        Command::CheckPassword => std::process::exit(check_password()),
        Command::BootLook(dir) => std::process::exit(boot_look(std::path::Path::new(&dir))),
        Command::Preview(path) => std::process::exit(preview_here(path.as_deref())),
        Command::Config => {
            // Exits 1 when a key has a value that cannot be used: a lock
            // started with this file would use that key's default.
            let (c, report) = config::Config::load_checked();
            println!("{}", c.describe());
            if !report.ignored.is_empty() {
                println!("unknown keys (ignored): {}", report.ignored.join(", "));
            }
            let path = config::config_file();
            for problem in &report.problems {
                eprintln!("nirulock: {}: {problem}", path.display());
            }
            if !report.problems.is_empty() {
                std::process::exit(1)
            }
        }
        Command::Lock(arg) if std::env::var_os(SUPERVISED_ENV).is_none() => {
            std::process::exit(supervise(lock_reason(arg.as_deref())))
        }
        Command::Lock(arg) => {
            // The supervised locker: the marker is not passed on.
            // Still single-threaded here.
            std::env::remove_var(SUPERVISED_ENV);
            // Started as /proc/self/exe, so the kernel named it "exe":
            // `pgrep -x nirulock` and ps should see the lock by its name.
            // SAFETY: PR_SET_NAME reads a NUL-terminated string.
            unsafe {
                libc::prctl(libc::PR_SET_NAME, b"nirulock\0".as_ptr(), 0, 0, 0);
            }
            let code = lock_here(lock_reason(arg.as_deref()));
            if code != 0 {
                std::process::exit(code)
            }
        }
    }
}

/// `--check-password`: one line from standard input, checked with PAM for
/// the account of this process. The buffer is wiped; nothing is logged.
fn check_password() -> i32 {
    use std::io::Read;
    use zeroize::Zeroize;
    let user = match pam::current_user() {
        Ok(user) => user,
        Err(e) => {
            eprintln!("nirulock: {e}");
            return 2;
        }
    };
    let mut raw = Vec::with_capacity(512);
    let read = std::io::stdin().take(4096).read_to_end(&mut raw);
    if read.is_err() {
        raw.zeroize();
        eprintln!("nirulock: cannot read the password");
        return 2;
    }
    let end = raw.iter().position(|b| *b == b'\n').unwrap_or(raw.len());
    let mut line = raw[..end].to_vec();
    raw.zeroize();
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    let code = match std::str::from_utf8(&line) {
        Ok("") => 1,
        Ok(password) => match pam::authenticate(&user, password) {
            Ok(outcome) if outcome.accepted => 0,
            Ok(outcome) => {
                if let Some(message) = outcome.message {
                    eprintln!("nirulock: {message}");
                }
                1
            }
            Err(e) => {
                eprintln!("nirulock: {e}");
                2
            }
        },
        Err(_) => 1,
    };
    line.zeroize();
    code
}

/// Set in the locker the supervisor starts; the locker itself never sees it
/// as a request (the value is only a marker).
const SUPERVISED_ENV: &str = "NIRULOCK_SUPERVISED";

/// The locker restarts at most this often within [`RESTART_WINDOW`]: a lock
/// that cannot stay up is not retried in a tight loop.
const RESTART_LIMIT: usize = 5;
const RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(60);
/// After a crash the X server may still hold the dead lock's grabs for a
/// moment, so a lock that cannot start is retried this often, 100 ms apart.
const RECOVERY_TRIES: u32 = 30;

/// The locker's pid, for the signal handler that passes polite signals on.
static LOCKER: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

extern "C" fn pass_signal_on(signal: libc::c_int) {
    let pid = LOCKER.load(std::sync::atomic::Ordering::SeqCst);
    if pid > 0 {
        // SAFETY: kill is async-signal-safe.
        unsafe {
            libc::kill(pid, signal);
        }
    }
}

/// How a locker run ended.
#[derive(Debug, PartialEq, Eq)]
enum Ended {
    /// Unlocked, failed to start, or asked to stop: the supervisor ends too,
    /// with this exit code.
    Done(i32),
    /// Crashed while it may have been locking: lock again.
    Crashed(String),
}

/// A panic (exit 101, or an abort) or a fatal signal is a crash. SIGTERM,
/// SIGINT and SIGHUP are someone asking the lock to end, as before.
fn ended(code: Option<i32>, signal: Option<i32>) -> Ended {
    match (code, signal) {
        (Some(101), _) => Ended::Crashed("panicked".into()),
        (Some(code), _) => Ended::Done(code),
        (None, Some(signal))
            if [
                libc::SIGSEGV,
                libc::SIGBUS,
                libc::SIGILL,
                libc::SIGFPE,
                libc::SIGABRT,
                libc::SIGKILL,
                libc::SIGTRAP,
            ]
            .contains(&signal) =>
        {
            Ended::Crashed(format!("was killed by signal {signal}"))
        }
        (None, Some(signal)) => Ended::Done(128 + signal),
        (None, None) => Ended::Done(1),
    }
}

/// Run the lock in a child process and lock again if it crashes, so a bug
/// or the OOM killer never leaves the desktop open. A normal unlock, a lock
/// that could not start (another lock holds the keyboard, no display) and
/// SIGTERM, SIGINT or SIGHUP end the supervisor with the locker's status.
/// The locker dies with the supervisor, so killing `nirulock` still ends the
/// lock as before.
fn supervise(reason: reason::Reason) -> i32 {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    // SAFETY: installing a handler that only calls kill(2).
    unsafe {
        for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::signal(signal, pass_signal_on as *const () as libc::sighandler_t);
        }
    }
    // SAFETY: getpid has no preconditions.
    let parent = unsafe { libc::getpid() };
    let mut restarts: Vec<std::time::Instant> = Vec::new();
    let mut reason = reason;
    // Tries left for a lock that could not start right after a crash.
    let mut recovering = 0;
    loop {
        // /proc/self/exe still runs this build after an update replaced the
        // file on disk.
        let mut command = std::process::Command::new("/proc/self/exe");
        command
            .arg0("nirulock")
            .arg(format!(
                "--reason={}",
                if reason == reason::Reason::Unspecified {
                    ""
                } else {
                    reason.name()
                }
            ))
            .env(SUPERVISED_ENV, "1");
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM, 0, 0, 0) != 0
                    || libc::getppid() != parent
                {
                    libc::_exit(127);
                }
                Ok(())
            });
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                // Without a child, lock in this process as before.
                eprintln!("nirulock: cannot start the supervised lock ({e}); locking directly");
                return lock_here(reason);
            }
        };
        LOCKER.store(child.id() as i32, std::sync::atomic::Ordering::SeqCst);
        let status = loop {
            match child.wait() {
                Ok(status) => break status,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    eprintln!("nirulock: lost the lock process: {e}");
                    return 1;
                }
            }
        };
        LOCKER.store(0, std::sync::atomic::Ordering::SeqCst);
        match ended(status.code(), status.signal()) {
            // Right after a crash, a lock that could not start (the old grab
            // is still held) is tried again; the user wanted a lock.
            Ended::Done(code) if code != 0 && code < 128 && recovering > 0 => {
                recovering -= 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Ended::Done(code) => return code,
            Ended::Crashed(how) => {
                let now = std::time::Instant::now();
                restarts.retain(|at| now.duration_since(*at) < RESTART_WINDOW);
                if restarts.len() >= RESTART_LIMIT {
                    eprintln!(
                        "nirulock: the lock {how} {RESTART_LIMIT} times within a minute; giving up"
                    );
                    return 1;
                }
                restarts.push(now);
                recovering = RECOVERY_TRIES;
                eprintln!("nirulock: the lock {how}; locking again");
                // The new lock is a quiet one: no pause music a second time.
                reason = reason::Reason::Unspecified;
            }
        }
    }
}

/// `--preview`: the layout in an ordinary window. Never a lock: it is not
/// supervised, takes no grab and checks no password.
fn preview_here(path: Option<&str>) -> i32 {
    let (cfg, report) = match path {
        Some(path) => config::Config::load_checked_from(std::path::Path::new(path), false),
        None => config::Config::load_checked(),
    };
    if !report.problems.is_empty() {
        let shown = path.map_or_else(
            || config::config_file().display().to_string(),
            str::to_string,
        );
        for problem in &report.problems {
            eprintln!("nirulock: {shown}: {problem}");
        }
        return 2;
    }
    match Lock::preview(cfg) {
        Ok(mut lock) => match lock.run() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("nirulock: preview: {e}");
                1
            }
        },
        Err(e) => {
            eprintln!("nirulock: preview: {e}");
            1
        }
    }
}

/// The lock in this process (the supervised child, or the fallback).
fn lock_here(reason: reason::Reason) -> i32 {
    match Lock::new(reason) {
        Ok(mut lock) => {
            if let Err(e) = lock.run() {
                let _ = lock.tell_wm_locked(false);
                eprintln!("nirulock: {e}");
                drop(lock);
                return 1;
            }
            0
        }
        Err(e) => {
            eprintln!("nirulock: {e}");
            1
        }
    }
}

/// The reason from the command line or the environment. The variable is
/// removed so that nothing the lock starts (CAVA, the player) inherits it.
fn lock_reason(arg: Option<&str>) -> reason::Reason {
    let env = std::env::var(reason::ENV).ok();
    // Still single-threaded here: no other thread reads the environment.
    std::env::remove_var(reason::ENV);
    reason::Reason::resolve(arg, env.as_deref())
}

#[cfg(test)]
mod supervisor_tests {
    use super::{ended, Ended};

    #[test]
    fn crashes_lock_again_and_everything_else_ends_the_supervisor() {
        assert_eq!(ended(Some(0), None), Ended::Done(0));
        assert_eq!(ended(Some(1), None), Ended::Done(1));
        assert!(matches!(ended(Some(101), None), Ended::Crashed(_)));
        for signal in [libc::SIGSEGV, libc::SIGABRT, libc::SIGKILL, libc::SIGBUS] {
            assert!(matches!(ended(None, Some(signal)), Ended::Crashed(_)));
        }
        assert_eq!(
            ended(None, Some(libc::SIGTERM)),
            Ended::Done(128 + libc::SIGTERM)
        );
        assert_eq!(
            ended(None, Some(libc::SIGINT)),
            Ended::Done(128 + libc::SIGINT)
        );
        assert_eq!(
            ended(None, Some(libc::SIGHUP)),
            Ended::Done(128 + libc::SIGHUP)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn the_command_line_names_the_reason() {
        assert_eq!(parse_args(&args(&[])), Ok(Command::Lock(None)));
        assert_eq!(parse_args(&args(&["--lock"])), Ok(Command::Lock(None)));
        assert_eq!(
            parse_args(&args(&["--reason", "manual"])),
            Ok(Command::Lock(Some("manual".into())))
        );
        assert_eq!(
            parse_args(&args(&["--lock", "--reason=idle"])),
            Ok(Command::Lock(Some("idle".into())))
        );
        assert_eq!(parse_args(&args(&["--version"])), Ok(Command::Version));
        assert_eq!(parse_args(&args(&["--config"])), Ok(Command::Config));
        assert_eq!(
            parse_args(&args(&["--boot-look", "/tmp/look"])),
            Ok(Command::BootLook("/tmp/look".into()))
        );
        assert!(parse_args(&args(&["--boot-look"])).is_err());
        assert!(parse_args(&args(&["--boot-look", "a", "b"])).is_err());
        assert_eq!(parse_args(&args(&["--help"])), Ok(Command::Help));
        assert_eq!(
            parse_args(&args(&["--check-password"])),
            Ok(Command::CheckPassword)
        );
        assert!(parse_args(&args(&["--check-password", "--lock"])).is_err());
        assert!(parse_args(&args(&["--unlock"])).is_err());
    }

    #[test]
    fn the_preview_is_its_own_command_and_never_a_lock() {
        assert_eq!(
            parse_args(&args(&["--preview"])),
            Ok(Command::Preview(None))
        );
        assert_eq!(
            parse_args(&args(&["--preview", "--config-file", "/tmp/x.toml"])),
            Ok(Command::Preview(Some("/tmp/x.toml".into())))
        );
        assert_eq!(
            parse_args(&args(&["--preview", "--config-file=/tmp/y.toml"])),
            Ok(Command::Preview(Some("/tmp/y.toml".into())))
        );
        assert!(parse_args(&args(&["--preview", "--config-file"])).is_err());
        assert!(parse_args(&args(&["--preview", "--lock"])).is_err());
        assert!(parse_args(&args(&["--preview", "--reason", "idle"])).is_err());
        // Only as the first argument: a lock's arguments never contain it.
        assert!(parse_args(&args(&["--lock", "--preview"])).is_err());
    }

    #[test]
    fn a_reason_without_a_value_still_locks() {
        // Unspecified, so the music stays off; the lock itself starts.
        let command = parse_args(&args(&["--reason"])).unwrap();
        assert_eq!(command, Command::Lock(Some(String::new())));
        let Command::Lock(arg) = command else {
            unreachable!()
        };
        assert_eq!(
            reason::Reason::resolve(arg.as_deref(), Some("manual")),
            reason::Reason::Unspecified
        );
    }

    #[test]
    fn pulse_echo_hides_the_length() {
        let short = echo(config::Echo::Pulse, 3, 5);
        let long = echo(config::Echo::Pulse, 40, 5);
        assert_eq!(short, long);
        assert_eq!(short.chars().count(), PULSE_CELLS);
        assert_eq!(short.matches('*').count(), 1);
        assert_eq!(echo(config::Echo::Pulse, 0, 5), "");
        assert_eq!(echo(config::Echo::Count, 3, 5), "***");
    }

    #[test]
    fn the_pulse_moves_on_every_key() {
        let mut pulse = 0;
        let mut rng = seed();
        let mut seen = [false; PULSE_CELLS];
        for _ in 0..200 {
            let next = next_pulse(pulse, &mut rng);
            assert_ne!(next, pulse);
            assert!(next < PULSE_CELLS);
            seen[next] = true;
            pulse = next;
        }
        assert!(seen.iter().all(|s| *s), "some cells are never lit");
    }

    #[test]
    fn failed_attempts_are_counted_in_words() {
        assert_eq!(failed_text(1), "1 failed attempt");
        assert_eq!(failed_text(2), "2 failed attempts");
        assert_eq!(WRONG_FEEDBACK, Duration::from_secs(2));
    }
}
