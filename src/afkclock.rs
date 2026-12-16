//! NIRUX afkclock: a big segment clock in dim phosphor behind the chrome
//! NIRUX logo, the time away under it ("AFK 00:42"), and on the lock's
//! monitor the prompt as `haxxrain-calm` draws it.
//!
//! Shared verbatim between NIRULOCK and NIRUSCREENSAVER (`src/afkclock.rs`
//! in both); keep the twins in sync (`tests/twin-drift.sh` compares them
//! when both repositories are checked out side by side). This file only
//! draws into a picture; each program puts what changed on the screen.
//!
//! Styles: `vfd` (cyan green phosphor, the default), `amber`, `flip`
//! (split-flap cards that turn over when the minute changes) and `accent`
//! (the theme's accent). Everything still is drawn once: a minute redraws
//! the digits that changed, the colon's blink a small square twice a
//! second, the time away its line once a minute. With reduced motion the
//! colon stays lit and the cards change without turning, so the picture
//! changes only once a minute.

use nirukit::chrome::{self, mix, shade};
use nirukit::pixfont;
use nirukit::retro::haxxrain::{Colours, Prompt, Role, Tone};
use nirukit::retro::paint::{Img, Rect};

/// The flip of a card, seconds, and the frames a second while it turns.
pub const FLIP: f32 = 0.42;
pub const FLIP_FPS: f32 = 30.0;
/// The cursor's blink while typing, seconds a half period.
const BLINK: f32 = 0.53;
/// How much the digits lean (the top to the right).
const SLANT: f32 = 0.07;
/// The haze's levels, and how dark a scanline is.
const HAZE_STEPS: usize = 64;
const SCAN_DIM: f32 = 0.8;
/// The clock moves a few pixels this often (seconds), against burn-in.
const SHIFT_EVERY: u64 = 600;

/// The look of the digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    /// A vacuum fluorescent display: cyan green.
    #[default]
    Vfd,
    /// Amber phosphor.
    Amber,
    /// Split-flap cards.
    Flip,
    /// Phosphor in the theme's accent.
    Accent,
}

impl Style {
    /// Every style, in the order the settings list them.
    #[allow(dead_code)]
    pub const ALL: [Style; 4] = [Style::Vfd, Style::Amber, Style::Flip, Style::Accent];

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "vfd" => Some(Self::Vfd),
            "amber" => Some(Self::Amber),
            "flip" => Some(Self::Flip),
            "accent" => Some(Self::Accent),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vfd => "vfd",
            Self::Amber => "amber",
            Self::Flip => "flip",
            Self::Accent => "accent",
        }
    }
}

/// `[afkclock]` in lock.toml and the screensaver's config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub style: Style,
    /// The time away under the clock (on by default).
    pub afk: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::Vfd,
            afk: true,
        }
    }
}

/// The message for a bad `[afkclock]` value.
pub const STYLES: &str = "must be vfd, amber, flip or accent";

impl Settings {
    /// Read `[afkclock]` from a config file's value. Unknown keys are left
    /// to the caller's report; a bad value keeps its default and is
    /// returned as `key = value: what is allowed`.
    pub fn from_value(v: &toml::Value) -> (Self, Vec<String>) {
        let mut out = Self::default();
        let mut problems = Vec::new();
        let Some(table) = v.get("afkclock").and_then(toml::Value::as_table) else {
            if v.get("afkclock").is_some() {
                problems.push("afkclock: must be a table".to_string());
            }
            return (out, problems);
        };
        if let Some(x) = table.get("style") {
            match x.as_str().and_then(Style::parse) {
                Some(style) => out.style = style,
                None => problems.push(format!("afkclock.style = {x}: {STYLES}")),
            }
        }
        if let Some(x) = table.get("afk") {
            match x.as_bool() {
                Some(b) => out.afk = b,
                None => problems.push(format!("afkclock.afk = {x}: must be true or false")),
            }
        }
        for key in table.keys() {
            if key != "style" && key != "afk" {
                problems.push(format!("afkclock.{key}: unknown key (known: style, afk)"));
            }
        }
        (out, problems)
    }
}

/// What the scene shows at a moment.
#[derive(Clone, Debug, Default)]
pub struct Facts<'a> {
    /// The local time.
    pub hour: u32,
    pub minute: u32,
    /// Now, Unix seconds with the fraction (the colon's blink).
    pub unix: f64,
    /// The last input before the lock or the screensaver, Unix seconds.
    pub since: u64,
    pub prompt: Option<&'a Prompt>,
}

/// The time away as the clock shows it: "AFK 00:42" (hours and minutes).
pub fn afk_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    format!("AFK {:02}:{:02}", (minutes / 60).min(99), minutes % 60)
}

/// The segments of each digit: a (top), b, c (right), d (bottom), e, f
/// (left), g (middle).
const DIGITS: [u8; 10] = [
    0b011_1111, 0b000_0110, 0b101_1011, 0b100_1111, 0b110_0110, 0b110_1101, 0b111_1101, 0b000_0111,
    0b111_1111, 0b110_1111,
];

/// The colours of a style.
#[derive(Clone, Debug, PartialEq)]
struct Ink {
    /// A lit segment, its glow and an unlit one.
    lit: u32,
    glow: u32,
    ghost: u32,
    /// The haze around the clock.
    haze: u32,
    /// Split-flap cards: top and bottom half, the split, the digits.
    card_top: u32,
    card_bottom: u32,
    split: u32,
    /// The time away's text.
    afk: u32,
}

impl Ink {
    fn new(style: Style, c: &Colours) -> Self {
        let g = c.ground;
        let phosphor = match style {
            Style::Vfd | Style::Flip => 0x5cf2c4,
            Style::Amber => 0xffa53a,
            Style::Accent => c.accent,
        };
        // Dim: a phosphor that glows in a dark room, not a lamp.
        let lit = mix(g, phosphor, 0.78);
        let card = mix(0x24262a, c.accent, 0.05);
        let cream = 0xe9e3d3;
        match style {
            Style::Flip => Self {
                lit: mix(card, cream, 0.86),
                glow: card,
                ghost: card,
                haze: mix(g, 0x30343a, 0.5),
                card_top: card,
                card_bottom: shade(card, -0.18),
                split: shade(g, -0.6),
                afk: mix(g, cream, 0.55),
            },
            _ => Self {
                lit,
                glow: phosphor,
                ghost: mix(g, phosphor, 0.075),
                haze: phosphor,
                card_top: g,
                card_bottom: g,
                split: g,
                afk: mix(g, phosphor, 0.6),
            },
        }
    }
}

/// A picture with coverage, laid over the scene.
#[derive(Clone, Debug, Default)]
struct Sprite {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px: Vec<u32>,
    a: Vec<u8>,
}

impl Sprite {
    fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        let n = (w.max(0) * h.max(0)) as usize;
        Self {
            x,
            y,
            w: w.max(0),
            h: h.max(0),
            px: vec![0; n],
            a: vec![0; n],
        }
    }

    fn rect(&self) -> Rect {
        (self.x, self.y, self.w, self.h)
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            let row = (yy * self.w) as usize;
            for xx in x.max(0)..(x + w).min(self.w) {
                self.px[row + xx as usize] = c;
                self.a[row + xx as usize] = 255;
            }
        }
    }

    /// Text in the retro font at (`x`, `y`), `k` pixels a font pixel, with
    /// a drop shadow when given. Returns the width.
    fn text(&mut self, x: i32, y: i32, k: i32, text: &str, c: u32, shadow: Option<u32>) -> i32 {
        let text = pixfont::plain(text);
        let off = (k / 2).max(1);
        for (dx, colour) in [(off, shadow), (0, Some(c))] {
            let Some(colour) = colour else { continue };
            for (n, ch) in text.chars().enumerate() {
                for (row, bits) in pixfont::glyph(ch).iter().enumerate() {
                    for col in 0..8 {
                        if bits & (0x80 >> col) != 0 {
                            self.fill(
                                x + dx + (n as i32 * 8 + col) * k,
                                y + dx + row as i32 * k,
                                k,
                                k,
                                colour,
                            );
                        }
                    }
                }
            }
        }
        text_width(k, &text)
    }

    /// Lay the sprite over `img` inside `r`.
    fn over(&self, img: &mut Img, r: Rect) {
        let x0 = r.0.max(self.x).max(0);
        let y0 = r.1.max(self.y).max(0);
        let x1 = (r.0 + r.2).min(self.x + self.w).min(img.w);
        let y1 = (r.1 + r.3).min(self.y + self.h).min(img.h);
        for y in y0..y1 {
            let srow = ((y - self.y) * self.w) as usize;
            let irow = (y * img.w) as usize;
            for x in x0..x1 {
                let si = srow + (x - self.x) as usize;
                match self.a[si] {
                    0 => {}
                    255 => img.px[irow + x as usize] = self.px[si],
                    a => {
                        let at = irow + x as usize;
                        img.px[at] = mix(img.px[at], self.px[si], f32::from(a) / 255.0);
                    }
                }
            }
        }
    }
}

/// The width of `text` in the retro font (the last glyph column is blank).
fn text_width(k: i32, text: &str) -> i32 {
    (pixfont::plain(text).chars().count() as i32 * 8 - 1).max(0) * k
}

/// The coverage of a digit's segments and their glow, in a cell of the
/// digit's size and a margin for the glow around it.
#[derive(Clone, Debug, Default)]
struct Masks {
    w: i32,
    h: i32,
    /// The margin around the digit box.
    m: i32,
    /// Per segment (7 for a digit, 2 dots for the colon): the core, and
    /// the glow outside it.
    core: Vec<Vec<u8>>,
    glow: Vec<Vec<u8>>,
}

/// An elongated hexagon along x (`horizontal`) or y around (`cx`, `cy`):
/// half length `l` (to the points), half thickness `t`. Signed distance,
/// roughly, in pixels.
fn hex(x: f32, y: f32, cx: f32, cy: f32, l: f32, t: f32, horizontal: bool) -> f32 {
    let (dx, dy) = ((x - cx).abs(), (y - cy).abs());
    let (along, across) = if horizontal { (dx, dy) } else { (dy, dx) };
    (across - t).max((along + across - l) * std::f32::consts::FRAC_1_SQRT_2)
}

impl Masks {
    /// A digit `dw` x `dh` with its glow `glow` pixels around it; slanted
    /// a little, like the displays of old instruments.
    /// `inset` keeps the segments that far inside the box (a split-flap
    /// card's border).
    fn digit(dw: i32, dh: i32, glow: i32, inset: (f32, f32)) -> Self {
        let (ix, iy) = inset;
        let (fw, fh) = (dw as f32 - 2.0 * ix, dh as f32 - 2.0 * iy);
        let t = (fw * 0.165).max(2.0);
        let h = t / 2.0;
        let gap = (t * 0.16).max(1.0);
        let (left, right) = (ix + h, ix + fw - h);
        let (top, mid, bottom) = (iy + h, iy + fh / 2.0, iy + fh - h);
        let lx = (right - left) / 2.0 - gap;
        let ly = (mid - top) / 2.0 - gap;
        let cx = ix + fw / 2.0;
        // (cx, cy, half length, horizontal) for a..g.
        let segs: [(f32, f32, f32, bool); 7] = [
            (cx, top, lx, true),
            (right, (top + mid) / 2.0, ly, false),
            (right, (mid + bottom) / 2.0, ly, false),
            (cx, bottom, lx, true),
            (left, (mid + bottom) / 2.0, ly, false),
            (left, (top + mid) / 2.0, ly, false),
            (cx, mid, lx, true),
        ];
        Self::make(dw, dh, glow, |x, y| {
            segs.iter()
                .map(|&(cx, cy, l, hor)| hex(x, y, cx, cy, l, h, hor))
                .collect()
        })
    }

    /// The colon: two square dots.
    fn colon(cw: i32, dh: i32, dot: f32, glow: i32) -> Self {
        let cx = cw as f32 / 2.0;
        let fh = dh as f32;
        let r = dot / 2.0;
        Self::make(cw, dh, glow, |x, y| {
            [fh * 0.32, fh * 0.68]
                .iter()
                .map(|&cy| ((x - cx).abs() - r).max((y - cy).abs() - r))
                .collect()
        })
    }

    fn make(w: i32, h: i32, glow: i32, sd: impl Fn(f32, f32) -> Vec<f32>) -> Self {
        let m = glow.max(1);
        let (cw, ch) = (w + 2 * m, h + 2 * m);
        let slant = SLANT;
        let n = (cw * ch) as usize;
        let count = sd(0.0, 0.0).len();
        let mut core = vec![vec![0u8; n]; count];
        let mut glow_v = vec![vec![0u8; n]; count];
        let soft = glow.max(1) as f32;
        for y in 0..ch {
            for x in 0..cw {
                let fy = (y - m) as f32 + 0.5;
                // Slanted: the top leans right.
                let fx = (x - m) as f32 + 0.5 + (fy - h as f32 / 2.0) * slant;
                let i = (y * cw + x) as usize;
                for (k, d) in sd(fx, fy).into_iter().enumerate() {
                    core[k][i] = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
                    let g = (1.0 - d.max(0.0) / soft).clamp(0.0, 1.0);
                    glow_v[k][i] = (g * g * 255.0) as u8;
                }
            }
        }
        Self {
            w: cw,
            h: ch,
            m,
            core,
            glow: glow_v,
        }
    }
}

/// Where everything goes, in picture pixels.
#[derive(Clone, Debug, Default, PartialEq)]
struct Geom {
    /// Digit size, the gap between, the colon's width.
    dw: i32,
    dh: i32,
    gap: i32,
    colon_w: i32,
    /// The clock's top left (before the burn-in shift).
    cx: i32,
    cy: i32,
    /// The time away: its pixel size and top.
    afk_k: i32,
    afk_y: i32,
    /// The logo's pixel size and top left.
    s: i32,
    logo: (i32, i32),
    /// The prompt's block, under the logo (lock only).
    prompt: Option<PromptGeom>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PromptGeom {
    panel: Rect,
    tag: (i32, i32),
    date: (i32, i32),
    label: (i32, i32),
    field: Rect,
    entry_px: i32,
    pad: i32,
    status: (i32, i32, i32),
}

impl PromptGeom {
    /// The prompt for a logo of pixel size `s` whose bottom is at `top`.
    fn new(w: i32, top: i32, s: i32) -> Self {
        let r = |v: f32| v.round() as i32;
        let tag_px = r(0.75 * s as f32).max(2);
        let small = r(0.55 * s as f32).max(2);
        let entry_px = r(0.65 * s as f32).max(2);
        let pad = (2 * s).max(6);
        let tag_y = top + 3 * s;
        let date_y = tag_y + 8 * tag_px + 3 * s;
        let label_y = date_y + 8 * small + 5 * s;
        let field_y = label_y + 8 * small + s;
        let field_h = 8 * entry_px + 2 * pad;
        let field_w = ((w as f32 * 0.3) as i32)
            .max(24 * 8 * entry_px)
            .min(w * 9 / 10);
        let field = ((w - field_w) / 2, field_y, field_w, field_h);
        let status_y = field_y + field_h + 3 * s;
        let step = 11 * small;
        let bottom = status_y + 3 * step;
        let tag_w = text_width(tag_px, "A MINIMAL X11 DESKTOP");
        let panel_w = (field_w.max(tag_w) + 8 * s).min(w);
        let panel = (
            (w - panel_w) / 2,
            tag_y - s,
            panel_w,
            bottom - tag_y + 2 * s,
        );
        Self {
            panel,
            tag: (tag_y, tag_px),
            date: (date_y, small),
            label: (label_y, small),
            field,
            entry_px,
            pad,
            status: (status_y, small, step),
        }
    }

    fn height_below(&self, top: i32) -> i32 {
        self.panel.1 + self.panel.3 - top
    }
}

impl Geom {
    fn new(w: i32, h: i32, role: Role) -> Self {
        // The clock: about two thirds of the width, at most this share of
        // the height.
        let size = |share_h: f32| {
            let dw = ((w as f32 * 0.667) / (4.0 + 0.42 + 4.0 * 0.17))
                .min(h as f32 * share_h / 1.8)
                .max(8.0);
            let dh = (dw * 1.8).round() as i32;
            let dw = dw.round() as i32;
            let afk_k = (dh / 64).max(2);
            (dw, dh, afk_k)
        };
        let clock_h = |dh: i32, k: i32| dh + dh / 11 + 8 * k;
        let base = chrome::pixel_size(w as u32, h as u32);
        let (s, (dw, dh, afk_k), prompt_h) = match role {
            Role::Prompt => {
                // The logo and the prompt under the clock: the logo shrinks
                // until the clock keeps a good part of the height.
                let mut s = (base - 1).max(1);
                loop {
                    let below = PromptGeom::new(w, 0, s).height_below(0);
                    let fore = chrome::GRID_H * s + below;
                    let room = (h as f32 * 0.94) as i32 - fore - h / 22;
                    let mut share = 0.5f32;
                    let mut got = size(share);
                    while clock_h(got.1, got.2) > room && share > 0.06 {
                        share -= 0.01;
                        got = size(share);
                    }
                    if got.1 * 10 >= h * 3 || s == 1 {
                        break (s, got, fore);
                    }
                    s -= 1;
                }
            }
            _ => {
                let s = (base / 2).max(1);
                (s, size(0.46), chrome::GRID_H * s)
            }
        };
        let gap = (dw as f32 * 0.17).round() as i32;
        let colon_w = (dw as f32 * 0.42).round() as i32;
        let clock_w = 4 * dw + colon_w + 4 * gap;
        let ch = clock_h(dh, afk_k);
        let lw = chrome::GRID_W * s;
        let between = h / 22;
        let total = ch + between + prompt_h;
        let (cy, logo_y) = match role {
            Role::Prompt => {
                let top = ((h - total) / 2).max(0);
                (top, top + ch + between)
            }
            _ => {
                // The logo near the top, the clock centred in what is left.
                let logo_y = h * 6 / 100;
                let below = logo_y + prompt_h + between;
                (below + ((h - below - ch) * 45 / 100).max(0), logo_y)
            }
        };
        let logo = ((w - lw) / 2 + s, logo_y);
        let prompt =
            (role == Role::Prompt).then(|| PromptGeom::new(w, logo_y + chrome::GRID_H * s, s));
        Self {
            dw,
            dh,
            gap,
            colon_w,
            cx: (w - clock_w) / 2,
            cy,
            afk_k,
            afk_y: cy + dh + dh / 11,
            s,
            logo,
            prompt,
        }
    }

    /// The digit boxes (four) and the colon's, at shift (`ox`, `oy`).
    fn cells(&self, ox: i32, oy: i32) -> [Rect; 5] {
        let x = self.cx + ox;
        let y = self.cy + oy;
        let step = self.dw + self.gap;
        let c = x + 2 * step;
        [
            (x, y, self.dw, self.dh),
            (x + step, y, self.dw, self.dh),
            (c + self.colon_w + self.gap, y, self.dw, self.dh),
            (c + self.colon_w + self.gap + step, y, self.dw, self.dh),
            (c, y, self.colon_w, self.dh),
        ]
    }
}

/// A card turning from `from` to `to`, started at scene time `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    from: u8,
    to: u8,
    at: f32,
}

/// What a digit cell shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cell {
    Unseen,
    Digit(u8),
    Turning(u8, u8, u16),
}

/// The scene of one monitor.
pub struct Scene {
    pub w: i32,
    pub h: i32,
    role: Role,
    colours: Colours,
    ink: Ink,
    settings: Settings,
    reduced: bool,
    seed: u32,
    g: Geom,
    img: Img,
    /// The haze, a factor per column and per row (separable).
    haze_x: Vec<f32>,
    haze_y: Vec<f32>,
    /// The ground at each of 65 haze levels, plain and on a scanline: a
    /// lookup instead of a blend per pixel.
    haze_lut: Vec<u32>,
    haze_dim: Vec<u32>,
    digit: Masks,
    colon: Masks,
    /// Split-flap cards, by digit, made when first needed.
    cards: Vec<Option<Vec<u32>>>,
    logo: Sprite,
    prompt: Sprite,
    prompt_shown: Option<(Prompt, bool)>,
    afk: Sprite,
    afk_shown: Option<String>,
    /// What the cells show, the colon, the burn-in shift.
    shown: [Cell; 4],
    colon_on: Option<bool>,
    shift: (i32, i32),
    turns: [Option<Turn>; 4],
    full: bool,
}

impl Scene {
    /// A `w` x `h` scene. `seed` varies the burn-in shift.
    pub fn new(
        w: i32,
        h: i32,
        role: Role,
        colours: Colours,
        settings: Settings,
        seed: u32,
        reduced: bool,
    ) -> Self {
        let (w, h) = (w.max(64), h.max(64));
        let g = Geom::new(w, h, role);
        let ink = Ink::new(settings.style, &colours);
        let flip = settings.style == Style::Flip;
        // A split-flap card reaches `glow` pixels around the digit's box,
        // less than half the gap, and the digit sits inside its border.
        let glow = ((g.gap as f32 * 0.45) as i32).max(1);
        let inset = if flip {
            (g.dw as f32 * 0.13, g.dh as f32 * 0.07)
        } else {
            (0.0, 0.0)
        };
        let digit = Masks::digit(g.dw, g.dh, glow, inset);
        let colon = Masks::colon(g.colon_w, g.dh, (g.dw as f32 * 0.165).max(2.0) * 1.05, glow);
        let gauss = |n: i32, centre: f32, spread: f32| -> Vec<f32> {
            (0..n)
                .map(|i| {
                    let d = (i as f32 + 0.5 - centre) / spread;
                    (-d * d).exp()
                })
                .collect()
        };
        let clock_w = 4 * g.dw + g.colon_w + 4 * g.gap;
        let haze_x = gauss(w, w as f32 / 2.0, clock_w as f32 * 0.6);
        let haze_y = gauss(h, (g.cy + g.dh / 2) as f32, g.dh as f32 * 0.9);
        let amount = if settings.style == Style::Flip {
            0.35
        } else {
            0.07
        };
        let haze_lut: Vec<u32> = (0..=HAZE_STEPS)
            .map(|i| {
                mix(
                    colours.ground,
                    ink.haze,
                    i as f32 / HAZE_STEPS as f32 * amount,
                )
            })
            .collect();
        let haze_dim: Vec<u32> = haze_lut.iter().map(|c| mix(0, *c, SCAN_DIM)).collect();
        let mut logo = Sprite::new(
            g.logo.0,
            g.logo.1,
            chrome::GRID_W * g.s,
            chrome::GRID_H * g.s,
        );
        let mark = chrome::Logo::new(&colours.logo);
        let mut buf = vec![u32::MAX; (logo.w * logo.h) as usize];
        mark.draw_into(&mut buf, logo.w, 0, 0, g.s, None);
        for (i, p) in buf.into_iter().enumerate() {
            if p != u32::MAX {
                logo.px[i] = p;
                logo.a[i] = 255;
            }
        }
        let prompt = match g.prompt {
            Some(p) => Sprite::new(p.panel.0, p.panel.1, p.panel.2, p.panel.3),
            None => Sprite::default(),
        };
        Self {
            w,
            h,
            role,
            img: Img::new(w, h, colours.ground),
            colours,
            ink,
            settings,
            reduced,
            seed,
            g,
            haze_x,
            haze_y,
            haze_lut,
            haze_dim,
            digit,
            colon,
            cards: vec![None; 10],
            logo,
            prompt,
            prompt_shown: None,
            afk: Sprite::default(),
            afk_shown: None,
            shown: [Cell::Unseen; 4],
            colon_on: None,
            shift: (0, 0),
            turns: [None; 4],
            full: true,
        }
    }

    pub fn size(&self) -> Rect {
        (0, 0, self.w, self.h)
    }

    pub fn picture(&self) -> &Img {
        &self.img
    }

    #[allow(dead_code)]
    pub fn role(&self) -> Role {
        self.role
    }

    /// Draw everything again at the next update (after an expose).
    pub fn redraw_all(&mut self) {
        self.full = true;
    }

    /// Whether a card is turning (frames at [`FLIP_FPS`] until it lies).
    pub fn turning(&self) -> bool {
        self.turns.iter().any(Option::is_some)
    }

    /// Seconds from `unix` (now, Unix seconds) to the next change: a
    /// turning card's next frame, the colon's next blink, the cursor's
    /// blink while typing, else the next minute of the clock or of the
    /// time away (`since`).
    pub fn wait(&self, unix: f64, since: u64, typing: bool) -> f64 {
        if self.turning() {
            return 1.0 / f64::from(FLIP_FPS);
        }
        let minute = 60.0 - unix.rem_euclid(60.0);
        let afk = if self.settings.afk {
            let away = (unix - since as f64).max(0.0);
            60.0 - away.rem_euclid(60.0)
        } else {
            f64::INFINITY
        };
        let mut wait = minute.min(afk);
        if !self.reduced {
            wait = wait.min(0.5 - unix.rem_euclid(0.5));
            if typing {
                wait = wait.min(f64::from(BLINK) / 2.0);
            }
        }
        wait.max(0.002)
    }

    fn colon_lit(&self, unix: f64) -> bool {
        self.reduced || unix.rem_euclid(1.0) < 0.5
    }

    /// The burn-in shift for `unix`: a few pixels, every ten minutes.
    fn shift_at(&self, unix: f64) -> (i32, i32) {
        let n = (unix.max(0.0) as u64 / SHIFT_EVERY) as u32;
        let r = (self.g.dh / 80).clamp(1, 8);
        let hsh = |k: u32| {
            let mut x = self.seed ^ n.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b);
            x ^= x >> 16;
            x = x.wrapping_mul(0x7feb_352d);
            x ^= x >> 15;
            (x % (2 * r as u32 + 1)) as i32 - r
        };
        (hsh(1), hsh(2))
    }

    /// Bring the scene to scene time `t` (seconds, never going back) with
    /// `facts`. Returns the picture rectangles that changed.
    pub fn update(&mut self, t: f32, facts: &Facts) -> Vec<Rect> {
        let mut dirty: Vec<Rect> = Vec::new();
        let shift = self.shift_at(facts.unix);
        if shift != self.shift {
            // Only the clock moves: its old and new place are drawn again.
            if !self.full {
                dirty.push(self.clock_area());
            }
            self.shift = shift;
            if !self.full {
                dirty.push(self.clock_area());
            }
            self.afk_shown = None;
            self.shown = [Cell::Unseen; 4];
            self.colon_on = None;
            self.turns = [None; 4];
        }
        let full = std::mem::take(&mut self.full);
        if full {
            self.shown = [Cell::Unseen; 4];
            self.colon_on = None;
            self.turns = [None; 4];
        }
        // The digits, and the cards that turn.
        let want = [
            (facts.hour / 10 % 10) as u8,
            (facts.hour % 10) as u8,
            (facts.minute / 10 % 10) as u8,
            (facts.minute % 10) as u8,
        ];
        let flip = self.settings.style == Style::Flip;
        let mut cells = [Cell::Unseen; 4];
        for i in 0..4 {
            if flip && !self.reduced {
                let current = match self.shown[i] {
                    Cell::Digit(d) => Some(d),
                    Cell::Turning(_, to, _) => Some(to),
                    Cell::Unseen => None,
                };
                if let Some(cur) = current {
                    if cur != want[i] && self.turns[i].is_none_or(|tn| tn.to != want[i]) {
                        let from = match self.turns[i] {
                            Some(tn) => tn.to,
                            None => cur,
                        };
                        self.turns[i] = Some(Turn {
                            from,
                            to: want[i],
                            at: t,
                        });
                    }
                }
            }
            cells[i] = match self.turns[i] {
                Some(tn) => {
                    let p = (t - tn.at) / FLIP;
                    if p >= 1.0 {
                        self.turns[i] = None;
                        Cell::Digit(tn.to)
                    } else {
                        // Quantized to the animation's frames.
                        let f = ((p.max(0.0) * FLIP * FLIP_FPS) as u16).max(1);
                        Cell::Turning(tn.from, tn.to, f)
                    }
                }
                None => Cell::Digit(want[i]),
            };
        }
        let boxes = self.g.cells(self.shift.0, self.shift.1);
        let mut changed = [false; 5];
        for i in 0..4 {
            if cells[i] != self.shown[i] {
                self.shown[i] = cells[i];
                changed[i] = true;
            }
        }
        let colon = self.colon_lit(facts.unix);
        if self.colon_on != Some(colon) {
            self.colon_on = Some(colon);
            changed[4] = true;
        }
        // The time away.
        let afk_text_now = self
            .settings
            .afk
            .then(|| afk_text((facts.unix as u64).saturating_sub(facts.since)));
        let afk_changed = afk_text_now != self.afk_shown;
        if afk_changed {
            let before = self.afk.rect();
            self.make_afk(afk_text_now.as_deref());
            self.afk_shown = afk_text_now;
            dirty.push(before);
            dirty.push(self.afk.rect());
        }
        // The prompt.
        if let Some(p) = facts.prompt {
            let cursor = self.reduced || p.entry.is_empty() || (t / BLINK) as i64 % 2 == 0;
            let key = (p.clone(), cursor);
            if self.prompt_shown.as_ref() != Some(&key) {
                self.make_prompt(p, cursor);
                self.prompt_shown = Some(key);
                dirty.push(self.prompt.rect());
            }
        }
        if full {
            let all = self.size();
            self.compose(all);
            return vec![all];
        }
        for (i, r) in boxes.iter().enumerate() {
            if !changed[i] {
                continue;
            }
            if i == 4 {
                // Only the two dots and their glow.
                let m = self.colon.m;
                let half = (self.g.dw as f32 * 0.09) as i32 + m + 3;
                for share in [0.32, 0.68] {
                    let cy = r.1 + (r.3 as f32 * share) as i32;
                    let lean = ((r.3 as f32 * (share - 0.5)) * SLANT) as i32;
                    let cx = r.0 + r.2 / 2 - lean;
                    dirty.push((cx - half, cy - half, 2 * half, 2 * half));
                }
            } else {
                let m = self.digit.m;
                dirty.push((r.0 - m, r.1 - m, r.2 + 2 * m, r.3 + 2 * m));
            }
        }
        let dirty: Vec<Rect> = dirty
            .into_iter()
            .map(|r| clip(r, self.w, self.h))
            .filter(|r| r.2 > 0 && r.3 > 0)
            .collect();
        for r in &dirty {
            self.compose(*r);
        }
        dirty
    }

    /// The clock's digits and colon with their glow, at the current shift.
    fn clock_area(&self) -> Rect {
        let b = self.g.cells(self.shift.0, self.shift.1);
        let m = self.digit.m.max(self.colon.m);
        let (x0, y0) = (b[0].0 - m, b[0].1 - m);
        let x1 = b[3].0 + b[3].2 + m;
        let y1 = b[0].1 + b[0].3 + m;
        (x0, y0, x1 - x0, y1 - y0)
    }

    /// The time away's line, centred under the clock.
    fn make_afk(&mut self, text: Option<&str>) {
        let Some(text) = text else {
            self.afk = Sprite::default();
            return;
        };
        let k = self.g.afk_k;
        let tw = text_width(k, text);
        let x = (self.w - tw) / 2 + self.shift.0 - k;
        // Below the split-flap cards' border.
        let card = if self.settings.style == Style::Flip {
            self.digit.m
        } else {
            0
        };
        let y = self.g.afk_y + self.shift.1 - k + card;
        let mut s = Sprite::new(x, y, tw + 3 * k, 10 * k);
        let shadow = shade(self.colours.ground, -0.6);
        s.text(k, k, k, text, self.ink.afk, Some(shadow));
        self.afk = s;
    }

    /// The prompt as `haxxrain-calm` shows it, without its clock (the big
    /// one is above).
    fn make_prompt(&mut self, p: &Prompt, cursor: bool) {
        let Some(g) = self.g.prompt else {
            return;
        };
        let c = self.colours.clone();
        let layer = &mut self.prompt;
        layer.a.iter_mut().for_each(|a| *a = 0);
        let (lx, ly) = (layer.x, layer.y);
        let centre = |w: i32| (g.panel.2 - w) / 2;
        let (ty, tp) = g.tag;
        let tag = "A MINIMAL X11 DESKTOP";
        layer.text(
            centre(text_width(tp, tag)),
            ty - ly,
            tp,
            tag,
            c.tag,
            Some(c.text_shadow),
        );
        let (dy, dp) = g.date;
        let date = p.date.to_uppercase();
        layer.text(
            centre(text_width(dp, &date)),
            dy - ly,
            dp,
            &date,
            c.date,
            Some(c.text_shadow),
        );
        let (fx, fy, fw, fh) = (g.field.0 - lx, g.field.1 - ly, g.field.2, g.field.3);
        let (lyy, lp) = g.label;
        layer.text(fx, lyy - ly, lp, &p.label, c.label, Some(c.text_shadow));
        let line = if p.wrong { c.warning } else { c.focus };
        let bw = (g.entry_px / 2).max(2);
        layer.fill(fx, fy, fw, fh, line);
        layer.fill(fx + bw, fy + bw, fw - 2 * bw, fh - 2 * bw, c.field);
        let ep = g.entry_px;
        let inner_y = fy + g.pad;
        let mut right = fx + fw - g.pad;
        if let Some(kb) = &p.keyboard {
            let label = format!("[{}]", kb.to_uppercase());
            let w = text_width(ep, &label);
            right -= w;
            layer.text(right, inner_y, ep, &label, c.muted, None);
            right -= 2 * ep;
        }
        let room = ((right - fx - g.pad) / (8 * ep)).max(1) as usize - 1;
        let echo = pixfont::plain(&p.entry);
        let n = echo.chars().count();
        let shown: String = echo.chars().skip(n.saturating_sub(room)).collect();
        let w = if shown.is_empty() {
            0
        } else {
            layer.text(fx + g.pad, inner_y, ep, &shown, c.entry, None) + ep
        };
        if cursor {
            layer.fill(fx + g.pad + w, inner_y, 7 * ep, 7 * ep, c.focus);
        }
        let (sy, sp, step) = g.status;
        for (i, (text, tone)) in p.status.iter().take(3).enumerate() {
            let colour = match tone {
                Tone::Warning => c.warning,
                Tone::Muted => c.muted,
                Tone::Accent => c.tag,
            };
            let text = pixfont::plain(text).to_uppercase();
            let max = (g.panel.2 / (8 * sp)).max(1) as usize;
            let text: String = text.chars().take(max).collect();
            layer.text(
                centre(text_width(sp, &text)),
                sy - ly + i as i32 * step,
                sp,
                &text,
                colour,
                Some(c.text_shadow),
            );
        }
    }

    /// The ground at (`x`, `y`): the theme's, with the style's haze.
    fn ground_at(&self, x: i32, y: i32) -> u32 {
        self.haze_lut[self.haze_level(x, y)]
    }

    fn haze_level(&self, x: i32, y: i32) -> usize {
        let k = self.haze_x[x as usize] * self.haze_y[y as usize];
        ((k * HAZE_STEPS as f32 + 0.5) as usize).min(HAZE_STEPS)
    }

    /// A split-flap card of digit `d`, made once.
    fn card(&mut self, d: u8) -> &[u32] {
        let d = usize::from(d % 10);
        if self.cards[d].is_none() {
            let (w, h, m) = (self.digit.w, self.digit.h, self.digit.m);
            let ink = self.ink.clone();
            let mut px = vec![0u32; (w * h) as usize];
            let pad = m - 1;
            let (x0, y0, x1, y1) = (m - pad, m - pad, w - m + pad, h - m + pad);
            let rad = (pad as f32 * 1.2).max(2.0);
            let split = h / 2;
            let segs = DIGITS[d];
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    // Rounded card, transparent (0) outside.
                    let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                    let qx = (fx - (x0 + x1) as f32 / 2.0).abs() - (x1 - x0) as f32 / 2.0 + rad;
                    let qy = (fy - (y0 + y1) as f32 / 2.0).abs() - (y1 - y0) as f32 / 2.0 + rad;
                    let sd = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - rad;
                    if sd > 0.5 {
                        px[i] = u32::MAX;
                        continue;
                    }
                    let mut c = if y < split {
                        // A soft light from above.
                        let k = (y - y0) as f32 / (split - y0).max(1) as f32;
                        mix(shade(ink.card_top, 0.10), ink.card_top, k)
                    } else {
                        ink.card_bottom
                    };
                    let mut a = 0u8;
                    for (s, core) in self.digit.core.iter().enumerate() {
                        if segs & (1 << s) != 0 {
                            a = a.max(core[i]);
                        }
                    }
                    if a > 0 {
                        c = mix(c, ink.lit, f32::from(a) / 255.0);
                    }
                    // The split, and the hinge pins at its ends.
                    let sh = (self.g.dh / 140).max(1);
                    if (y - split).abs() < sh {
                        c = ink.split;
                    }
                    if sd > -0.5 {
                        c = mix(c, ink.split, 0.6);
                    }
                    px[i] = c;
                }
            }
            self.cards[d] = Some(px);
        }
        self.cards[d].as_deref().unwrap_or(&[])
    }

    /// Recompose rectangle `r` of the picture from its parts.
    fn compose(&mut self, r: Rect) {
        let r = clip(r, self.w, self.h);
        if r.2 <= 0 || r.3 <= 0 {
            return;
        }
        let flip = self.settings.style == Style::Flip;
        // The ground and its scanlines.
        let scan = !flip;
        for y in r.1..r.1 + r.3 {
            let lut = if scan && y % 3 == 2 {
                &self.haze_dim
            } else {
                &self.haze_lut
            };
            let hy = self.haze_y[y as usize] * HAZE_STEPS as f32;
            let row = (y * self.w) as usize;
            for x in r.0..r.0 + r.2 {
                let level = ((self.haze_x[x as usize] * hy + 0.5) as usize).min(HAZE_STEPS);
                self.img.px[row + x as usize] = lut[level];
            }
        }
        let boxes = self.g.cells(self.shift.0, self.shift.1);
        for (i, b) in boxes.iter().enumerate() {
            let colon = i == 4;
            let m = if colon { self.colon.m } else { self.digit.m };
            let cell = (b.0 - m, b.1 - m, b.2 + 2 * m, b.3 + 2 * m);
            let Some(part) = intersect(r, cell) else {
                continue;
            };
            if colon {
                let on = self.colon_on.unwrap_or(true);
                self.draw_segments(cell, part, true, if on { 0b11 } else { 0 }, scan);
            } else if flip {
                self.draw_card(i, cell, part);
            } else {
                let segs = match self.shown[i] {
                    Cell::Digit(d) | Cell::Turning(_, d, _) => DIGITS[usize::from(d)],
                    Cell::Unseen => 0,
                };
                self.draw_segments(cell, part, false, segs, scan);
            }
        }
        let afk = std::mem::take(&mut self.afk);
        afk.over(&mut self.img, r);
        self.afk = afk;
        self.logo.over(&mut self.img, r);
        self.prompt.over(&mut self.img, r);
    }

    /// Phosphor segments `segs` of a digit (or the colon's dots) in `cell`,
    /// inside `part`: the unlit ones faintly, the lit ones with their glow.
    fn draw_segments(&mut self, cell: Rect, part: Rect, colon: bool, segs: u8, scan: bool) {
        let masks = if colon { &self.colon } else { &self.digit };
        let ink = &self.ink;
        let count = masks.core.len();
        for y in part.1..part.1 + part.3 {
            let dim = if scan && y % 3 == 2 { SCAN_DIM } else { 1.0 };
            let my = y - cell.1;
            for x in part.0..part.0 + part.2 {
                let mi = (my * masks.w + (x - cell.0)) as usize;
                let (mut ghost, mut core, mut glow) = (0u8, 0u8, 0u8);
                for s in 0..count {
                    let c = masks.core[s][mi];
                    if segs & (1 << s) != 0 {
                        core = core.max(c);
                        glow = glow.max(masks.glow[s][mi]);
                    } else {
                        ghost = ghost.max(c);
                    }
                }
                if ghost == 0 && core == 0 && glow == 0 {
                    continue;
                }
                let at = (y * self.w + x) as usize;
                let mut c = self.ground_at(x, y);
                if ghost > 0 {
                    c = mix(c, ink.ghost, f32::from(ghost) / 255.0);
                }
                if glow > 0 {
                    c = mix(c, ink.glow, f32::from(glow) / 255.0 * 0.22);
                }
                if core > 0 {
                    c = mix(c, ink.lit, f32::from(core) / 255.0);
                }
                if dim < 1.0 {
                    c = mix(0, c, dim);
                }
                self.img.px[at] = c;
            }
        }
    }

    /// A split-flap card in `cell`, inside `part`, turning or lying.
    fn draw_card(&mut self, i: usize, cell: Rect, part: Rect) {
        let (from, to, p) = match self.shown[i] {
            Cell::Digit(d) => (d, d, 1.0),
            Cell::Turning(a, b, f) => (a, b, f32::from(f) / (FLIP * FLIP_FPS)),
            Cell::Unseen => return,
        };
        let new = self.card(to).to_vec();
        let old = if from == to {
            new.clone()
        } else {
            self.card(from).to_vec()
        };
        let (w, h) = (self.digit.w, self.digit.h);
        let split = h / 2;
        let p = p.clamp(0.0, 1.0);
        // The falling flap: the old top folds down onto the split (first
        // half), then the new bottom unfolds from it (second half).
        let ease = |v: f32| 1.0 - (1.0 - v) * (1.0 - v);
        for y in part.1..part.1 + part.3 {
            let cy = y - cell.1;
            for x in part.0..part.0 + part.2 {
                let cx = x - cell.0;
                let at = |src: &[u32], yy: i32| src[(yy.clamp(0, h - 1) * w + cx) as usize];
                let mut shade_by = 0.0f32;
                let c = if p >= 1.0 {
                    at(&new, cy)
                } else if p < 0.5 {
                    let q = ease(p * 2.0);
                    if cy < split {
                        // The flap's top edge comes down from the card's
                        // top to the split.
                        let top = (split as f32 * q) as i32;
                        if cy >= top {
                            let span = (split - top).max(1);
                            let src = (cy - top) * split / span;
                            shade_by = 0.45 * q;
                            at(&old, src)
                        } else {
                            at(&new, cy)
                        }
                    } else {
                        at(&old, cy)
                    }
                } else {
                    let q = ease((p - 0.5) * 2.0);
                    if cy < split {
                        at(&new, cy)
                    } else {
                        let bottom = split + ((h - split) as f32 * q) as i32;
                        if cy < bottom {
                            let span = (bottom - split).max(1);
                            let src = split + (cy - split) * (h - split) / span;
                            shade_by = 0.4 * (1.0 - q);
                            at(&new, src)
                        } else {
                            at(&old, cy)
                        }
                    }
                };
                if c == u32::MAX {
                    continue;
                }
                let c = if shade_by > 0.0 {
                    mix(c, 0, shade_by)
                } else {
                    c
                };
                self.img.px[(y * self.w + x) as usize] = c;
            }
        }
    }
}

/// `r` clipped to a `w` x `h` picture.
fn clip(r: Rect, w: i32, h: i32) -> Rect {
    let x0 = r.0.max(0);
    let y0 = r.1.max(0);
    let x1 = (r.0 + r.2).min(w);
    let y1 = (r.1 + r.3).min(h);
    (x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let x0 = a.0.max(b.0);
    let y0 = a.1.max(b.1);
    let x1 = (a.0 + a.2).min(b.0 + b.2);
    let y1 = (a.1 + a.3).min(b.1 + b.3);
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nirukit::retro::palette::Palette;

    fn scene(role: Role, style: Style, reduced: bool) -> Scene {
        let colours = Colours::new(&Palette::default(), 0xd7b36a);
        Scene::new(
            1280,
            800,
            role,
            colours,
            Settings { style, afk: true },
            7,
            reduced,
        )
    }

    fn facts(hour: u32, minute: u32, unix: f64) -> Facts<'static> {
        Facts {
            hour,
            minute,
            unix,
            since: 1_000_000,
            prompt: None,
        }
    }

    #[test]
    fn styles_and_settings_parse() {
        for s in Style::ALL {
            assert_eq!(Style::parse(s.as_str()), Some(s));
        }
        assert_eq!(Style::parse(" AMBER "), Some(Style::Amber));
        assert_eq!(Style::parse("nixie"), None);
        let v: toml::Value = "[afkclock]\nstyle = \"flip\"\nafk = false".parse().unwrap();
        let (s, p) = Settings::from_value(&v);
        assert_eq!((s.style, s.afk, p.len()), (Style::Flip, false, 0));
        let v: toml::Value = "[afkclock]\nstyle = \"x\"\nafk = 1\nsize = 3"
            .parse()
            .unwrap();
        let (s, p) = Settings::from_value(&v);
        assert_eq!(s, Settings::default());
        assert_eq!(p.len(), 3);
        let (s, p) = Settings::from_value(&"layout = 1".parse().unwrap());
        assert_eq!((s, p.len()), (Settings::default(), 0));
    }

    #[test]
    fn the_time_away_reads_hours_and_minutes() {
        assert_eq!(afk_text(0), "AFK 00:00");
        assert_eq!(afk_text(42 * 60 + 59), "AFK 00:42");
        assert_eq!(afk_text(3 * 3600 + 5 * 60), "AFK 03:05");
        assert_eq!(afk_text(500 * 3600), "AFK 99:00");
    }

    #[test]
    fn the_clock_takes_about_two_thirds_of_the_width() {
        for (w, h) in [(1920, 1200), (1366, 768), (3840, 2160), (1080, 1920)] {
            for role in [Role::Prompt, Role::Logo, Role::Saver] {
                let g = Geom::new(w, h, role);
                let cw = 4 * g.dw + g.colon_w + 4 * g.gap;
                let share = cw as f32 / w as f32;
                assert!(share <= 0.7, "{w}x{h} {role:?} {share}");
                if role != Role::Prompt && w > h {
                    assert!(share >= 0.55, "{w}x{h} {role:?} {share}");
                }
                assert!(g.cy >= 0 && g.afk_y + 10 * g.afk_k <= h + g.afk_k);
                if let Some(p) = g.prompt {
                    // The prompt under the clock, on the screen.
                    assert!(p.panel.1 >= g.afk_y, "{w}x{h}");
                    assert!(p.panel.1 + p.panel.3 <= h, "{w}x{h}");
                }
            }
        }
    }

    #[test]
    fn a_still_minute_redraws_only_the_colon() {
        let mut s = scene(Role::Saver, Style::Vfd, false);
        let base = 1_000_000.0 + 3600.0;
        let all = s.update(0.0, &facts(12, 34, base + 0.1));
        assert_eq!(all, vec![s.size()]);
        assert!(s.update(0.2, &facts(12, 34, base + 0.2)).is_empty());
        let blink = s.update(0.5, &facts(12, 34, base + 0.6));
        assert_eq!(blink.len(), 2);
        let area: i32 = blink.iter().map(|r| r.2 * r.3).sum();
        assert!(area < s.w * s.h / 40, "{area}");
        // The next minute: the last digit and the time away.
        let next = s.update(1.0, &facts(12, 35, base + 60.1));
        assert!(next.len() <= 5, "{next:?}");
    }

    #[test]
    fn reduced_motion_keeps_the_colon_lit_and_waits_a_minute() {
        let mut s = scene(Role::Saver, Style::Vfd, true);
        let base = 1_000_020.0;
        s.update(0.0, &facts(9, 0, base));
        assert!(s.update(0.6, &facts(9, 0, base + 0.6)).is_empty());
        let w = s.wait(base, 1_000_000, false);
        assert!((w - 40.0).abs() < 0.01, "{w}");
        let s2 = scene(Role::Saver, Style::Vfd, false);
        assert!(s2.wait(base + 0.1, 1_000_000, false) <= 0.41);
    }

    #[test]
    fn flip_cards_turn_on_the_minute_then_lie_still() {
        let mut s = scene(Role::Saver, Style::Flip, false);
        let base = 1_000_000.0 + 7200.0;
        s.update(0.0, &facts(10, 59, base));
        assert!(!s.turning());
        s.update(1.0, &facts(11, 0, base + 60.0));
        assert!(s.turning());
        let mut frames = 0;
        let mut t = 1.0;
        while s.turning() && frames < 100 {
            t += 1.0 / FLIP_FPS;
            s.update(t, &facts(11, 0, base + 60.0));
            frames += 1;
        }
        assert!((10..=16).contains(&frames), "{frames}");
        assert!(matches!(s.shown[3], Cell::Digit(0)));
        // With reduced motion the cards change without turning.
        let mut r = scene(Role::Saver, Style::Flip, true);
        r.update(0.0, &facts(10, 59, base));
        r.update(1.0, &facts(11, 0, base + 60.0));
        assert!(!r.turning());
    }

    #[test]
    fn the_prompt_redraws_only_its_block() {
        let mut s = scene(Role::Prompt, Style::Amber, false);
        let p = Prompt {
            date: "Wed 16 Dec 2026".into(),
            label: "PASSWORD".into(),
            ..Prompt::default()
        };
        let base = 1_000_000.0;
        let f = |e: &'static Prompt| Facts {
            prompt: Some(e),
            ..facts(8, 15, base + 0.1)
        };
        let p: &'static Prompt = Box::leak(Box::new(p));
        s.update(0.0, &f(p));
        let mut typed = p.clone();
        typed.entry = "***".into();
        let typed: &'static Prompt = Box::leak(Box::new(typed));
        let r = s.update(0.1, &f(typed));
        assert_eq!(r, vec![s.prompt.rect()]);
    }

    #[test]
    fn styles_differ_and_ghosts_show() {
        let base = 1_000_000.0;
        let mut pics = Vec::new();
        for style in Style::ALL {
            let mut s = scene(Role::Saver, style, true);
            s.update(0.0, &facts(18, 8, base));
            pics.push(s.picture().px.clone());
        }
        for i in 0..pics.len() {
            for j in i + 1..pics.len() {
                assert_ne!(pics[i], pics[j]);
            }
        }
    }

    #[test]
    fn a_shift_redraws_the_clock_not_the_screen() {
        let mut s = scene(Role::Saver, Style::Vfd, true);
        // Find two moments in neighbouring ten-minute spans that differ.
        let mut at = 600.0 * 2000.0 + 30.0;
        while s.shift_at(at) == s.shift_at(at + 600.0) {
            at += 600.0;
        }
        s.update(0.0, &facts(1, 2, at));
        let r = s.update(1.0, &facts(1, 2, at + 600.0));
        let area: i64 = r.iter().map(|r| i64::from(r.2) * i64::from(r.3)).sum();
        assert!(area < i64::from(s.w) * i64::from(s.h), "{r:?}");
        assert!(!r.contains(&s.size()));
    }

    #[test]
    fn the_burn_in_shift_is_small_and_changes_slowly() {
        let s = scene(Role::Saver, Style::Vfd, false);
        let a = s.shift_at(6000.0);
        assert_eq!(a, s.shift_at(6599.0));
        for n in 0..50 {
            let (x, y) = s.shift_at(n as f64 * 600.0);
            assert!(x.abs() <= 8 && y.abs() <= 8);
        }
    }

    /// `NIRU_AFKCLOCK_PREVIEW=dir cargo test preview -- --ignored` writes
    /// pictures of every style.
    #[test]
    #[ignore]
    fn preview() {
        let dir = std::env::var("NIRU_AFKCLOCK_PREVIEW").unwrap_or_else(|_| "/tmp".into());
        let colours = Colours::new(&Palette::default(), 0xd7b36a);
        let p = Prompt {
            date: "Wed 16 Dec 2026".into(),
            label: "PASSWORD".into(),
            entry: "*****".into(),
            ..Prompt::default()
        };
        for style in Style::ALL {
            for role in [Role::Prompt, Role::Saver] {
                let mut s = Scene::new(
                    1920,
                    1200,
                    role,
                    colours.clone(),
                    Settings { style, afk: true },
                    3,
                    false,
                );
                let f = Facts {
                    hour: 23,
                    minute: 47,
                    unix: 1_000_000.2,
                    since: 1_000_000 - 42 * 60,
                    prompt: (role == Role::Prompt).then_some(&p),
                };
                s.update(0.0, &f);
                let name = format!("{dir}/afkclock-{}-{role:?}.ppm", style.as_str());
                std::fs::write(name, s.picture().ppm()).unwrap();
            }
        }
        // A card turning, a third and two thirds of the way.
        for (n, at) in [(1, FLIP * 0.3), (2, FLIP * 0.7)] {
            let mut s = Scene::new(
                1920,
                1200,
                Role::Saver,
                colours.clone(),
                Settings {
                    style: Style::Flip,
                    afk: true,
                },
                3,
                false,
            );
            let mut f = Facts {
                hour: 10,
                minute: 59,
                unix: 1_000_000.2,
                since: 1_000_000 - 42 * 60,
                prompt: None,
            };
            s.update(0.0, &f);
            f.hour = 11;
            f.minute = 0;
            s.update(1.0, &f);
            s.update(1.0 + at, &f);
            let name = format!("{dir}/afkclock-flip-turning-{n}.ppm");
            std::fs::write(name, s.picture().ppm()).unwrap();
        }
    }
}
