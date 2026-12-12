//! Hávamál in runes: a Latin to Elder Futhark transliteration and the pool
//! of stanzas the `runic` layout carves.
//!
//! Shared verbatim between NIRULOCK and NIRUSCREENSAVER (`src/runes.rs` in
//! both); keep the twins in sync (`tests/twin-drift.sh` compares them when
//! both repositories are checked out side by side).
//!
//! The transliteration is a readable modern spelling in the 24 runes of the
//! Elder Futhark, not a reconstruction of Proto-Norse:
//!
//! | Rune | Letters                 | Rune | Letters            |
//! |------|-------------------------|------|--------------------|
//! | ᚠ    | f                       | ᛁ    | i, í, ì, î         |
//! | ᚢ    | u, ú, ü, y, ý, w¹       | ᛃ    | j                  |
//! | ᚦ    | th, þ, ð                | ᛇ    | ei                 |
//! | ᚨ    | a, á, à, â, å           | ᛈ    | p                  |
//! | ᚱ    | r                       | ᛉ    | z                  |
//! | ᚲ    | k, c, ck, q, (x = ᚲᛊ)   | ᛊ    | s                  |
//! | ᚷ    | g                       | ᛏ    | t                  |
//! | ᚹ    | v, w                    | ᛒ    | b                  |
//! | ᚺ    | h                       | ᛖ    | e, é, è, ê, ä, æ   |
//! | ᚾ    | n                       | ᛗ    | m                  |
//! | ᛚ    | l                       | ᛜ    | ng                 |
//! | ᛞ    | d                       | ᛟ    | o, ó, ò, ô, ö, ø, ǫ|
//!
//! ¹ `w` is ᚹ; only `y` and the u vowels are ᚢ.
//!
//! - Upper and lower case are the same rune.
//! - A doubled letter is carved once, as the rune carvers did (`alla` is
//!   ᚨᛚᚨ), also across a digraph (`thth` is one ᚦ).
//! - Words are separated by ᛫ (U+16EB). Spaces, digits and punctuation end a
//!   word; an apostrophe inside a word is dropped without ending it.
//! - Any other character (Greek, symbols, emoji) is dropped.

use nirukit::retro::{
    palette::Palette,
    quotes::{self, Quote},
    text::TextRenderer,
    Surface,
};

/// The word separator: the runic single punctuation (U+16EB).
pub const SEPARATOR: char = '\u{16EB}';

/// The default collections: Hávamál in every language, and the owner's own
/// `niru/quotes.txt` (the legacy single file) once edited.
pub const DEFAULT_PATTERNS: &[&str] = &["havamal-*", "quotes"];

/// How long one stanza stays before the next (the minute clock's redraw
/// picks the change up).
pub const STANZA_MINUTES: u64 = 5;

/// The rune or runes of one lower-case letter, or `None` to drop it.
fn rune(c: char) -> Option<&'static str> {
    Some(match c {
        'a' | 'á' | 'à' | 'â' | 'å' => "ᚨ",
        'b' => "ᛒ",
        'c' | 'k' | 'q' => "ᚲ",
        'd' => "ᛞ",
        'e' | 'é' | 'è' | 'ê' | 'ë' | 'ä' | 'æ' => "ᛖ",
        'f' => "ᚠ",
        'g' => "ᚷ",
        'h' => "ᚺ",
        'i' | 'í' | 'ì' | 'î' | 'ï' => "ᛁ",
        'j' => "ᛃ",
        'l' => "ᛚ",
        'm' => "ᛗ",
        'n' => "ᚾ",
        'o' | 'ó' | 'ò' | 'ô' | 'ö' | 'ø' | 'ǫ' | 'œ' => "ᛟ",
        'p' => "ᛈ",
        'r' => "ᚱ",
        's' | 'ß' => "ᛊ",
        't' => "ᛏ",
        'u' | 'ú' | 'ù' | 'û' | 'ü' | 'y' | 'ý' | 'ÿ' => "ᚢ",
        'v' | 'w' => "ᚹ",
        'x' => "ᚲᛊ",
        'z' => "ᛉ",
        'þ' | 'ð' => "ᚦ",
        _ => return None,
    })
}

/// The rune of a two-letter group (`th`, `ng`, `ei`, `ck`), if `a` and `b`
/// form one.
fn digraph(a: char, b: char) -> Option<&'static str> {
    Some(match (a, b) {
        ('t', 'h') => "ᚦ",
        ('n', 'g') => "ᛜ",
        ('e', 'i') => "ᛇ",
        ('c', 'k') => "ᚲ",
        _ => return None,
    })
}

/// True for a character that continues a word without being carved.
fn silent(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{00AD}')
}

/// One word (lower case, letters only) in runes, doubled runes carved once.
fn word(letters: &[char]) -> String {
    let mut out = String::new();
    let mut last: Option<char> = None;
    let mut i = 0;
    while i < letters.len() {
        let (runes, used) = match letters.get(i + 1).and_then(|b| digraph(letters[i], *b)) {
            Some(r) => (r, 2),
            None => (rune(letters[i]).unwrap_or(""), 1),
        };
        for r in runes.chars() {
            if last != Some(r) {
                out.push(r);
            }
            last = Some(r);
        }
        i += used;
    }
    out
}

/// `text` in Elder Futhark runes: words separated by ᛫, everything else
/// dropped. A line without a single letter gives an empty string.
pub fn transliterate(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut current: Vec<char> = Vec::new();
    let flush = |current: &mut Vec<char>, words: &mut Vec<String>| {
        let carved = word(current);
        if !carved.is_empty() {
            words.push(carved);
        }
        current.clear();
    };
    for c in text.chars().flat_map(char::to_lowercase) {
        if rune(c).is_some() {
            current.push(c);
        } else if silent(c) {
            continue;
        } else if c.is_alphabetic() {
            // A letter without a rune is dropped but does not split the word.
            continue;
        } else {
            flush(&mut current, &mut words);
        }
    }
    flush(&mut current, &mut words);
    let separator = SEPARATOR.to_string();
    words.join(&separator)
}

/// Every rune [`transliterate`] can produce, and the separator: a font must
/// hold them all to carve the stanzas.
pub fn alphabet() -> impl Iterator<Item = char> {
    "ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾᛁᛃᛇᛈᛉᛊᛏᛒᛖᛗᛚᛜᛞᛟ"
        .chars()
        .chain(std::iter::once(SEPARATOR))
}

/// The collections to carve: the user's `quotes` patterns that name Hávamál
/// or the legacy `quotes` file, else [`DEFAULT_PATTERNS`].
pub fn patterns(user: &[String]) -> Vec<String> {
    let chosen: Vec<String> = user
        .iter()
        .filter(|p| p.starts_with("havamal") || p.as_str() == "quotes")
        .cloned()
        .collect();
    if chosen.is_empty() {
        DEFAULT_PATTERNS.iter().map(|p| p.to_string()).collect()
    } else {
        chosen
    }
}

/// The stanzas: the built-in Hávamál at once, the owner's collections as
/// soon as the loader thread has read them (no file I/O on the caller's
/// thread).
pub struct Stanzas {
    pool: Vec<Quote>,
    loader: Option<quotes::Loader>,
    seed: usize,
}

impl Stanzas {
    pub fn new(user_patterns: &[String]) -> Self {
        let patterns = patterns(user_patterns);
        let mut pool = quotes::builtin(&patterns);
        if pool.is_empty() {
            pool = quotes::builtin(&["havamal-*".to_string()]);
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        Self {
            pool,
            loader: quotes::Loader::start(None, patterns),
            seed,
        }
    }

    /// A pool for tests and previews.
    #[cfg(test)]
    pub fn from_pool(pool: Vec<Quote>, seed: usize) -> Self {
        Self {
            pool,
            loader: None,
            seed,
        }
    }

    /// Take the loader's newest result, if any; never blocks.
    pub fn refresh(&mut self) {
        if let Some(pool) = self.loader.as_ref().and_then(quotes::Loader::take) {
            if !pool.is_empty() {
                self.pool = pool;
            }
        }
    }

    /// The stanza for `minutes` since the start: a new one every
    /// [`STANZA_MINUTES`], starting at a random place in the pool, skipping
    /// stanzas `fits` rejects. `None` when none fits.
    pub fn pick(&self, minutes: u64, mut fits: impl FnMut(&Quote) -> bool) -> Option<&Quote> {
        let n = self.pool.len();
        if n == 0 {
            return None;
        }
        let start = (self.seed + (minutes / STANZA_MINUTES) as usize) % n;
        (0..n)
            .map(|k| &self.pool[(start + k) % n])
            .find(|q| fits(q))
    }
}

/// Rough luma of a 0xRRGGBB colour, 0 to 255.
fn luma(rgb: u32) -> i32 {
    let (r, g, b) = ((rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff);
    ((r * 299 + g * 587 + b * 114) / 1000) as i32
}

/// The runes' colour: the border or focus colour, whichever stands out more
/// from the background (on a light theme too), or the text colour when
/// neither stands out enough to read (the dark themes' greys).
pub fn accent(pal: &Palette) -> u32 {
    let contrast = |c: u32| (luma(c) - luma(pal.background)).abs();
    let best = if contrast(pal.focus) >= contrast(pal.border) {
        pal.focus
    } else {
        pal.border
    };
    if contrast(best) >= 110 {
        best
    } else {
        pal.foreground
    }
}

/// The `runic` layout's stanza: the pool, the carved runes (Nirufont
/// Elderfuthark Carved, when installed) and the font of the Latin lines.
pub struct Carving {
    pub stanzas: Stanzas,
    /// `None` without Nirufont Elderfuthark Carved: the Latin text alone.
    pub carved: Option<TextRenderer>,
    pub latin: TextRenderer,
}

impl Carving {
    /// `carved` is kept only when it holds every rune of the
    /// transliteration.
    pub fn new(stanzas: Stanzas, carved: Option<TextRenderer>, latin: TextRenderer) -> Self {
        let carved = carved.filter(|c| alphabet().all(|r| c.has_glyph(r)));
        Self {
            stanzas,
            carved,
            latin,
        }
    }

    /// Height of `quote` as [`Carving::draw`] lays it out.
    fn height(&self, quote: &Quote) -> i32 {
        let latin = i32::from(self.latin.line_height());
        let rune = self
            .carved
            .as_ref()
            .map_or(0, |c| i32::from(c.line_height()));
        let gap = self.gap();
        let n = quote.lines.len() as i32;
        let by = quote.attribution.len() as i32;
        let source = if by > 0 { latin / 2 + by * latin } else { 0 };
        n * (rune + latin) + (n - 1).max(0) * gap + source
    }

    fn gap(&self) -> i32 {
        if self.carved.is_some() {
            i32::from(self.latin.line_height()) / 2
        } else {
            0
        }
    }

    /// Draw the stanza for `minutes` centred on `centre` between `top` and
    /// `bottom`, no line wider than `max_width`: each line carved in runes
    /// over its Latin text, or the Latin text alone without the carved
    /// font; the source below, muted. Nothing when no stanza fits; returns
    /// whether one was drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        surface: &impl Surface,
        centre: i16,
        top: i32,
        bottom: i32,
        max_width: i32,
        minutes: u64,
        pal: &Palette,
    ) -> nirukit::retro::Result<bool> {
        self.stanzas.refresh();
        let room = bottom - top;
        let Some(quote) =
            self.stanzas
                .pick(minutes, |q| {
                    self.height(q) <= room
                        && q.lines.iter().chain(&q.attribution).all(|l| {
                            i32::from(self.latin.width(l)) <= max_width
                                && self.carved.as_ref().is_none_or(|c| {
                                    i32::from(c.width(&transliterate(l))) <= max_width
                                })
                        })
                })
                .cloned()
        else {
            return Ok(false);
        };
        let clamp = |y: i32| y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
        let (c, gc, back, depth) = (
            surface.conn(),
            surface.gc(),
            surface.back(),
            surface.depth(),
        );
        let latin_h = i32::from(self.latin.line_height());
        let latin_ascent = i32::from(self.latin.ascent());
        let gap = self.gap();
        let mut y = top + (room - self.height(&quote)) / 2;
        let rune_colour = accent(pal);
        let latin_colour = if self.carved.is_some() {
            pal.muted
        } else {
            pal.foreground
        };
        for line in &quote.lines {
            if let Some(carved) = self.carved.as_mut() {
                let baseline = clamp(y + i32::from(carved.ascent()));
                let runes = transliterate(line);
                carved.draw_centred(
                    c,
                    gc,
                    back,
                    depth,
                    centre,
                    baseline,
                    &runes,
                    rune_colour,
                    pal.background,
                )?;
                y += i32::from(carved.line_height());
            }
            self.latin.draw_centred(
                c,
                gc,
                back,
                depth,
                centre,
                clamp(y + latin_ascent),
                line,
                latin_colour,
                pal.background,
            )?;
            y += latin_h + gap;
        }
        y += latin_h / 2 - gap;
        for by in &quote.attribution {
            self.latin.draw_centred(
                c,
                gc,
                back,
                depth,
                centre,
                clamp(y + latin_ascent),
                by,
                pal.muted,
                pal.background,
            )?;
            y += latin_h;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_the_table() {
        assert_eq!(transliterate("fuþark"), "ᚠᚢᚦᚨᚱᚲ");
        assert_eq!(transliterate("thing"), "ᚦᛁᛜ");
        assert_eq!(transliterate("Odin"), "ᛟᛞᛁᚾ");
        assert_eq!(transliterate("vin"), "ᚹᛁᚾ");
        assert_eq!(transliterate("wise"), "ᚹᛁᛊᛖ");
        assert_eq!(transliterate("zeal"), "ᛉᛖᚨᛚ");
        assert_eq!(transliterate("pjuxb"), "ᛈᛃᚢᚲᛊᛒ");
        assert_eq!(transliterate("ei"), "ᛇ");
        assert_eq!(transliterate("hm"), "ᚺᛗ");
        assert_eq!(transliterate("dag"), "ᛞᚨᚷ");
        assert_eq!(transliterate("cyklop"), "ᚲᚢᚲᛚᛟᛈ");
    }

    #[test]
    fn swedish_and_old_norse_letters() {
        assert_eq!(transliterate("Åsa"), "ᚨᛊᚨ");
        assert_eq!(transliterate("Ärlig Örn"), "ᛖᚱᛚᛁᚷ᛫ᛟᚱᚾ");
        assert_eq!(transliterate("Hávamál"), "ᚺᚨᚹᚨᛗᚨᛚ");
        assert_eq!(transliterate("óðinn"), "ᛟᚦᛁᚾ");
        assert_eq!(transliterate("æsir ø í ú é"), "ᛖᛊᛁᚱ᛫ᛟ᛫ᛁ᛫ᚢ᛫ᛖ");
        assert_eq!(transliterate("ÅÄÖ"), "ᚨᛖᛟ");
    }

    #[test]
    fn doubled_letters_are_carved_once() {
        assert_eq!(transliterate("alla"), "ᚨᛚᚨ");
        assert_eq!(transliterate("skarpt"), "ᛊᚲᚨᚱᛈᛏ");
        assert_eq!(transliterate("Ottar"), "ᛟᛏᚨᚱ");
        assert_eq!(transliterate("back"), "ᛒᚨᚲ");
    }

    #[test]
    fn words_and_punctuation() {
        assert_eq!(transliterate("Alla dörrar,"), "ᚨᛚᚨ᛫ᛞᛟᚱᚨᚱ");
        assert_eq!(transliterate("  a -- b...  "), "ᚨ᛫ᛒ");
        assert_eq!(transliterate("don't"), "ᛞᛟᚾᛏ");
        assert_eq!(transliterate("1913"), "");
        assert_eq!(transliterate("— Hávamál 1"), "ᚺᚨᚹᚨᛗᚨᛚ");
        assert_eq!(transliterate("λόγος ☺ ok"), "ᛟᚲ");
        assert_eq!(transliterate(""), "");
    }

    #[test]
    fn the_alphabet_covers_every_output() {
        let alphabet: Vec<char> = alphabet().collect();
        for quote in quotes::builtin(&["havamal-*".to_string()]) {
            for line in &quote.lines {
                for c in transliterate(line).chars() {
                    assert!(alphabet.contains(&c), "{c} from {line}");
                }
            }
        }
    }

    #[test]
    fn runes_stand_out_on_dark_and_light_themes() {
        let dark = Palette {
            background: 0x000000,
            foreground: 0xe5e5e5,
            border: 0x2a2a2d,
            focus: 0x5a5a60,
            ..Palette::default()
        };
        assert_eq!(accent(&dark), 0xe5e5e5);
        let nord = Palette {
            background: 0x000000,
            border: 0x3b4252,
            focus: 0x88c0d0,
            ..Palette::default()
        };
        assert_eq!(accent(&nord), 0x88c0d0);
        let light = Palette {
            background: 0xf2ece0,
            border: 0xd8cdbb,
            focus: 0xa63d2f,
            ..Palette::default()
        };
        assert_eq!(accent(&light), 0xa63d2f);
    }

    #[test]
    fn patterns_keep_only_havamal_and_the_legacy_file() {
        assert_eq!(patterns(&["*".into()]), vec!["havamal-*", "quotes"]);
        assert_eq!(
            patterns(&["havamal-sv".into(), "stoic-en".into()]),
            vec!["havamal-sv"]
        );
        assert_eq!(patterns(&["quotes".into()]), vec!["quotes"]);
    }

    #[test]
    fn pick_rotates_and_skips_what_does_not_fit() {
        let q = |s: &str| Quote {
            lines: vec![s.to_string()],
            attribution: Vec::new(),
        };
        let stanzas = Stanzas::from_pool(vec![q("a"), q("bb"), q("ccc")], 0);
        assert_eq!(stanzas.pick(0, |_| true).unwrap().lines[0], "a");
        assert_eq!(
            stanzas.pick(STANZA_MINUTES, |_| true).unwrap().lines[0],
            "bb"
        );
        assert_eq!(
            stanzas.pick(0, |q| q.lines[0].len() > 2).unwrap().lines[0],
            "ccc"
        );
        assert!(stanzas.pick(0, |_| false).is_none());
    }

    #[test]
    fn the_builtin_pool_is_havamal() {
        let stanzas = Stanzas::from_pool(quotes::builtin(&patterns(&[])), 0);
        let first = stanzas.pick(0, |_| true).expect("a stanza");
        assert!(first
            .attribution
            .iter()
            .any(|a| a.contains("Hávamál") || a.contains("Hovamol")));
    }
}
