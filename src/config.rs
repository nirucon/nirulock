//! `~/.config/niruui/lock.toml`
//!
//! The NIRU desktop programs share one directory for their settings so they
//! can be found in one place, but each program has its own file and never
//! reads the others'. That means installing one, two or all of them is fine.

use crate::{palette, Result};
use std::path::Path;

pub const DEFAULT_PATH: &str = "lock.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Minimal,
    Terminal,
    Runic,
    Corner,
    Cava,
    /// "NIRUX ascii": the NIRUX banner typed out, the prompt below.
    Ascii,
    /// NIRUX ascii with the spectrum under it while music plays.
    AsciiCava,
    /// A C64 demo: a chunky pixel logo over raster bars, a sine scroller.
    Demo,
    /// An arcade cabinet in attract mode: NIRUX RAID plays itself.
    Attract,
    /// A C64 loading screen of Erik Satie, with his Gymnopedie.
    Satie,
    /// A 1950s radio broadcast: Jussi Björling, with O helga natt.
    Jussi,
    /// NIRUX BBS: a dial-up bulletin board in ANSI art.
    Bbs,
    /// The NIRUX intrusion console: a retro hacker's terminal.
    Hacker,
    /// A 1970s hi-fi rack: VU needles on NIRUAUVI's levels, a cassette.
    Hifi,
    /// A split-flap board: away since, now playing, next event, a quote.
    Board,
    /// A 1940s film noir room: rain on the window, a typed quote.
    Noir,
    /// NIRUX haxxrain: binary rain behind the chrome NIRUX logo.
    Haxxrain,
    /// NIRUX haxxrain calm: haxxrain without the decoded bands (default
    /// since 0.50.0).
    HaxxrainCalm,
    /// NIRUX afkclock: a big segment clock in dim phosphor, the time away
    /// under it, the logo and the prompt as `haxxrain-calm` has them.
    AfkClock,
    /// NIRUX ready: an 8-bit start screen, the password asked as a BASIC
    /// prompt (`nirukit::retro::ready`).
    Ready,
}

impl Layout {
    /// The layouts drawn through the haxxrain path (`haxxrain`,
    /// `haxxrain-calm`, `afkclock` and `ready`): silent, a scene per
    /// monitor, what changed put on the screen through MIT-SHM.
    pub fn is_haxxrain(self) -> bool {
        matches!(
            self,
            Self::Haxxrain | Self::HaxxrainCalm | Self::AfkClock | Self::Ready
        )
    }

    /// The layouts that draw the NIRUX banner.
    pub fn is_ascii(self) -> bool {
        matches!(self, Self::Ascii | Self::AsciiCava)
    }

    /// The layouts with a spectrum or quote panel. `demo` has none of its
    /// own, but its scroller carries the quotes and it flashes to the
    /// spectrum.
    pub fn has_panel(self) -> bool {
        matches!(
            self,
            Self::Cava
                | Self::AsciiCava
                | Self::Demo
                | Self::Attract
                | Self::Satie
                | Self::Jussi
                | Self::Bbs
                | Self::Hacker
        )
    }

    /// The layouts drawn by NIRUKIT's scenes that keep themselves still
    /// (rather than becoming `minimal`) on the battery saver.
    pub fn keeps_still(self) -> bool {
        matches!(
            self,
            Self::Hifi
                | Self::Board
                | Self::Noir
                | Self::Haxxrain
                | Self::HaxxrainCalm
                | Self::AfkClock
                | Self::Ready
        )
    }

    /// The layouts that animate and so follow the display power.
    pub fn animates(self) -> bool {
        matches!(
            self,
            Self::Ascii
                | Self::AsciiCava
                | Self::Demo
                | Self::Attract
                | Self::Satie
                | Self::Jussi
                | Self::Bbs
                | Self::Hacker
                | Self::Hifi
                | Self::Board
                | Self::Noir
                | Self::Haxxrain
                | Self::HaxxrainCalm
                | Self::AfkClock
                | Self::Ready
        )
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "minimal" => Some(Self::Minimal),
            "terminal" => Some(Self::Terminal),
            "runic" => Some(Self::Runic),
            "corner" => Some(Self::Corner),
            "cava" => Some(Self::Cava),
            "ascii" => Some(Self::Ascii),
            "ascii-cava" => Some(Self::AsciiCava),
            "demo" => Some(Self::Demo),
            "attract" => Some(Self::Attract),
            "satie" => Some(Self::Satie),
            "jussi" => Some(Self::Jussi),
            "bbs" => Some(Self::Bbs),
            "hacker" => Some(Self::Hacker),
            "hifi" => Some(Self::Hifi),
            "board" => Some(Self::Board),
            "noir" => Some(Self::Noir),
            "haxxrain" => Some(Self::Haxxrain),
            "haxxrain-calm" => Some(Self::HaxxrainCalm),
            "afkclock" => Some(Self::AfkClock),
            "ready" => Some(Self::Ready),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "minimal",
            Self::Terminal => "terminal",
            Self::Runic => "runic",
            Self::Corner => "corner",
            Self::Cava => "cava",
            Self::Ascii => "ascii",
            Self::AsciiCava => "ascii-cava",
            Self::Demo => "demo",
            Self::Attract => "attract",
            Self::Satie => "satie",
            Self::Jussi => "jussi",
            Self::Bbs => "bbs",
            Self::Hacker => "hacker",
            Self::Hifi => "hifi",
            Self::Board => "board",
            Self::Noir => "noir",
            Self::Haxxrain => "haxxrain",
            Self::HaxxrainCalm => "haxxrain-calm",
            Self::AfkClock => "afkclock",
            Self::Ready => "ready",
        }
    }
}

/// How the prompt echoes the password entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Echo {
    /// One `*` per character (the default and the earlier behaviour).
    Count,
    /// A fixed-width indicator that moves on every key and never shows the
    /// length.
    Pulse,
}

impl Echo {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "count" => Some(Self::Count),
            "pulse" => Some(Self::Pulse),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Pulse => "pulse",
        }
    }
}

/// The shared screensaver settings, the same file `niruwm/preferences.rs`
/// reads for the idle ladder.
///
/// niruwm draws its own lock screen when the session uses the suite's window
/// manager instead of niruidle. Reading the same numbers means changing the
/// lock delay once changes it everywhere.
pub const LADDER_PATH: &str = "screensaver.toml";
/// The appearance contract's default `warning` colour.
pub const DEFAULT_WARNING: u32 = 0xd7b36a;

#[derive(Clone, Debug)]
pub struct Config {
    pub font_path: Option<String>,
    pub rune_font_path: Option<String>,
    /// The `runic` layout carves a Hávamál stanza in Nirufont Elderfuthark
    /// Carved over its Latin text (plain text without that font). On by
    /// default; false keeps the rune row ornament.
    pub quote_runes: bool,
    pub font_size: f32,
    pub layout: Layout,
    /// Draw the CAVA spectrum in the `cava` layout.
    pub visualizer: bool,
    /// What the `cava` layout's panel shows: `auto` (the spectrum while
    /// music plays, quotes otherwise), `cava`, `quotes` or `none`.
    /// `visualizer = false` without `visual` means `none`.
    pub visual: crate::visual::Mode,
    /// Where the spectrum comes from: `auto` (NIRUAUVI's shared service
    /// when it is installed, else CAVA), `niruauvi` or `cava`.
    pub spectrum_source: nirukit::retro::cava::Source,
    /// How NIRUAUVI's spectrum moves: `calm` (default), `balanced` or
    /// `direct`. CAVA keeps its own smoothing.
    pub spectrum_smoothing: nirukit::retro::cava::Smoothing,
    /// Patterns of the quote collections to show (`quotes`), default `*`.
    pub quotes: Vec<String>,
    pub palette: palette::Palette,
    /// Colour of failure feedback. Kept out of `Palette`, which is shared
    /// with NIRUSCREENSAVER: the appearance contract's `warning`, or
    /// `[palette] warning` in lock.toml.
    pub warning: u32,
    pub prompt_echo: Echo,
    /// Deprecated compatibility input. Never used to dismiss a lock.
    pub lock_timeout_minutes: u64,
    /// Draw the machine's hostname under the clock. Off by default, so a
    /// locked screen in a shared place does not name the machine.
    pub show_hostname: bool,
    /// On battery (NIRUWM's frugal mode, `_NIRUX_FRUGAL` = "1" on the root),
    /// show a still scene ([`Config::make_frugal`]). Off by default: the
    /// chosen look runs on battery as it does on the charger.
    pub battery_saver: bool,
    /// `[pause_music]`: NIRUX music or SID tunes while locked (on by default, for manual locks).
    pub pause_music: crate::music::Settings,
    /// `[motion] reduced` in the appearance contract: layouts that animate
    /// keep still (the `bbs` layout shows its board at once).
    pub reduced_motion: bool,
    /// `[board]`: the split-flap board.
    pub board: Board,
    /// `[noir]`: the film noir room.
    pub noir: Noir,
    /// `[afkclock]`: the afkclock layout's style and time away.
    pub afkclock: crate::afkclock::Settings,
    /// `[ready]`: the ready layout's colours, border, CRT and lines.
    pub ready: nirukit::retro::ready::Settings,
    /// The time away ("afk 12 min") in the layouts with a prompt block.
    /// On by default; false leaves that row empty.
    pub show_afk: bool,
    /// The layouts' own switches (`[ascii]`, `[hacker]`, `[bbs]`,
    /// `[jussi]`, `[satie]`): each layout's current look by default.
    pub variants: Variants,
}

/// The per-layout switches of lock.toml. Every one is on by default, which
/// is each layout's look as it always was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Variants {
    /// `[ascii] scanlines`: dark scanlines through a large banner.
    pub ascii_scanlines: bool,
    /// `[hacker] scanlines`: every second screen line a little darker.
    pub hacker_scanlines: bool,
    /// `[hacker] boot`: the console boots before its panes open.
    pub hacker_boot: bool,
    /// `[bbs] dial`: the modem dials and the board comes in at line speed.
    pub bbs_dial: bool,
    /// `[bbs] redial`: the line drops every five minutes and is called again.
    pub bbs_redial: bool,
    /// `[jussi] retune`: the radio tunes in again every five minutes.
    pub jussi_retune: bool,
    /// `[satie] reload`: the picture loads again every five minutes.
    pub satie_reload: bool,
}

impl Default for Variants {
    fn default() -> Self {
        Self {
            ascii_scanlines: true,
            hacker_scanlines: true,
            hacker_boot: true,
            bbs_dial: true,
            bbs_redial: true,
            jussi_retune: true,
            satie_reload: true,
        }
    }
}

/// The tables of [`Variants`] and their keys, in the order of the fields.
const VARIANT_TABLES: &[(&str, &[&str])] = &[
    ("ascii", &["scanlines"]),
    ("hacker", &["scanlines", "boot"]),
    ("bbs", &["dial", "redial"]),
    ("jussi", &["retune"]),
    ("satie", &["reload"]),
];

impl Variants {
    /// Read the per-layout tables. A bad value keeps its default and is
    /// reported; an unknown key is reported and ignored.
    fn from_value(v: &toml::Value, check: &mut Check) -> Self {
        let mut on = Vec::new();
        for (name, keys) in VARIANT_TABLES {
            let table = match v.get(*name) {
                None => None,
                Some(x) => match x.as_table() {
                    Some(t) => Some(t),
                    None => {
                        check.bad(name, x, &format!("must be a table ([{name}])"));
                        None
                    }
                },
            };
            if let Some(t) = table {
                for key in t.keys() {
                    if !keys.contains(&key.as_str()) {
                        check.problems.push(format!(
                            "{name}.{key}: unknown key (known: {})",
                            keys.join(", ")
                        ));
                    }
                }
            }
            for key in *keys {
                let value = table.and_then(|t| t.get(*key));
                on.push(match value {
                    None => true,
                    Some(x) => match x.as_bool() {
                        Some(b) => b,
                        None => {
                            check.bad(&format!("{name}.{key}"), x, "must be true or false");
                            true
                        }
                    },
                });
            }
        }
        Self {
            ascii_scanlines: on[0],
            hacker_scanlines: on[1],
            hacker_boot: on[2],
            bbs_dial: on[3],
            bbs_redial: on[4],
            jussi_retune: on[5],
            satie_reload: on[6],
        }
    }

    /// The switches that are off, for `--config`.
    fn describe(&self) -> String {
        let off: Vec<&str> = [
            (self.ascii_scanlines, "ascii.scanlines"),
            (self.hacker_scanlines, "hacker.scanlines"),
            (self.hacker_boot, "hacker.boot"),
            (self.bbs_dial, "bbs.dial"),
            (self.bbs_redial, "bbs.redial"),
            (self.jussi_retune, "jussi.retune"),
            (self.satie_reload, "satie.reload"),
        ]
        .iter()
        .filter(|(on, _)| !on)
        .map(|(_, name)| *name)
        .collect();
        if off.is_empty() {
            "all on".into()
        } else {
            format!("off: {}", off.join(", "))
        }
    }
}

/// `[board]` in lock.toml.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    /// Show meeting titles and track names. Off by default: the board then
    /// shows only times and generic words ("MEETING 14:00", "MUSIC
    /// PLAYING").
    pub show_details: bool,
    /// The flaps rattle when they fall. Off by default.
    pub flap_sound: bool,
}

/// `[noir]` in lock.toml.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Noir {
    /// A quiet rain loop while locked, for the lock reasons in
    /// `[pause_music] on`. Off by default: the room is silent.
    pub rain_sound: bool,
}

/// The booleans of `[name]`: each key must be one of `keys` and a boolean.
fn flags(v: &toml::Value, name: &str, keys: &[&str]) -> Result<Vec<Option<bool>>> {
    let Some(table) = v.get(name) else {
        return Ok(vec![None; keys.len()]);
    };
    let table = table
        .as_table()
        .ok_or_else(|| format!("[{name}] must be a table"))?;
    for (key, value) in table {
        if !keys.contains(&key.as_str()) {
            return Err(format!("[{name}] has no key {key} (known: {})", keys.join(", ")).into());
        }
        if !value.is_bool() {
            return Err(format!("[{name}] {key} must be true or false").into());
        }
    }
    Ok(keys
        .iter()
        .map(|k| table.get(*k).and_then(toml::Value::as_bool))
        .collect())
}

/// What `Config::load_checked` found wrong with lock.toml.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    /// Keys with a value that cannot be used, each as
    /// `key = value: what is allowed`. Each such key uses its default.
    pub problems: Vec<String>,
    /// Keys NIRULOCK does not know; they are ignored.
    pub ignored: Vec<String>,
}

/// Every top-level key of lock.toml.
const KNOWN_KEYS: &[&str] = &[
    "lock_timeout_minutes",
    "font_path",
    "font_size",
    "layout",
    "prompt_echo",
    "visualizer",
    "visual",
    "spectrum_source",
    "spectrum_smoothing",
    "quotes",
    "rune_font_path",
    "quote_runes",
    "show_hostname",
    "battery_saver",
    "pause_music",
    "board",
    "noir",
    "afkclock",
    "ready",
    "show_afk",
    "ascii",
    "hacker",
    "bbs",
    "jussi",
    "satie",
    "palette",
];

const PALETTE_KEYS: &[&str] = &[
    "background",
    "foreground",
    "muted",
    "border",
    "focus",
    "warning",
];

const LAYOUTS: &str = "must be ascii-cava, ascii, demo, attract, satie, jussi, bbs, hacker, hifi, board, noir, haxxrain, haxxrain-calm, afkclock, ready, cava, minimal, terminal, runic or corner";

/// A number, written with or without a decimal point.
fn number(x: &toml::Value) -> Option<f64> {
    x.as_float().or_else(|| x.as_integer().map(|n| n as f64))
}

/// A value as it is written in the file, shortened for a message.
fn shown(x: &toml::Value) -> String {
    let text = x.to_string().replace('\n', " ");
    if text.chars().count() > 60 {
        format!("{}...", text.chars().take(57).collect::<String>())
    } else {
        text
    }
}

#[derive(Default)]
struct Check {
    problems: Vec<String>,
    ignored: Vec<String>,
}

impl Check {
    fn bad(&mut self, key: &str, value: &toml::Value, allowed: &str) {
        self.problems
            .push(format!("{key} = {}: {allowed}", shown(value)));
    }

    fn bad_text(&mut self, key: &str, value: Option<&toml::Value>, allowed: &str) {
        match value {
            Some(value) => self.bad(key, value, allowed),
            None => self.problems.push(format!("{key}: {allowed}")),
        }
    }

    fn string<'a>(&mut self, v: &'a toml::Value, key: &str) -> Option<&'a str> {
        let x = v.get(key)?;
        let s = x.as_str();
        if s.is_none() {
            self.bad(key, x, "must be a string in quotes");
        }
        s
    }

    fn boolean(&mut self, v: &toml::Value, key: &str) -> Option<bool> {
        let x = v.get(key)?;
        let b = x.as_bool();
        if b.is_none() {
            self.bad(key, x, "must be true or false");
        }
        b
    }
}

/// The built-in suite themes, for a component that does not carry the
/// theme files itself. Only the text colours are used: the lock screen keeps an
/// opaque black background so nothing behind it can show through.
fn builtin_palette(name: &str) -> Option<palette::Palette> {
    let (foreground, muted, border, focus) = match name {
        "niru-noir" => (0xe5e5e5, 0xa8a8a8, 0x2a2a2d, 0x5a5a60),
        "niru-nord" => (0xeceff4, 0x9aa5b1, 0x3b4252, 0x88c0d0),
        "niru-satie" => (0xdedad4, 0x8f8b86, 0x2a2724, 0xb08d7d),
        "niru-jussi-salvia-nocturne" => (0xe4ddc7, 0xa2aa94, 0x344438, 0xa8ba8c),
        "niru-carl-larsson" => (0x3b3228, 0x7d6f5f, 0xd8cdbb, 0xa63d2f),
        "niru-forest-vigil" => (0xd8ded2, 0x96a292, 0x2b362c, 0x8aa87e),
        "niru-blood-of-urdr" => (0xe8d6cf, 0xb09a92, 0x3a1d1b, 0xc96050),
        "niru-root-and-stone" => (0xeadfd2, 0xb5a08c, 0x3a2a1e, 0xc19768),
        "niru-blue-horizon" => (0xdce6eb, 0x93a6b2, 0x243846, 0x86aec8),
        "niru-the-norns" => (0xece9e4, 0xa6a19b, 0x3b3936, 0xc9c2b9),
        "niru-winter-nights" => (0xead9c3, 0xb9aa9a, 0x4e5157, 0xd8c4aa),
        _ => return None,
    };
    Some(palette::Palette {
        background: 0x000000,
        foreground,
        muted,
        border,
        focus,
    })
}

/// Versioned appearance contract. Invalid input is ignored; the working theme
/// stays in effect. The lock always renders on opaque black.
fn appearance_value(base: &Path) -> Option<toml::Value> {
    let path = base.join("niruwm/appearance.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            eprintln!("nirulock: {}: {e}", path.display());
            return None;
        }
    };
    let value: toml::Value = match text.parse() {
        Ok(value) => value,
        Err(e) => {
            eprintln!("nirulock: {}: {e}", path.display());
            return None;
        }
    };
    if value.get("schema").and_then(|v| v.as_integer()) != Some(1) {
        eprintln!(
            "nirulock: {}: unsupported appearance schema",
            path.display()
        );
        return None;
    }
    if let Some(colors) = value.get("colors") {
        let Some(colors) = colors.as_table() else {
            eprintln!("nirulock: {}: colors must be a table", path.display());
            return None;
        };
        for colour in colors.values() {
            let Some(text) = colour.as_str() else {
                eprintln!("nirulock: {}: colours must be strings", path.display());
                return None;
            };
            if palette::parse_hex(text).is_none() {
                eprintln!("nirulock: {}: invalid colour {text:?}", path.display());
                return None;
            }
        }
    }
    if let Some(size) = value.get("font").and_then(|font| font.get("size")) {
        if !size
            .as_float()
            .is_some_and(|size| size.is_finite() && size > 0.0)
        {
            eprintln!("nirulock: {}: font.size must be positive", path.display());
            return None;
        }
    }
    Some(value)
}

/// `[motion] reduced` of the appearance contract.
fn reduced_motion(appearance: &toml::Value) -> Option<bool> {
    appearance.get("motion")?.get("reduced")?.as_bool()
}

fn appearance_colour(appearance: &toml::Value, key: &str) -> Option<String> {
    appearance
        .get("colors")?
        .get(key)?
        .as_str()
        .map(str::to_string)
}

/// Read the suite's selected theme without requiring it to exist.
///
/// A user theme in `~/.config/niruwm/themes/NAME.toml` wins over the built-in
/// palette, exactly as it does in NIRUWM and NIRUBAR. The background stays
/// black for the locker; only the content colours follow the theme.
fn suite_palette_from(base: &Path) -> Option<palette::Palette> {
    let config = std::fs::read_to_string(base.join("niruwm/config.toml")).ok()?;
    let value: toml::Value = config.parse().ok()?;
    let name = value
        .get("theme")
        .and_then(|v| v.as_str())
        .unwrap_or("niru-noir");
    let file = base.join("niruwm/themes").join(format!("{name}.toml"));
    if !file.exists() {
        if let Some(appearance) = appearance_value(base) {
            let mut result = builtin_palette(name).unwrap_or_default();
            result.background = 0x000000;
            for (field, key) in [
                (&mut result.foreground, "foreground"),
                (&mut result.muted, "muted"),
                (&mut result.border, "border"),
                (&mut result.focus, "focus"),
            ] {
                if let Some(colour) =
                    appearance_colour(&appearance, key).and_then(|s| palette::parse_hex(&s))
                {
                    *field = colour;
                }
            }
            return Some(result);
        }
    }
    if let Ok(text) = std::fs::read_to_string(&file) {
        if let Ok(theme) = text.parse::<toml::Value>() {
            let mut result = builtin_palette(name).unwrap_or_default();
            result.background = 0x000000;
            let get = |field: &str, fallback: u32| {
                theme
                    .get(field)
                    .and_then(|v| v.as_str())
                    .and_then(palette::parse_hex)
                    .unwrap_or(fallback)
            };
            result.foreground = get("foreground", result.foreground);
            result.muted = get("muted", result.muted);
            result.border = get("border", result.border);
            result.focus = get("focus", result.focus);
            return Some(result);
        }
    }
    builtin_palette(name)
}

fn config_home() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        })
}

fn suite_palette() -> Option<palette::Palette> {
    suite_palette_from(&config_home())
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font_path: None,
            rune_font_path: None,
            quote_runes: true,
            font_size: 22.0,
            layout: Layout::HaxxrainCalm,
            visualizer: true,
            visual: crate::visual::Mode::Auto,
            spectrum_source: nirukit::retro::cava::Source::Auto,
            spectrum_smoothing: nirukit::retro::cava::Smoothing::Calm,
            quotes: crate::quotes::all(),
            palette: palette::Palette::default(),
            warning: DEFAULT_WARNING,
            prompt_echo: Echo::Count,
            lock_timeout_minutes: 0,
            show_hostname: false,
            battery_saver: false,
            pause_music: crate::music::Settings::default(),
            reduced_motion: false,
            board: Board::default(),
            noir: Noir::default(),
            afkclock: crate::afkclock::Settings::default(),
            ready: nirukit::retro::ready::Settings::default(),
            show_afk: true,
            variants: Variants::default(),
        }
    }
}

pub fn config_file() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
        });
    base.join("niruui").join(DEFAULT_PATH)
}

fn ladder_file() -> std::path::PathBuf {
    config_file().with_file_name(LADDER_PATH)
}

/// `lock_timeout_minutes` from the shared ladder, when it is readable.
fn ladder_timeout() -> Option<u64> {
    let text = std::fs::read_to_string(ladder_file()).ok()?;
    let v: toml::Value = text.parse().ok()?;
    v.get("lock_timeout_minutes")?
        .as_integer()
        .filter(|n| *n >= 0)
        .map(|n| n as u64)
}

impl Config {
    /// The configuration at a HiDPI scale (`nirukit::look::scale`): the
    /// text grows with it; at 1 nothing changes.
    pub fn scaled(mut self, scale: f32) -> Self {
        if (scale - 1.0).abs() < 0.001 {
            return self;
        }
        self.font_size = (self.font_size * scale).clamp(8.0, 400.0);
        self
    }

    /// The settings for a lock screen. Never fails: a missing, unreadable or
    /// damaged file, or a key with a value that cannot be used, must never
    /// keep the screen unlocked. Each bad key falls back to its default, the
    /// other keys still apply, and every problem is said on stderr.
    pub fn load() -> Result<Self> {
        let (cfg, report) = Self::load_checked();
        let path = config_file();
        for problem in &report.problems {
            eprintln!("nirulock: {}: {problem}; using the default", path.display());
        }
        Ok(cfg)
    }

    /// The settings and what is wrong with the file, for `--config`.
    pub fn load_checked() -> (Self, Report) {
        Self::load_checked_from(&config_file(), true)
    }

    /// The settings in `path` (`nirulock --preview --config-file PATH`) and
    /// what is wrong with them. A missing file is the defaults only when
    /// `missing_ok`.
    pub fn load_checked_from(path: &std::path::Path, missing_ok: bool) -> (Self, Report) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if missing_ok && e.kind() == std::io::ErrorKind::NotFound => {
                let empty = toml::Value::Table(Default::default());
                return Self::checked(&empty, suite_palette());
            }
            Err(e) => {
                return (
                    Self::default(),
                    Report {
                        problems: vec![format!("cannot be read ({e}); every key")],
                        ignored: Vec::new(),
                    },
                )
            }
        };
        match text.parse::<toml::Value>() {
            Ok(value) => Self::checked(&value, suite_palette()),
            Err(e) => (
                Self::default(),
                Report {
                    problems: vec![format!(
                        "is not valid TOML ({}); every key",
                        e.to_string().trim().replace('\n', " ")
                    )],
                    ignored: Vec::new(),
                },
            ),
        }
    }

    /// The first problem as an error, for tests.
    #[cfg(test)]
    fn from_value(v: &toml::Value) -> Result<Self> {
        let (cfg, report) = Self::checked(v, None);
        match report.problems.into_iter().next() {
            Some(problem) => Err(problem.into()),
            None => Ok(cfg),
        }
    }

    /// Read every key of a parsed file. A key whose value is wrong keeps its
    /// default and is reported with its value and what is allowed; unknown
    /// keys are ignored and listed.
    fn checked(v: &toml::Value, suite: Option<palette::Palette>) -> (Self, Report) {
        let mut cfg = Self::default();
        let mut check = Check::default();
        if let Some(suite) = suite {
            cfg.palette = suite;
        }
        if let Some(table) = v.as_table() {
            for key in table.keys() {
                if !KNOWN_KEYS.contains(&key.as_str()) {
                    check.ignored.push(key.clone());
                }
            }
        }
        // The shared ladder wins over the built-in five minutes; lock.toml may
        // still override it below.
        if let Some(n) = ladder_timeout() {
            cfg.lock_timeout_minutes = n;
        }
        if let Some(x) = v.get("lock_timeout_minutes") {
            match x.as_integer().filter(|n| *n >= 0) {
                Some(n) => cfg.lock_timeout_minutes = n as u64,
                None => check.bad(
                    "lock_timeout_minutes",
                    x,
                    "must be a whole number, 0 or more",
                ),
            }
        }
        if let Some(t) = check.string(v, "font_path") {
            cfg.font_path = Some(t.to_string());
        }
        if let Some(x) = v.get("layout") {
            match x.as_str().and_then(Layout::parse) {
                Some(layout) => cfg.layout = layout,
                None => check.bad("layout", x, LAYOUTS),
            }
        }
        if let Some(x) = v.get("prompt_echo") {
            match x.as_str().and_then(Echo::parse) {
                Some(echo) => cfg.prompt_echo = echo,
                None => check.bad("prompt_echo", x, "must be count or pulse"),
            }
        }
        if let Some(enabled) = check.boolean(v, "visualizer") {
            cfg.visualizer = enabled;
            if !enabled {
                cfg.visual = crate::visual::Mode::None;
            }
        }
        if let Some(x) = v.get("visual") {
            match x.as_str().and_then(crate::visual::Mode::parse) {
                Some(mode) => cfg.visual = mode,
                None => check.bad("visual", x, "must be auto, music, cava, quotes or none"),
            }
        }
        if let Some(x) = v.get("spectrum_source") {
            match x.as_str().and_then(nirukit::retro::cava::Source::parse) {
                Some(source) => cfg.spectrum_source = source,
                None => check.bad("spectrum_source", x, "must be auto, niruauvi or cava"),
            }
        }
        if let Some(x) = v.get("spectrum_smoothing") {
            match x.as_str().and_then(nirukit::retro::cava::Smoothing::parse) {
                Some(m) => cfg.spectrum_smoothing = m,
                None => check.bad("spectrum_smoothing", x, "must be calm, balanced or direct"),
            }
        }
        if let Some(quotes) = v.get("quotes") {
            match crate::quotes::patterns(quotes) {
                Ok(patterns) => cfg.quotes = patterns,
                Err(e) => check.bad("quotes", quotes, &e.to_string()),
            }
        }
        if let Some(t) = check.string(v, "rune_font_path") {
            cfg.rune_font_path = Some(t.to_string());
        }
        let mut font_size_set = false;
        if let Some(x) = v.get("font_size") {
            match number(x).filter(|n| (8.0..=400.0).contains(n)) {
                Some(n) => {
                    cfg.font_size = n as f32;
                    font_size_set = true;
                }
                None => check.bad("font_size", x, "must be a number from 8 to 400"),
            }
        }
        if let Some(enabled) = check.boolean(v, "quote_runes") {
            cfg.quote_runes = enabled;
        }
        if let Some(enabled) = check.boolean(v, "show_hostname") {
            cfg.show_hostname = enabled;
        }
        if let Some(enabled) = check.boolean(v, "battery_saver") {
            cfg.battery_saver = enabled;
        }
        if let Some(table) = v.get("pause_music") {
            match crate::music::Settings::from_value(table) {
                Ok(settings) => cfg.pause_music = settings,
                Err(e) => check.bad("pause_music", table, &e.to_string()),
            }
        }
        match flags(v, "board", &["show_details", "flap_sound"]) {
            Ok(board) => {
                cfg.board.show_details = board[0].unwrap_or(false);
                cfg.board.flap_sound = board[1].unwrap_or(false);
            }
            Err(e) => check.bad_text("board", v.get("board"), &e.to_string()),
        }
        match flags(v, "noir", &["rain_sound"]) {
            Ok(noir) => cfg.noir.rain_sound = noir[0].unwrap_or(false),
            Err(e) => check.bad_text("noir", v.get("noir"), &e.to_string()),
        }
        let (afkclock, problems) = crate::afkclock::Settings::from_value(v);
        cfg.afkclock = afkclock;
        check.problems.extend(problems);
        let (ready, problems) = nirukit::retro::ready::Settings::from_value(v);
        cfg.ready = ready;
        check.problems.extend(problems);
        if let Some(enabled) = check.boolean(v, "show_afk") {
            cfg.show_afk = enabled;
        }
        cfg.variants = Variants::from_value(v, &mut check);
        let mut explicit_warning = false;
        if let Some(x) = v.get("palette") {
            match x.as_table() {
                Some(t) => {
                    let mut colour = |name: &str, current: &mut u32| {
                        let Some(value) = t.get(name) else {
                            return false;
                        };
                        match value.as_str().and_then(palette::parse_hex) {
                            Some(c) => {
                                *current = c;
                                true
                            }
                            None => {
                                check.bad(
                                    &format!("palette.{name}"),
                                    value,
                                    "must be a colour like \"e5e5e5\" or \"#e5e5e5\"",
                                );
                                false
                            }
                        }
                    };
                    explicit_warning = colour("warning", &mut cfg.warning);
                    let mut p = cfg.palette.clone();
                    colour("background", &mut p.background);
                    colour("foreground", &mut p.foreground);
                    colour("muted", &mut p.muted);
                    colour("border", &mut p.border);
                    colour("focus", &mut p.focus);
                    cfg.palette = p;
                    for key in t.keys() {
                        if !PALETTE_KEYS.contains(&key.as_str()) {
                            check.ignored.push(format!("palette.{key}"));
                        }
                    }
                }
                None => check.bad("palette", x, "must be a table ([palette])"),
            }
        }
        if let Some(appearance) = appearance_value(&config_home()) {
            if !explicit_warning {
                if let Some(colour) =
                    appearance_colour(&appearance, "warning").and_then(|s| palette::parse_hex(&s))
                {
                    cfg.warning = colour;
                }
            }
            if !font_size_set {
                if let Some(size) = appearance
                    .get("font")
                    .and_then(|font| font.get("size"))
                    .and_then(number)
                    .filter(|n| (8.0..=400.0).contains(n))
                {
                    cfg.font_size = size as f32;
                }
            }
            if let Some(reduced) = reduced_motion(&appearance) {
                cfg.reduced_motion = reduced;
            }
            if cfg.font_path.is_none() {
                if let Some(path) = appearance
                    .get("font")
                    .and_then(|font| font.get("path"))
                    .and_then(|path| path.as_str())
                {
                    cfg.font_path = Some(path.to_string());
                }
            }
        }
        (
            cfg,
            Report {
                problems: check.problems,
                ignored: check.ignored,
            },
        )
    }

    /// What the panel shows. In `ascii-cava`, `auto` means the spectrum
    /// while music plays and nothing otherwise: the banner already fills the
    /// screen, so no quote competes with it.
    /// Frugal mode (on battery, only with `battery_saver = true`): a still
    /// scene. The clock layouts stay as
    /// chosen, and so do `hifi`, `board` and `noir`, which keep still; any
    /// other animated one (the demos, the radio, the BBS, the banners, the
    /// spectrum) becomes `minimal`. No spectrum or quote panel, and reduced
    /// motion.
    pub fn make_frugal(&mut self) {
        if !self.layout.keeps_still()
            && !matches!(
                self.layout,
                Layout::Minimal | Layout::Terminal | Layout::Runic | Layout::Corner
            )
        {
            self.layout = Layout::Minimal;
        }
        self.visual = crate::visual::Mode::None;
        self.reduced_motion = true;
    }

    /// The preview is silent: no spectrum (CAVA would listen), quotes in
    /// the `cava` layout's panel instead; no pause music.
    pub fn for_preview(mut self) -> Self {
        use crate::visual::Mode;
        if matches!(self.visual, Mode::Auto | Mode::Cava | Mode::Music) {
            self.visual = if self.layout == Layout::Cava {
                Mode::Quotes
            } else {
                Mode::None
            };
        }
        self.pause_music.enabled = false;
        self.noir.rain_sound = false;
        self.board.flap_sound = false;
        self
    }

    pub fn panel_mode(&self) -> crate::visual::Mode {
        if self.layout == Layout::AsciiCava && self.visual == crate::visual::Mode::Auto {
            crate::visual::Mode::Music
        } else {
            self.visual
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "config: {}\nfont size: {}\nfont: {}\nlayout: {}\nprompt echo: {}\nvisualizer: {}\nvisual: {}\nquotes: {}\nrune font: {}\nquote runes: {}\nautomatic unlock: never\nlegacy lock_timeout_minutes: {} (ignored)\nshow hostname: {}\nbattery saver: {}\nafkclock: {}, time away {}\nready: {} palette, {} border, crt {}, logo {}, time away {}, real figures {}\ntime away (prompt layouts): {}\nlayout switches: {}\npause music: {}",
            config_file().display(),
            self.font_size,
            self.font_path.as_deref().unwrap_or("auto"),
            self.layout.as_str(),
            self.prompt_echo.as_str(),
            if self.visualizer { "on" } else { "off" },
            self.panel_mode().as_str(),
            self.quotes.join(", "),
            self.rune_font_path.as_deref().unwrap_or("auto"),
            if self.quote_runes { "on" } else { "off" },
            self.lock_timeout_minutes,
            if self.show_hostname { "on" } else { "off" },
            if self.battery_saver { "on" } else { "off" },
            self.afkclock.style.as_str(),
            if self.afkclock.afk { "on" } else { "off" },
            self.ready.palette.as_str(),
            self.ready.border.as_str(),
            self.ready.crt.as_str(),
            if self.ready.logo { "on" } else { "off" },
            if self.ready.afk { "on" } else { "off" },
            if self.ready.real_figures { "on" } else { "off" },
            if self.show_afk { "on" } else { "off" },
            self.variants.describe(),
            self.pause_music.describe(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_switches_default_on_and_read_their_tables() {
        let c = Config::default();
        assert_eq!(c.variants, Variants::default());
        assert!(c.show_afk);
        let v: toml::Value = "show_afk = false\n[ascii]\nscanlines = false\n[hacker]\nscanlines = false\nboot = false\n[bbs]\ndial = false\nredial = false\n[jussi]\nretune = false\n[satie]\nreload = false\n".parse().unwrap();
        let c = Config::from_value(&v).unwrap();
        assert!(!c.show_afk);
        assert_eq!(
            c.variants,
            Variants {
                ascii_scanlines: false,
                hacker_scanlines: false,
                hacker_boot: false,
                bbs_dial: false,
                bbs_redial: false,
                jussi_retune: false,
                satie_reload: false,
            }
        );
        assert!(c
            .describe()
            .contains("off: ascii.scanlines, hacker.scanlines"));
    }

    #[test]
    fn a_bad_layout_switch_keeps_its_default_and_the_others() {
        let v: toml::Value = "[hacker]\nscanlines = \"no\"\nboot = false\nspeed = 3\n[bbs]\nredial = false\nsatie = 1\n".parse().unwrap();
        let (c, report) = Config::checked(&v, None);
        assert!(c.variants.hacker_scanlines);
        assert!(!c.variants.hacker_boot);
        assert!(!c.variants.bbs_redial);
        assert!(c.variants.bbs_dial);
        assert!(report
            .problems
            .iter()
            .any(|p| p.starts_with("hacker.scanlines = \"no\"")));
        assert!(report
            .problems
            .iter()
            .any(|p| p.starts_with("hacker.speed: unknown key")));
        assert!(report
            .problems
            .iter()
            .any(|p| p.starts_with("bbs.satie: unknown key")));
        let v: toml::Value = "jussi = true\n".parse().unwrap();
        let (c, report) = Config::checked(&v, None);
        assert!(c.variants.jussi_retune);
        assert!(report.problems[0].starts_with("jussi = true: must be a table"));
        let v: toml::Value = "show_afk = 1\n".parse().unwrap();
        let (c, report) = Config::checked(&v, None);
        assert!(c.show_afk);
        assert_eq!(report.problems.len(), 1);
    }

    #[test]
    fn the_preview_is_silent() {
        let mut c = Config {
            layout: Layout::Cava,
            ..Config::default()
        };
        c.pause_music.enabled = true;
        c.noir.rain_sound = true;
        c.board.flap_sound = true;
        let p = c.clone().for_preview();
        assert_eq!(p.visual, crate::visual::Mode::Quotes);
        assert!(!p.pause_music.enabled && !p.noir.rain_sound && !p.board.flap_sound);
        let p = Config::default().for_preview();
        assert_eq!(p.visual, crate::visual::Mode::None);
        let quiet = Config {
            visual: crate::visual::Mode::Quotes,
            ..Config::default()
        };
        assert_eq!(quiet.for_preview().visual, crate::visual::Mode::Quotes);
    }

    #[test]
    fn a_preview_config_file_must_exist() {
        let (_, report) =
            Config::load_checked_from(std::path::Path::new("/nonexistent/lock.toml"), false);
        assert!(report.problems[0].starts_with("cannot be read"));
    }

    #[test]
    fn defaults_are_sane() {
        let c = Config::default();
        assert_eq!(c.font_size, 22.0);
        assert_eq!(c.layout, Layout::HaxxrainCalm);
        assert!(c.visualizer);
    }

    #[test]
    fn spectrum_smoothing_defaults_to_calm_and_is_checked() {
        use nirukit::retro::cava::Smoothing;
        assert_eq!(Config::default().spectrum_smoothing, Smoothing::Calm);
        let c = |text: &str| Config::from_value(&text.parse().unwrap());
        for (text, want) in [
            ("calm", Smoothing::Calm),
            ("Balanced", Smoothing::Balanced),
            ("direct", Smoothing::Direct),
        ] {
            let got = c(&format!("spectrum_smoothing = \"{text}\"")).unwrap();
            assert_eq!(got.spectrum_smoothing, want);
        }
        assert!(c("spectrum_smoothing = \"jumpy\"").is_err());
    }

    #[test]
    fn visualizer_can_be_turned_off() {
        let v: toml::Value = "visualizer = false".parse().unwrap();
        let c = Config::from_value(&v).unwrap();
        assert!(!c.visualizer);
    }

    #[test]
    fn visual_defaults_to_auto_and_follows_the_old_switch() {
        use crate::visual::Mode;
        assert_eq!(Config::default().visual, Mode::Auto);
        let c = |text: &str| Config::from_value(&text.parse().unwrap());
        assert_eq!(c("visual = \"cava\"").unwrap().visual, Mode::Cava);
        assert_eq!(c("visual = \"quotes\"").unwrap().visual, Mode::Quotes);
        assert_eq!(c("visual = \"none\"").unwrap().visual, Mode::None);
        assert_eq!(c("visualizer = false").unwrap().visual, Mode::None);
        assert_eq!(c("visualizer = true").unwrap().visual, Mode::Auto);
        // An explicit visual wins over the old switch.
        let both = c("visualizer = false\nvisual = \"quotes\"").unwrap();
        assert_eq!(both.visual, Mode::Quotes);
        assert!(c("visual = \"loud\"").is_err());
    }

    #[test]
    fn quotes_selects_collections_by_pattern() {
        let c = |text: &str| Config::from_value(&text.parse().unwrap());
        assert_eq!(Config::default().quotes, ["*"]);
        assert_eq!(c("").unwrap().quotes, ["*"]);
        assert_eq!(c("quotes = \"stoic-*\"").unwrap().quotes, ["stoic-*"]);
        assert_eq!(
            c("quotes = [\"havamal-sv\", \"stoic-sv\"]").unwrap().quotes,
            ["havamal-sv", "stoic-sv"]
        );
        assert!(c("quotes = true").is_err());
        assert!(Config::default().describe().contains("\nquotes: *\n"));
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let v: toml::Value = "font_size = 18.0".parse().unwrap();
        let c = Config::from_value(&v).unwrap();
        assert_eq!(c.font_size, 18.0);
    }

    #[test]
    fn warning_colour_defaults_and_overrides() {
        let c = Config::from_value(&toml::Value::Table(Default::default())).unwrap();
        assert_eq!(c.warning, DEFAULT_WARNING);
        let v: toml::Value = "[palette]\nwarning = \"ff0000\"".parse().unwrap();
        assert_eq!(Config::from_value(&v).unwrap().warning, 0xff0000);
    }

    #[test]
    fn prompt_echo_defaults_to_count_and_accepts_pulse() {
        assert_eq!(Config::default().prompt_echo, Echo::Count);
        let v: toml::Value = "prompt_echo = \"pulse\"".parse().unwrap();
        assert_eq!(Config::from_value(&v).unwrap().prompt_echo, Echo::Pulse);
        let v: toml::Value = "prompt_echo = \"stars\"".parse().unwrap();
        assert!(Config::from_value(&v).is_err());
    }

    #[test]
    fn palette_overrides() {
        let v: toml::Value = "[palette]\nbackground = \"101010\"".parse().unwrap();
        let c = Config::from_value(&v).unwrap();
        assert_eq!(c.palette.background, 0x101010);
        assert_eq!(c.palette.foreground, 0xe5e5e5);
    }

    #[test]
    fn layouts_parse_and_unknown_is_rejected() {
        assert_eq!(Layout::parse("minimal"), Some(Layout::Minimal));
        assert_eq!(Layout::parse("TERMINAL"), Some(Layout::Terminal));
        assert_eq!(Layout::parse("runic"), Some(Layout::Runic));
        assert_eq!(Layout::parse("corner"), Some(Layout::Corner));
        assert_eq!(Layout::parse("CAVA"), Some(Layout::Cava));
        assert_eq!(Layout::parse("ascii"), Some(Layout::Ascii));
        assert_eq!(Layout::Ascii.as_str(), "ascii");
        assert_eq!(Layout::parse("ascii-cava"), Some(Layout::AsciiCava));
        assert_eq!(Layout::AsciiCava.as_str(), "ascii-cava");
        assert_eq!(Layout::parse("Demo"), Some(Layout::Demo));
        assert_eq!(Layout::Demo.as_str(), "demo");
        assert!(Layout::Demo.animates() && Layout::Demo.has_panel());
        assert!(!Layout::Demo.is_ascii());
        assert_eq!(Layout::parse(" ATTRACT "), Some(Layout::Attract));
        assert_eq!(Layout::Attract.as_str(), "attract");
        assert!(Layout::Attract.animates() && Layout::Attract.has_panel());
        assert!(!Layout::Attract.is_ascii());
        assert_eq!(Layout::parse("Satie"), Some(Layout::Satie));
        assert_eq!(Layout::Satie.as_str(), "satie");
        assert!(Layout::Satie.animates() && Layout::Satie.has_panel());
        assert_eq!(Layout::parse(" Jussi "), Some(Layout::Jussi));
        assert_eq!(Layout::Jussi.as_str(), "jussi");
        assert!(Layout::Jussi.animates() && Layout::Jussi.has_panel());
        assert!(!Layout::Jussi.is_ascii());
        assert_eq!(Layout::parse("BBS"), Some(Layout::Bbs));
        assert_eq!(Layout::Bbs.as_str(), "bbs");
        assert!(Layout::Bbs.animates() && Layout::Bbs.has_panel());
        assert!(!Layout::Bbs.is_ascii());
        assert_eq!(Layout::parse("Hacker"), Some(Layout::Hacker));
        assert_eq!(Layout::Hacker.as_str(), "hacker");
        assert!(Layout::Hacker.animates() && Layout::Hacker.has_panel());
        assert!(!Layout::Hacker.is_ascii());
        assert!(Layout::parse("noir-ish").is_none());
        assert_eq!(Layout::parse(" HaxxRain "), Some(Layout::Haxxrain));
        assert_eq!(Layout::Haxxrain.as_str(), "haxxrain");
        assert!(Layout::Haxxrain.animates() && !Layout::Haxxrain.has_panel());
        assert!(Layout::Haxxrain.keeps_still() && !Layout::Haxxrain.is_ascii());
        assert_eq!(Layout::parse("haxxrain-calm"), Some(Layout::HaxxrainCalm));
        assert_eq!(Layout::HaxxrainCalm.as_str(), "haxxrain-calm");
        assert!(Layout::HaxxrainCalm.animates() && !Layout::HaxxrainCalm.has_panel());
        assert!(Layout::HaxxrainCalm.keeps_still() && Layout::HaxxrainCalm.is_haxxrain());
        assert!(Layout::Haxxrain.is_haxxrain() && !Layout::Noir.is_haxxrain());
        // The default is NIRUX haxxrain calm (0.50.0); demo is chosen in
        // lock.toml.
        let c = |text: &str| Config::from_value(&text.parse().unwrap());
        assert_eq!(c("").unwrap().layout, Layout::HaxxrainCalm);
        let demo = c("layout = \"demo\"").unwrap();
        assert_eq!(demo.layout, Layout::Demo);
        assert_eq!(demo.panel_mode(), crate::visual::Mode::Auto);
        assert!(demo.describe().contains("\nlayout: demo\n"));
        assert!(c("layout = \"attract\"")
            .unwrap()
            .describe()
            .contains("\nlayout: attract\n"));
        let err = c("layout = \"amiga\"").unwrap_err().to_string();
        assert!(
            err.contains("demo")
                && err.contains("attract")
                && err.contains("satie")
                && err.contains("jussi")
                && err.contains("bbs")
                && err.contains("hacker"),
            "{err}"
        );
    }

    #[test]
    fn battery_saver_is_opt_in() {
        assert!(!Config::default().battery_saver);
        let c = |text: &str| Config::from_value(&text.parse().unwrap()).unwrap();
        assert!(!c("").battery_saver);
        assert!(c("battery_saver = true").battery_saver);
        assert!(!c("battery_saver = false").battery_saver);
        // A value that is not a boolean is reported; the default applies.
        assert!(Config::from_value(&"battery_saver = \"yes\"".parse().unwrap()).is_err());
        assert!(Config::default()
            .describe()
            .contains("\nbattery saver: off\n"));
    }

    #[test]
    fn frugal_mode_keeps_the_scene_still() {
        let mut cfg = Config {
            layout: Layout::Demo,
            ..Config::default()
        };
        cfg.make_frugal();
        assert_eq!(cfg.layout, Layout::Minimal);
        assert_eq!(cfg.panel_mode(), crate::visual::Mode::None);
        assert!(cfg.reduced_motion);
        let mut corner = Config {
            layout: Layout::Corner,
            ..Config::default()
        };
        corner.make_frugal();
        assert_eq!(corner.layout, Layout::Corner);
        for layout in [Layout::Hifi, Layout::Board, Layout::Noir] {
            let mut cfg = Config {
                layout,
                ..Config::default()
            };
            cfg.make_frugal();
            assert_eq!(cfg.layout, layout, "kept, still");
            assert!(cfg.reduced_motion);
        }
    }

    #[test]
    fn hifi_board_and_noir_parse_with_private_quiet_defaults() {
        for (name, layout) in [
            ("hifi", Layout::Hifi),
            (" Board ", Layout::Board),
            ("NOIR", Layout::Noir),
        ] {
            assert_eq!(Layout::parse(name), Some(layout));
            assert_eq!(Layout::parse(layout.as_str()), Some(layout));
            assert!(layout.animates() && !layout.has_panel() && layout.keeps_still());
        }
        let cfg = Config::from_value(&"layout = \"board\"".parse().unwrap()).unwrap();
        assert_eq!(cfg.layout, Layout::Board);
        assert_eq!(
            cfg.board,
            Board {
                show_details: false,
                flap_sound: false
            }
        );
        assert_eq!(cfg.noir, Noir { rain_sound: false });
        let cfg = Config::from_value(
            &"[board]\nshow_details = true\nflap_sound = true\n[noir]\nrain_sound = true"
                .parse()
                .unwrap(),
        )
        .unwrap();
        assert!(cfg.board.show_details && cfg.board.flap_sound && cfg.noir.rain_sound);
        for bad in [
            "[board]\nshow_details = \"yes\"",
            "[board]\nshow_titles = true",
            "board = true",
            "[noir]\nrain = true",
        ] {
            let e = Config::from_value(&bad.parse().unwrap())
                .unwrap_err()
                .to_string();
            assert!(e.contains("board") || e.contains("noir"), "{bad}: {e}");
        }
        let e = Config::from_value(&"layout = \"disco\"".parse().unwrap())
            .unwrap_err()
            .to_string();
        assert!(e.contains("hifi, board, noir"), "{e}");
    }

    #[test]
    fn reduced_motion_comes_from_the_appearance_contract() {
        assert!(!Config::default().reduced_motion);
        let v = |text: &str| text.parse::<toml::Value>().unwrap();
        assert_eq!(
            reduced_motion(&v("schema = 1\n[motion]\nreduced = true")),
            Some(true)
        );
        assert_eq!(reduced_motion(&v("[motion]\nreduced = false")), Some(false));
        assert_eq!(reduced_motion(&v("[motion]\nreduced = \"yes\"")), None);
        assert_eq!(reduced_motion(&v("schema = 1")), None);
    }

    #[test]
    fn suite_theme_supplies_content_colours_but_never_the_background() {
        let dir = std::env::temp_dir().join(format!("lock-suite-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("niruwm/themes")).unwrap();
        std::fs::write(dir.join("niruwm/config.toml"), "theme = \"niru-satie\"\n").unwrap();
        let p = suite_palette_from(&dir).expect("built-in suite theme");
        assert_eq!(p.background, 0x000000, "the locker must stay opaque");
        assert_eq!(p.foreground, 0xdedad4);
        assert_eq!(p.focus, 0xb08d7d);
        std::fs::write(
            dir.join("niruwm/themes/niru-satie.toml"),
            "foreground = \"010203\"\nfocus = \"040506\"\n",
        )
        .unwrap();
        let p = suite_palette_from(&dir).expect("user suite theme");
        assert_eq!(p.foreground, 0x010203);
        assert_eq!(p.focus, 0x040506);
        assert_eq!(p.background, 0x000000);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pause_music_is_on_for_manual_locks_and_shuffled_by_default() {
        let d = Config::default();
        assert!(d.pause_music.enabled && d.pause_music.shuffle);
        assert_eq!(d.pause_music.on, [crate::reason::Reason::Manual]);
        assert!(d.describe().contains(
            "pause music: on for manual locks (folder ~/.local/share/nirux/music, shuffled,"
        ));
        let v: toml::Value = "[pause_music]\nenabled = false".parse().unwrap();
        assert!(Config::from_value(&v)
            .unwrap()
            .describe()
            .ends_with("pause music: off"));
        let v: toml::Value = "[pause_music]\nshuffle = false".parse().unwrap();
        let c = Config::from_value(&v).unwrap();
        assert!(c.pause_music.enabled && !c.pause_music.shuffle);
        assert_eq!(c.pause_music.folder, "~/.local/share/nirux/music");
        let v: toml::Value = "[pause_music]\ntrack_seconds = 0".parse().unwrap();
        assert!(Config::from_value(&v).is_err());
    }

    #[test]
    fn the_example_config_parses_and_matches_the_defaults() {
        let v: toml::Value = include_str!("../config.example.toml")
            .parse()
            .expect("config.example.toml is valid TOML");
        let c = Config::from_value(&v).expect("config.example.toml is valid");
        let d = Config::default();
        assert_eq!(c.layout, d.layout);
        assert_eq!(c.pause_music, d.pause_music);
        assert_eq!(c.prompt_echo, d.prompt_echo);
    }

    #[test]
    fn hostname_is_hidden_unless_asked_for() {
        assert!(!Config::default().show_hostname);
        let v: toml::Value = "show_hostname = true".parse().unwrap();
        assert!(Config::from_value(&v).unwrap().show_hostname);
    }

    #[test]
    fn quote_runes_is_on_unless_turned_off() {
        assert!(Config::default().quote_runes);
        let v: toml::Value = "quote_runes = false".parse().unwrap();
        assert!(!Config::from_value(&v).unwrap().quote_runes);
    }

    fn report(text: &str) -> (Config, Report) {
        Config::checked(&text.parse().unwrap(), None)
    }

    #[test]
    fn a_bad_value_names_key_value_and_what_is_allowed() {
        let (cfg, r) = report("layout = \"amiga\"\nfont_size = 18.0");
        assert_eq!(r.problems.len(), 1, "{r:?}");
        let p = &r.problems[0];
        assert!(
            p.starts_with("layout = \"amiga\": must be ascii-cava"),
            "{p}"
        );
        assert!(p.contains("hifi, board, noir"), "{p}");
        // Only the bad key falls back; the good one applies.
        assert_eq!(cfg.layout, Layout::HaxxrainCalm);
        assert_eq!(cfg.font_size, 18.0);
    }

    #[test]
    fn every_kind_of_bad_value_is_reported_and_defaulted() {
        let (cfg, r) = report(
            "layout = 3\nprompt_echo = \"stars\"\nvisual = \"loud\"\nvisualizer = \"no\"\n\
             spectrum_source = \"x\"\nspectrum_smoothing = \"jumpy\"\nfont_size = 2\n\
             font_path = 7\nshow_hostname = 1\nbattery_saver = \"yes\"\nquotes = true\n\
             lock_timeout_minutes = -1\n[palette]\nfocus = \"zz\"\nforeground = \"010203\"\n\
             [board]\nshow_titles = true\n[pause_music]\ntrack_seconds = 0\n",
        );
        let keys: Vec<&str> = r
            .problems
            .iter()
            .map(|p| {
                p.split(" = ")
                    .next()
                    .unwrap_or(p)
                    .split(':')
                    .next()
                    .unwrap()
            })
            .collect();
        for key in [
            "layout",
            "prompt_echo",
            "visual",
            "visualizer",
            "spectrum_source",
            "spectrum_smoothing",
            "font_size",
            "font_path",
            "show_hostname",
            "battery_saver",
            "quotes",
            "lock_timeout_minutes",
            "palette.focus",
            "board",
            "pause_music",
        ] {
            assert!(keys.contains(&key), "{key} not reported: {:?}", r.problems);
        }
        // The defaults of this host (its appearance contract may set a font).
        let (d, _) = report("");
        assert_eq!(cfg.layout, d.layout);
        assert_eq!(cfg.prompt_echo, d.prompt_echo);
        assert_eq!(cfg.visual, d.visual);
        assert_eq!(cfg.font_size, d.font_size);
        assert_eq!(cfg.font_path, d.font_path);
        assert_eq!(cfg.pause_music, d.pause_music);
        assert_eq!(cfg.palette.focus, d.palette.focus);
        assert_eq!(cfg.palette.foreground, 0x010203, "good keys still apply");
        assert!(
            r.problems
                .iter()
                .all(|p| p.contains("must") || p.contains("known:")),
            "{:?}",
            r.problems
        );
    }

    #[test]
    fn unknown_keys_are_ignored_and_listed() {
        let (_, r) = report("layuot = \"demo\"\n[palette]\nglow = \"ffffff\"");
        assert!(r.problems.is_empty(), "{r:?}");
        assert_eq!(r.ignored, ["layuot", "palette.glow"]);
    }

    #[test]
    fn integer_font_size_is_a_number() {
        assert_eq!(
            Config::from_value(&"font_size = 30".parse().unwrap())
                .unwrap()
                .font_size,
            30.0
        );
    }

    #[test]
    fn the_example_config_has_no_problems() {
        let (_, r) = report(include_str!("../config.example.toml"));
        assert_eq!(r, Report::default());
    }
}
