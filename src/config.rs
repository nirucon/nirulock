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
    /// NIRUX ascii with the spectrum under it while music plays (default).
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
}

impl Layout {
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
        matches!(self, Self::Hifi | Self::Board | Self::Noir)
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
            font_size: 22.0,
            layout: Layout::AsciiCava,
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
        }
    }
}

fn config_file() -> std::path::PathBuf {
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

    pub fn load() -> Result<Self> {
        let path = config_file();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let empty = toml::Value::Table(Default::default());
                return Self::from_value_with(&empty, suite_palette());
            }
            // An unreadable or damaged settings file must never keep the screen
            // unlocked. Defaults are good enough to show the lock screen, so
            // say what happened and carry on with them.
            Err(e) => {
                eprintln!("nirulock: {}: {e}; using defaults", path.display());
                return Ok(Self::default());
            }
        };
        let value: toml::Value = match text.parse() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("nirulock: {}: {e}; using defaults", path.display());
                return Ok(Self::default());
            }
        };
        match Self::from_value_with(&value, suite_palette()) {
            Ok(cfg) => Ok(cfg),
            Err(e) => {
                eprintln!("nirulock: {}: {e}; using defaults", path.display());
                Ok(Self::default())
            }
        }
    }

    #[cfg(test)]
    fn from_value(v: &toml::Value) -> Result<Self> {
        Self::from_value_with(v, None)
    }

    fn from_value_with(v: &toml::Value, suite: Option<palette::Palette>) -> Result<Self> {
        let mut cfg = Self::default();
        if let Some(suite) = suite {
            cfg.palette = suite;
        }
        // The shared ladder wins over the built-in five minutes; lock.toml may
        // still override it below.
        if let Some(n) = ladder_timeout() {
            cfg.lock_timeout_minutes = n;
        }
        if let Some(n) = v
            .get("lock_timeout_minutes")
            .and_then(|x| x.as_integer())
            .filter(|n| *n >= 0)
        {
            cfg.lock_timeout_minutes = n as u64;
        }
        if let Some(t) = v.get("font_path").and_then(|x| x.as_str()) {
            cfg.font_path = Some(t.to_string());
        }
        if let Some(layout) = v.get("layout").and_then(|x| x.as_str()) {
            cfg.layout = Layout::parse(layout).ok_or_else(|| {
                "layout must be ascii-cava, ascii, demo, attract, satie, jussi, bbs, hacker, hifi, board, noir, cava, minimal, terminal, runic or corner"
                    .to_string()
            })?;
        }
        if let Some(echo) = v.get("prompt_echo").and_then(|x| x.as_str()) {
            cfg.prompt_echo = Echo::parse(echo)
                .ok_or_else(|| "prompt_echo must be count or pulse".to_string())?;
        }
        if let Some(enabled) = v.get("visualizer").and_then(|x| x.as_bool()) {
            cfg.visualizer = enabled;
            if !enabled {
                cfg.visual = crate::visual::Mode::None;
            }
        }
        if let Some(visual) = v.get("visual").and_then(|x| x.as_str()) {
            cfg.visual = crate::visual::Mode::parse(visual)
                .ok_or_else(|| "visual must be auto, music, cava, quotes or none".to_string())?;
        }
        if let Some(src) = v.get("spectrum_source").and_then(|x| x.as_str()) {
            cfg.spectrum_source = nirukit::retro::cava::Source::parse(src)
                .ok_or_else(|| "spectrum_source must be auto, niruauvi or cava".to_string())?;
        }
        if let Some(m) = v.get("spectrum_smoothing").and_then(|x| x.as_str()) {
            cfg.spectrum_smoothing = nirukit::retro::cava::Smoothing::parse(m)
                .ok_or_else(|| "spectrum_smoothing must be calm, balanced or direct".to_string())?;
        }
        if let Some(quotes) = v.get("quotes") {
            cfg.quotes = crate::quotes::patterns(quotes)?;
        }
        if let Some(t) = v.get("rune_font_path").and_then(|x| x.as_str()) {
            cfg.rune_font_path = Some(t.to_string());
        }
        if let Some(n) = v.get("font_size").and_then(|x| x.as_float()) {
            cfg.font_size = n as f32;
        }
        if let Some(enabled) = v.get("show_hostname").and_then(|x| x.as_bool()) {
            cfg.show_hostname = enabled;
        }
        if let Some(enabled) = v.get("battery_saver").and_then(|x| x.as_bool()) {
            cfg.battery_saver = enabled;
        }
        if let Some(table) = v.get("pause_music") {
            cfg.pause_music = crate::music::Settings::from_value(table)?;
        }
        let board = flags(v, "board", &["show_details", "flap_sound"])?;
        cfg.board.show_details = board[0].unwrap_or(false);
        cfg.board.flap_sound = board[1].unwrap_or(false);
        cfg.noir.rain_sound = flags(v, "noir", &["rain_sound"])?[0].unwrap_or(false);
        if let Some(t) = v.get("palette").and_then(|x| x.as_table()) {
            let get = |name: &str, fallback: u32| -> u32 {
                t.get(name)
                    .and_then(|x| x.as_str())
                    .and_then(palette::parse_hex)
                    .unwrap_or(fallback)
            };
            cfg.warning = get("warning", cfg.warning);
            let d = cfg.palette.clone();
            cfg.palette = palette::Palette {
                background: get("background", d.background),
                foreground: get("foreground", d.foreground),
                muted: get("muted", d.muted),
                border: get("border", d.border),
                focus: get("focus", d.focus),
            };
        }
        if let Some(appearance) = appearance_value(&config_home()) {
            let explicit = v
                .get("palette")
                .and_then(|p| p.get("warning"))
                .and_then(|w| w.as_str())
                .and_then(palette::parse_hex);
            if explicit.is_none() {
                if let Some(colour) =
                    appearance_colour(&appearance, "warning").and_then(|s| palette::parse_hex(&s))
                {
                    cfg.warning = colour;
                }
            }
            if v.get("font_size").is_none() {
                if let Some(size) = appearance
                    .get("font")
                    .and_then(|font| font.get("size"))
                    .and_then(|size| size.as_float())
                {
                    cfg.font_size = size as f32;
                }
            }
            if let Some(reduced) = reduced_motion(&appearance) {
                cfg.reduced_motion = reduced;
            }
            if v.get("font_path").is_none() {
                if let Some(path) = appearance
                    .get("font")
                    .and_then(|font| font.get("path"))
                    .and_then(|path| path.as_str())
                {
                    cfg.font_path = Some(path.to_string());
                }
            }
        }
        if !(8.0..=400.0).contains(&cfg.font_size) {
            return Err("font_size out of range".into());
        }
        Ok(cfg)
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

    pub fn panel_mode(&self) -> crate::visual::Mode {
        if self.layout == Layout::AsciiCava && self.visual == crate::visual::Mode::Auto {
            crate::visual::Mode::Music
        } else {
            self.visual
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "config: {}\nfont size: {}\nfont: {}\nlayout: {}\nprompt echo: {}\nvisualizer: {}\nvisual: {}\nquotes: {}\nrune font: {}\nautomatic unlock: never\nlegacy lock_timeout_minutes: {} (ignored)\nshow hostname: {}\nbattery saver: {}\npause music: {}",
            config_file().display(),
            self.font_size,
            self.font_path.as_deref().unwrap_or("auto"),
            self.layout.as_str(),
            self.prompt_echo.as_str(),
            if self.visualizer { "on" } else { "off" },
            self.panel_mode().as_str(),
            self.quotes.join(", "),
            self.rune_font_path.as_deref().unwrap_or("auto"),
            self.lock_timeout_minutes,
            if self.show_hostname { "on" } else { "off" },
            if self.battery_saver { "on" } else { "off" },
            self.pause_music.describe(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let c = Config::default();
        assert_eq!(c.font_size, 22.0);
        assert_eq!(c.layout, Layout::AsciiCava);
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
        // The default stays NIRUX ascii; demo is chosen in lock.toml.
        let c = |text: &str| Config::from_value(&text.parse().unwrap());
        assert_eq!(c("").unwrap().layout, Layout::AsciiCava);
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
        // Like the other switches, a value that is not a boolean is ignored.
        assert!(!c("battery_saver = \"yes\"").battery_saver);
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
}
