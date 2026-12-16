//! The `jussi` layout: a 1950s radio broadcast, a tribute to Jussi
//! Björling (1911-1960).
//!
//! A valve radio of the fifties stands under an oval portrait like the ones
//! on concert posters and in radio magazines of the time. When the lock
//! starts the radio warms up: the dial glass lights, the green magic eye
//! (an EM34-style tuning tube) begins to glow, and the needle sweeps over
//! the long and medium wave stations (Motala, Oslo, Luxembourg, Hilversum,
//! Köpenhamn, Stockholm, Göteborg, Hörby), the eye's shadow narrowing at
//! each one, until it settles on Stockholm. Meanwhile the portrait comes in
//! line by line like a picture over the wire, as a halftone print, and
//! then rests. Every [`RELOAD`] the radio tunes in again. While music plays
//! the eye closes a little and glows on the beat; a failed attempt makes it
//! flicker open in the warning colour.
//!
//! The portrait is the owner's own artwork of Jussi Björling, the NIRUX
//! Jussi theme's wallpaper, converted offline by `tools/jussi-picture.py`
//! to a 240x176 brightness map (42,240 bytes in the binary; see
//! `docs/CREDITS.md`). At run time it becomes a halftone print in six tones
//! of the active theme, and the radio takes its colours from the theme too.
//! The text strip under the radio reads RADIOTJÄNST, the station during
//! tuning, then the tune that plays (or the away time) and the clock, in
//! the theme font. RADIOTJÄNST is period flavour only: no logo is drawn and
//! nothing here claims to be official.
//!
//! Everything is drawn at the screen's own resolution with antialiased
//! shapes. The still parts are drawn once per layout; a frame then puts
//! only what changed (the needle and dial glass while tuning, the new rows
//! of the portrait, the eye, the strip) with PutImage, so the resting
//! picture costs nothing to keep on the screen. With the display off
//! nothing is drawn.
//!
//! NIRUX's arrangement of "O helga natt" (Adolphe Adam's Cantique de Noël,
//! the song Björling made his own) plays as the pause music when it is
//! installed ([`TUNE`]), on its own, again and again.

use crate::{
    chunky,
    core::TextRenderer,
    demo::{self, mix, Spots},
    display::Area,
    layout, Lock, Result,
};
use std::time::{Duration, Instant};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder};

/// The tune that plays with this layout when NIRUX has installed it, in
/// NIRUX's music folder.
pub const TUNE: &str = "nirux-13-ohelganatt.ogg";
/// The portrait: one brightness byte per sample, row by row.
const PORTRAIT: &[u8] = include_bytes!("../assets/jussi.bin");
pub const PW: usize = 240;
pub const PH: usize = 176;

/// The scene in its own units; it is drawn at `s` pixels a unit.
pub const UW: f32 = 1000.0;
pub const UH: f32 = 1010.0;
/// At most this many pixels a unit, so a 4K screen keeps a sane amount of
/// memory (the scene is then at most 1350 pixels wide).
const MAX_SCALE: f32 = 1.35;

/// The radio's story, in seconds from the start of a cycle.
const WARM: f32 = 2.5;
const SWEEP_START: f32 = 2.2;
const SWEEP_TURN: f32 = 6.2;
const SWEEP_END: f32 = 11.0;
const BUILD_START: f32 = 3.0;
const BUILD_END: f32 = 18.0;
/// The radio tunes in again this long after a cycle began.
pub const RELOAD: f32 = 300.0;
/// Frame intervals: while something moves, and at rest.
const RESTING: Duration = Duration::from_millis(1000);
/// At most this many image bytes in one request.
const MAX_IMAGE_BYTES: usize = 200_000;

/// The station the needle settles on, on the medium wave row.
const HOME: f32 = 0.52;
/// Long wave and medium wave stations: name and place on the scale (0..1).
const LONG_WAVE: [(&str, f32); 3] = [("Luxembourg", 0.24), ("Motala", 0.55), ("Oslo", 0.8)];
const MEDIUM_WAVE: [(&str, f32); 5] = [
    ("Hilversum", 0.12),
    ("Köpenhamn", 0.32),
    ("Stockholm", HOME),
    ("Göteborg", 0.71),
    ("Hörby", 0.88),
];
/// Kilohertz under the medium wave scale.
const KHZ: [(&str, f32); 6] = [
    ("520", 0.0),
    ("600", 0.2),
    ("700", 0.4),
    ("850", 0.6),
    ("1100", 0.8),
    ("1600", 1.0),
];

// ---- places in the scene, in units -------------------------------------------

const OVAL: (f32, f32, f32, f32) = (500.0, 240.0, 284.0, 208.0);
const CAPTION_Y: f32 = 498.0;
const CABINET: (f32, f32, f32, f32) = (30.0, 528.0, 970.0, 952.0);
const GLASS: (f32, f32, f32, f32) = (80.0, 566.0, 920.0, 706.0);
/// The scale on the glass, left and right.
const SCALE: (f32, f32) = (160.0, 900.0);
const GRILLE: (f32, f32, f32, f32) = (80.0, 728.0, 600.0, 922.0);
const EYE: (f32, f32, f32) = (775.0, 786.0, 42.0);
const KNOBS: [(f32, f32); 2] = [(688.0, 884.0), (862.0, 884.0)];
const STRIP: (f32, f32, f32, f32) = (30.0, 964.0, 970.0, 1010.0);

/// The brightness map, unpacked once.
fn portrait() -> &'static [u8] {
    PORTRAIT
}

/// What the scene shows at one moment, quantised so that equal values
/// draw the same pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// How lit the dial glass is, 0..64 in steps of 4.
    pub glass: u8,
    /// The needle on the scale, in 1/4096.
    pub needle: u16,
    /// How far the portrait has come in, 0..1024 of its height.
    pub reveal: u16,
    /// Whether the scan line shows at the edge of the portrait.
    pub scanning: bool,
    /// The eye: glow 0..64 in steps of 2, the two shadows' widths in
    /// degrees (even) and
    /// whether it shows the warning colour.
    pub eye: (u8, u8, u8, bool),
    /// The text in the middle of the strip.
    pub status: String,
    pub clock: String,
}

/// What the lock tells the scene.
#[derive(Clone, Copy, Debug, Default)]
pub struct Facts<'a> {
    /// "HH:MM".
    pub clock: &'a str,
    /// "afk 3 min".
    pub away: &'a str,
    /// "Artist - Title" of the tune that plays.
    pub tune: Option<&'a str>,
    /// 0..1 on a beat of the music, fading.
    pub flash: f32,
    /// A failed attempt is being shown.
    pub wrong: bool,
    /// The appearance contract's reduced motion: the radio is tuned and
    /// the portrait in at once, and the eye keeps still.
    pub reduced: bool,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The needle (0..1 of the scale) `t` seconds into cycle `cycle`.
pub fn needle(cycle: u64, t: f32) -> f32 {
    let start = if cycle == 0 { 0.03 } else { HOME };
    if t <= SWEEP_START {
        return start;
    }
    if t < SWEEP_TURN {
        let x = smooth((t - SWEEP_START) / (SWEEP_TURN - SWEEP_START));
        return start + (0.95 - start) * x;
    }
    if t < SWEEP_END {
        // Back, a little past the station, and settled on it.
        let x = (t - SWEEP_TURN) / (SWEEP_END - SWEEP_TURN);
        let base = 0.95 + (HOME - 0.95) * smooth(x * 1.15);
        let wobble = 0.018 * (-(x * 5.0)).exp() * (x * 14.0).sin() * smooth(x * 3.0);
        let settle = smooth((x - 0.85) / 0.15);
        return base - wobble * (1.0 - settle) + (HOME - base) * settle;
    }
    HOME
}

/// How strongly a station comes in at needle position `p`, 0..1, and its
/// name.
pub fn signal(p: f32) -> (f32, &'static str) {
    LONG_WAVE
        .iter()
        .chain(MEDIUM_WAVE.iter())
        .map(|&(name, at)| {
            let d = (p - at) / 0.022;
            let strength = if at == HOME { 1.0 } else { 0.8 };
            (strength * (-d * d).exp(), name)
        })
        .fold((0.0, ""), |a, b| if b.0 > a.0 { b } else { a })
}

/// The scene `t` seconds after the lock began.
pub fn look(t: f32, facts: &Facts) -> Look {
    let t = t.max(0.0);
    let (cycle, tc) = if facts.reduced {
        (0, BUILD_END + 1.0)
    } else {
        ((t / RELOAD) as u64, t.rem_euclid(RELOAD))
    };
    let total = if facts.reduced { WARM * 4.0 } else { t };
    let lit = smooth(total / WARM);
    let glow = smooth((total - 0.6) / WARM);
    let p = needle(cycle, tc);
    let (strength, station) = signal(p);
    let tuned = tc >= SWEEP_END;
    let reveal = ((tc - BUILD_START) / (BUILD_END - BUILD_START)).clamp(0.0, 1.0);
    let flash = if facts.reduced { 0.0 } else { facts.flash };
    let mut top = 82.0 - 76.0 * strength;
    let mut bottom = 52.0 - 49.0 * strength.powf(0.7);
    let mut glow = glow;
    if tuned {
        top = 6.0 - 4.0 * flash;
        bottom = 3.0 - 2.0 * flash;
        glow = (glow * (0.86 + 0.14 * flash)).min(1.0);
    }
    let mut warn = false;
    if facts.wrong {
        // Wide open and flickering, as when the station is lost.
        warn = true;
        let flicker = ((t * 23.0).sin() * (t * 7.3).sin()).abs();
        top = 120.0;
        bottom = 90.0;
        glow = 0.55 + 0.45 * flicker;
    }
    // The dial flickers too while a failure shows.
    let lit = if warn {
        lit * (0.72 + 0.28 * ((t * 17.0).sin() * (t * 5.1).cos()).abs())
    } else {
        lit
    };
    let status = if !tuned {
        if strength > 0.35 {
            station.to_uppercase()
        } else {
            String::new()
        }
    } else if let Some(tune) = facts.tune {
        tune.to_string()
    } else {
        facts.away.to_string()
    };
    Look {
        glass: ((lit * 16.0).round() * 4.0) as u8,
        needle: (p.clamp(0.0, 1.0) * 4096.0).round() as u16,
        reveal: (reveal * 1024.0).round() as u16,
        scanning: reveal > 0.0 && reveal < 1.0,
        eye: (
            ((glow.clamp(0.0, 1.0) * 32.0).round() * 2.0) as u8,
            ((top / 2.0).round() * 2.0).clamp(0.0, 180.0) as u8,
            ((bottom / 2.0).round() * 2.0).clamp(0.0, 180.0) as u8,
            warn,
        ),
        status,
        clock: facts.clock.to_string(),
    }
}

/// Whether the scene moves at `t` (the radio warms, tunes or the portrait
/// comes in).
pub fn moving(t: f32, reduced: bool) -> bool {
    if reduced {
        return false;
    }
    let tc = t.rem_euclid(RELOAD);
    t < WARM * 2.0 || tc < BUILD_END.max(SWEEP_END) + 0.2
}

// ---- colours ---------------------------------------------------------------------

/// The scene's colours, all from the theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Colours {
    pub bg: u32,
    pub fg: u32,
    pub muted: u32,
    pub border: u32,
    pub accent: u32,
    pub warning: u32,
    /// The halftone's six tones, dark to light.
    pub ramp: [u32; 6],
}

impl Colours {
    pub fn new(pal: &crate::palette::Palette, warning: u32) -> Self {
        let bg = pal.background;
        let fg = pal.foreground;
        let accent = crate::ascii::banner_colour(pal.focus, fg, bg);
        // A theme whose border is as dark as the background still gets a
        // cabinet that shows.
        let border = if luma(pal.border) < luma(bg) + 18.0 {
            mix(bg, pal.muted, 0.22)
        } else {
            pal.border
        };
        let ramp = [
            mix(bg, border, 0.3),
            mix(border, accent, 0.28),
            mix(border, accent, 0.68),
            accent,
            mix(accent, fg, 0.55),
            mix(fg, 0xffffff, 0.12),
        ];
        Self {
            bg,
            fg,
            muted: pal.muted,
            border,
            accent,
            warning,
            ramp,
        }
    }
}

fn luma(c: u32) -> f32 {
    let (r, g, b) = (
        ((c >> 16) & 255) as f32,
        ((c >> 8) & 255) as f32,
        (c & 255) as f32,
    );
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

// ---- a small antialiased rasteriser ----------------------------------------------

/// An RGB picture, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Img {
    pub fn new(w: i32, h: i32, colour: u32) -> Self {
        Self {
            w: w.max(0),
            h: h.max(0),
            px: vec![colour; (w.max(0) * h.max(0)) as usize],
        }
    }

    fn blend(&mut self, x: i32, y: i32, colour: u32, a: f32) {
        if a <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let at = (y * self.w + x) as usize;
        self.px[at] = if a >= 1.0 {
            colour
        } else {
            mix(self.px[at], colour, a)
        };
    }

    /// A shape given by its signed distance in pixels (negative inside)
    /// over the box `(x0, y0, x1, y1)`, in `colour(x, y)` at `alpha`.
    fn shape(
        &mut self,
        bbox: (f32, f32, f32, f32),
        sd: impl Fn(f32, f32) -> f32,
        colour: impl Fn(f32, f32) -> u32,
        alpha: f32,
    ) {
        let x0 = (bbox.0.floor() as i32 - 1).max(0);
        let y0 = (bbox.1.floor() as i32 - 1).max(0);
        let x1 = (bbox.2.ceil() as i32 + 1).min(self.w);
        let y1 = (bbox.3.ceil() as i32 + 1).min(self.h);
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let a = (0.5 - sd(fx, fy)).clamp(0.0, 1.0) * alpha;
                if a > 0.0 {
                    self.blend(x, y, colour(fx, fy), a);
                }
            }
        }
    }
}

/// Signed distance to a rounded rectangle.
fn sd_rrect(x: f32, y: f32, r: (f32, f32, f32, f32), radius: f32) -> f32 {
    let (cx, cy) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    let (hw, hh) = ((r.2 - r.0) / 2.0 - radius, (r.3 - r.1) / 2.0 - radius);
    let (qx, qy) = ((x - cx).abs() - hw, (y - cy).abs() - hh);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

/// Signed distance to an ellipse, close enough near its edge.
fn sd_ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let (dx, dy) = ((x - cx) / rx, (y - cy) / ry);
    let k = (dx * dx + dy * dy).sqrt();
    let grad = ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt().max(1e-6);
    (k - 1.0) * k / grad
}

/// Signed distance to a segment of width `width`.
fn sd_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32), width: f32) -> f32 {
    let (px, py) = (x - a.0, y - a.1);
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let h = ((px * bx + py * by) / (bx * bx + by * by).max(1e-6)).clamp(0.0, 1.0);
    ((px - bx * h).powi(2) + (py - by * h).powi(2)).sqrt() - width / 2.0
}

// ---- the scene on one screen -------------------------------------------------

/// A rectangle in the scene's pixels: x, y, width, height.
pub type Rect = (i32, i32, i32, i32);

/// The scene drawn for one size: the still parts and the layers the
/// moving parts are made from.
pub struct Scene {
    /// Pixels a unit.
    pub s: f32,
    pub w: i32,
    pub h: i32,
    colours: Colours,
    /// Everything that stays: the frame, the caption, the cabinet.
    base: Img,
    /// The oval's box and the printed portrait in it.
    oval: Rect,
    print: Img,
    /// The dial glass, lit, with its printing.
    glass: Rect,
    glass_lit: Img,
    eye: Rect,
    strip: Rect,
    /// The strip as drawn, and the text it was drawn for.
    strip_img: Img,
    strip_text: Option<(String, String)>,
    strip_renderer: TextRenderer,
    /// What is on the screen and the look it shows, so a full repaint
    /// (on every key) only puts the picture again.
    frame: Option<(Look, Img)>,
}

impl Scene {
    pub fn new(s: f32, colours: Colours, font: &TextRenderer) -> Self {
        let s = s.max(0.05);
        let w = (UW * s).ceil() as i32;
        let h = (UH * s).ceil() as i32;
        let px = |r: (f32, f32, f32, f32)| -> Rect {
            let x0 = (r.0 * s).floor() as i32;
            let y0 = (r.1 * s).floor() as i32;
            (
                x0,
                y0,
                (r.2 * s).ceil() as i32 - x0,
                (r.3 * s).ceil() as i32 - y0,
            )
        };
        let (ocx, ocy, orx, ory) = OVAL;
        let oval = px((ocx - orx, ocy - ory, ocx + orx, ocy + ory));
        let glass = px(GLASS);
        let (ex, ey, er) = EYE;
        let eye = px((ex - er, ey - er, ex + er, ey + er));
        let strip = px(STRIP);
        let mut scene = Self {
            s,
            w,
            h,
            base: Img::new(w, h, colours.bg),
            print: Img::new(oval.2, oval.3, colours.bg),
            glass_lit: Img::new(glass.2, glass.3, colours.bg),
            strip_img: Img::new(strip.2, strip.3, colours.bg),
            strip_text: None,
            strip_renderer: font.at_size((19.0 * s).max(9.0)),
            frame: None,
            colours,
            oval,
            glass,
            eye,
            strip,
        };
        scene.draw_base(font);
        scene.draw_print();
        scene.draw_glass(font);
        scene
    }

    fn draw_base(&mut self, font: &TextRenderer) {
        let s = self.s;
        let c = self.colours.clone();
        let img = &mut self.base;
        // The oval's frame: a fine double line like a printed cameo, and
        // a faint ground inside until the picture comes.
        let (cx, cy, rx, ry) = (OVAL.0 * s, OVAL.1 * s, OVAL.2 * s, OVAL.3 * s);
        let ground = mix(c.bg, c.border, 0.18);
        img.shape(
            (cx - rx, cy - ry, cx + rx, cy + ry),
            |x, y| sd_ellipse(x, y, cx, cy, rx, ry),
            |_, _| ground,
            1.0,
        );
        let line = mix(c.bg, c.accent, 0.62);
        for (grow, width) in [(9.0, 1.6), (16.0, 0.9)] {
            let (gx, gy) = (rx + grow * s, ry + grow * s);
            img.shape(
                (cx - gx - 2.0, cy - gy - 2.0, cx + gx + 2.0, cy + gy + 2.0),
                |x, y| sd_ellipse(x, y, cx, cy, gx, gy).abs() - (width * s).max(0.6) / 2.0,
                |_, _| line,
                1.0,
            );
        }
        // Small diamonds at the top and bottom of the frame.
        for dy in [-1.0f32, 1.0] {
            let (dx0, dy0) = (cx, cy + dy * (ry + 16.0 * s));
            let r = 5.0 * s;
            img.shape(
                (dx0 - r, dy0 - r, dx0 + r, dy0 + r),
                |x, y| ((x - dx0).abs() + (y - dy0).abs()) / 1.414 - r * 0.6,
                |_, _| line,
                1.0,
            );
        }
        // The caption, with a rule on each side.
        let mut caption = font.at_size((27.0 * s).max(9.0));
        let text = "JUSSI BJÖRLING 1911-1960";
        let spacing = 4.0 * s;
        let width = caption.spaced_width(text, spacing);
        let left = (img.w as f32 - width) / 2.0;
        let baseline = (CAPTION_Y * s).round() as i32;
        caption.blend_into(&mut img.px, img.w, left, baseline, text, c.fg, 1.0, spacing);
        let mid = baseline as f32 - 10.0 * s;
        for side in [-1.0f32, 1.0] {
            let (a, b) = if side < 0.0 {
                (left - 120.0 * s, left - 22.0 * s)
            } else {
                (left + width + 22.0 * s, left + width + 120.0 * s)
            };
            img.shape(
                (a, mid - 2.0, b, mid + 2.0),
                |x, y| sd_segment(x, y, (a, mid), (b, mid), (1.2 * s).max(0.8)),
                |_, _| line,
                1.0,
            );
        }
        // The cabinet: dark lacquer, lighter at the top, a bevel inside.
        let cab = (CABINET.0 * s, CABINET.1 * s, CABINET.2 * s, CABINET.3 * s);
        let top = mix(c.border, c.fg, 0.1);
        let bottom = mix(c.border, c.bg, 0.5);
        let (cy0, cy1) = (cab.1, cab.3);
        img.shape(
            cab,
            |x, y| sd_rrect(x, y, cab, 46.0 * s),
            |_, y| mix(top, bottom, ((y - cy0) / (cy1 - cy0)).powf(0.8)),
            1.0,
        );
        let inset = 7.0 * s;
        let bevel = (cab.0 + inset, cab.1 + inset, cab.2 - inset, cab.3 - inset);
        let shine = mix(c.border, c.fg, 0.35);
        img.shape(
            cab,
            |x, y| sd_rrect(x, y, bevel, 39.0 * s).abs() - (1.0 * s).max(0.5),
            |_, _| shine,
            0.35,
        );
        // Feet.
        for x in [150.0f32, 850.0] {
            let foot = ((x - 45.0) * s, 950.0 * s, (x + 45.0) * s, 962.0 * s);
            img.shape(
                foot,
                |px, py| sd_rrect(px, py, foot, 4.0 * s),
                |_, _| mix(c.border, c.bg, 0.65),
                1.0,
            );
        }
        // The glass's chrome bezel.
        let bezel = (
            (GLASS.0 - 6.0) * s,
            (GLASS.1 - 6.0) * s,
            (GLASS.2 + 6.0) * s,
            (GLASS.3 + 6.0) * s,
        );
        let chrome_top = mix(c.muted, c.fg, 0.3);
        let chrome_bottom = mix(c.muted, c.border, 0.65);
        let (by0, by1) = (bezel.1, bezel.3);
        img.shape(
            bezel,
            |x, y| sd_rrect(x, y, bezel, 18.0 * s),
            |_, y| mix(chrome_top, chrome_bottom, (y - by0) / (by1 - by0)),
            1.0,
        );
        // The speaker: cloth with a fine weave behind brass bars.
        let grille = (GRILLE.0 * s, GRILLE.1 * s, GRILLE.2 * s, GRILLE.3 * s);
        let rim = (
            grille.0 - 4.0 * s,
            grille.1 - 4.0 * s,
            grille.2 + 4.0 * s,
            grille.3 + 4.0 * s,
        );
        img.shape(
            rim,
            |x, y| sd_rrect(x, y, rim, 20.0 * s),
            |_, _| mix(c.border, c.bg, 0.55),
            1.0,
        );
        let cloth = mix(mix(c.border, c.muted, 0.28), c.accent, 0.12);
        let cloth_dark = mix(cloth, c.bg, 0.55);
        let weave = (2.0 * s).max(1.5);
        img.shape(
            grille,
            |x, y| sd_rrect(x, y, grille, 16.0 * s),
            |x, y| {
                // A twill weave: diagonal ribs of threads.
                let rib = ((x + y) / (weave * 2.0)).fract();
                let thread = ((x - y) / weave).fract();
                let k = if rib < 0.5 { 0.15 } else { 0.5 } * (0.7 + 0.3 * thread);
                // A soft light from above.
                let light = ((y - grille.1) / (grille.3 - grille.1)).clamp(0.0, 1.0);
                mix(mix(cloth, cloth_dark, k), cloth_dark, light * 0.45)
            },
            1.0,
        );
        let brass = mix(c.accent, c.fg, 0.45);
        let brass_dark = mix(brass, c.border, 0.55);
        for k in 0..5 {
            let y = (GRILLE.1 + 33.0 + 32.0 * k as f32) * s;
            let (a, b) = ((GRILLE.0 + 22.0) * s, (GRILLE.2 - 22.0) * s);
            let half = 2.6 * s;
            img.shape(
                (a - half, y - half, b + half, y + half),
                |x, py| sd_segment(x, py, (a, y), (b, y), 2.0 * half),
                |_, py| {
                    mix(
                        brass,
                        brass_dark,
                        ((py - y + half) / (2.0 * half)).clamp(0.0, 1.0),
                    )
                },
                1.0,
            );
        }
        // The eye's bezel.
        let (ex, ey, er) = (EYE.0 * s, EYE.1 * s, EYE.2 * s);
        let ring = er + 11.0 * s;
        img.shape(
            (ex - ring, ey - ring, ex + ring, ey + ring),
            |x, y| ((x - ex).powi(2) + (y - ey).powi(2)).sqrt() - ring,
            |_, y| {
                mix(
                    chrome_top,
                    chrome_bottom,
                    ((y - ey + ring) / (2.0 * ring)).clamp(0.0, 1.0),
                )
            },
            1.0,
        );
        img.shape(
            (ex - ring, ey - ring, ex + ring, ey + ring),
            |x, y| ((x - ex).powi(2) + (y - ey).powi(2)).sqrt() - (er + 2.0 * s),
            |_, _| mix(c.bg, c.border, 0.4),
            1.0,
        );
        // Knobs: dark bakelite with a knurled edge and a pointer.
        for (i, &(kx, ky)) in KNOBS.iter().enumerate() {
            let (kx, ky, kr) = (kx * s, ky * s, 31.0 * s);
            let dark = mix(c.border, c.bg, 0.55);
            let light = mix(c.border, c.fg, 0.22);
            img.shape(
                (kx - kr, ky - kr + 3.0 * s, kx + kr, ky + kr + 3.0 * s),
                |x, y| ((x - kx).powi(2) + (y - ky - 3.0 * s).powi(2)).sqrt() - kr,
                |_, _| c.bg,
                0.5,
            );
            img.shape(
                (kx - kr, ky - kr, kx + kr, ky + kr),
                |x, y| ((x - kx).powi(2) + (y - ky).powi(2)).sqrt() - kr,
                |x, y| {
                    let d = ((x - kx + kr * 0.4).powi(2) + (y - ky + kr * 0.4).powi(2)).sqrt();
                    mix(light, dark, (d / (kr * 1.6)).clamp(0.0, 1.0))
                },
                1.0,
            );
            for n in 0..28 {
                let a = n as f32 / 28.0 * std::f32::consts::TAU;
                let (ca, sa) = (a.cos(), a.sin());
                let p0 = (kx + ca * kr * 0.84, ky + sa * kr * 0.84);
                let p1 = (kx + ca * kr * 0.98, ky + sa * kr * 0.98);
                img.shape(
                    (
                        p0.0.min(p1.0) - 2.0,
                        p0.1.min(p1.1) - 2.0,
                        p0.0.max(p1.0) + 2.0,
                        p0.1.max(p1.1) + 2.0,
                    ),
                    |x, y| sd_segment(x, y, p0, p1, (1.0 * s).max(0.6)),
                    |_, _| dark,
                    0.7,
                );
            }
            let cap = kr * 0.62;
            img.shape(
                (kx - cap, ky - cap, kx + cap, ky + cap),
                |x, y| ((x - kx).powi(2) + (y - ky).powi(2)).sqrt() - cap,
                |x, y| {
                    let d = ((x - kx + cap * 0.3).powi(2) + (y - ky + cap * 0.3).powi(2)).sqrt();
                    mix(
                        mix(light, c.fg, 0.15),
                        dark,
                        (d / (cap * 1.8)).clamp(0.0, 1.0),
                    )
                },
                1.0,
            );
            let a = if i == 0 { -2.2f32 } else { -0.9 };
            let p0 = (kx + a.cos() * cap * 0.25, ky + a.sin() * cap * 0.25);
            let p1 = (kx + a.cos() * cap * 0.85, ky + a.sin() * cap * 0.85);
            img.shape(
                (
                    p0.0.min(p1.0) - 3.0,
                    p0.1.min(p1.1) - 3.0,
                    p0.0.max(p1.0) + 3.0,
                    p0.1.max(p1.1) + 3.0,
                ),
                |x, y| sd_segment(x, y, p0, p1, (2.2 * s).max(1.0)),
                |_, _| mix(c.fg, c.border, 0.25),
                1.0,
            );
        }
        // Piano keys between the knobs, the medium wave one pressed.
        let ivory = mix(c.fg, c.muted, 0.3);
        let ivory_dark = mix(ivory, c.border, 0.45);
        for k in 0..4 {
            let x0 = (737.0 + 20.0 * k as f32) * s;
            let pressed = k == 1;
            let y0 = if pressed { 868.0 } else { 862.0 } * s;
            let key = (x0, y0, x0 + 16.0 * s, y0 + 40.0 * s);
            let (ky0, ky1) = (key.1, key.3);
            img.shape(
                key,
                |x, y| sd_rrect(x, y, key, 3.0 * s),
                |_, y| {
                    let base = if pressed { ivory_dark } else { ivory };
                    mix(
                        base,
                        ivory_dark,
                        ((y - ky0) / (ky1 - ky0)).clamp(0.0, 1.0) * 0.7,
                    )
                },
                1.0,
            );
        }
        // A thin rule above the strip.
        let ry = (STRIP.1 + 2.0) * s;
        let (a, b) = (120.0 * s, 880.0 * s);
        img.shape(
            (a, ry - 2.0, b, ry + 2.0),
            |x, y| sd_segment(x, y, (a, ry), (b, ry), (0.8 * s).max(0.6)),
            |_, _| mix(c.bg, c.border, 0.9),
            1.0,
        );
    }

    /// The portrait as a halftone print in the theme's six tones, over the
    /// oval's ground.
    fn draw_print(&mut self) {
        let s = self.s;
        let c = &self.colours;
        let (ox, oy, ow, oh) = self.oval;
        let (cx, cy, rx, ry) = (OVAL.0 * s, OVAL.1 * s, OVAL.2 * s, OVAL.3 * s);
        let pic = portrait();
        // Screen cells about seven units apart, at least four pixels, on a
        // 45 degree screen like a newspaper's.
        let cell = (7.0 * s).max(4.0);
        let inv = std::f32::consts::FRAC_1_SQRT_2 / cell;
        let sample = |u: f32, v: f32| -> f32 {
            let x = (u * PW as f32 - 0.5).clamp(0.0, (PW - 1) as f32);
            let y = (v * PH as f32 - 0.5).clamp(0.0, (PH - 1) as f32);
            let (x0, y0) = (x as usize, y as usize);
            let (x1, y1) = ((x0 + 1).min(PW - 1), (y0 + 1).min(PH - 1));
            let (fx, fy) = (x - x0 as f32, y - y0 as f32);
            let at = |x: usize, y: usize| f32::from(pic[y * PW + x]) / 255.0;
            let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * fx;
            let bottom = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * fx;
            top + (bottom - top) * fy
        };
        let ground = self.base.px.clone();
        let base_w = self.base.w;
        for py in 0..oh {
            for px in 0..ow {
                let (x, y) = ((ox + px) as f32 + 0.5, (oy + py) as f32 + 0.5);
                let at = (py * ow + px) as usize;
                let under = {
                    let (bx, by) = (ox + px, oy + py);
                    if bx >= 0 && by >= 0 && bx < base_w && by < self.base.h {
                        ground[(by * base_w + bx) as usize]
                    } else {
                        c.bg
                    }
                };
                let edge = (0.5 - sd_ellipse(x, y, cx, cy, rx, ry)).clamp(0.0, 1.0);
                if edge <= 0.0 {
                    self.print.px[at] = under;
                    continue;
                }
                let (u, v) = ((x - (cx - rx)) / (2.0 * rx), (y - (cy - ry)) / (2.0 * ry));
                // A little more contrast, so the face stands out of the
                // backdrop as in a printed portrait.
                let raw = sample(u, v);
                let mut tone = (raw * 0.45 + smooth(raw) * 0.55).powf(1.35);
                // A soft vignette into the frame.
                let (dx, dy) = ((x - cx) / rx, (y - cy) / ry);
                let rho = (dx * dx + dy * dy).sqrt();
                tone *= 1.0 - smooth((rho - 0.84) / 0.2) * 0.75;
                let k = (tone.clamp(0.0, 1.0) * 5.0).min(4.9999);
                let lo = k as usize;
                let f = k - lo as f32;
                // The cell's centre in the rotated screen.
                let (a, b) = ((x + y) * inv, (x - y) * inv);
                let (da, db) = (a - a.round(), b - b.round());
                let dist = (da * da + db * db).sqrt() * cell;
                let radius = (f / std::f32::consts::PI).sqrt() * cell;
                let cover = (radius - dist + 0.5).clamp(0.0, 1.0);
                let ink = mix(c.ramp[lo], c.ramp[(lo + 1).min(5)], cover);
                self.print.px[at] = mix(under, ink, edge);
            }
        }
    }

    /// The dial glass, lit, with its scales, stations and numbers.
    fn draw_glass(&mut self, font: &TextRenderer) {
        let s = self.s;
        let c = self.colours.clone();
        let (gx, gy, gw, gh) = self.glass;
        let img = &mut self.glass_lit;
        let light = mix(c.fg, c.accent, 0.2);
        let edge = mix(c.accent, c.border, 0.35);
        let (cx, cy) = (gw as f32 / 2.0, gh as f32 / 2.0);
        for y in 0..gh {
            for x in 0..gw {
                let (dx, dy) = ((x as f32 - cx) / cx, (y as f32 - cy) / cy);
                let d = (dx * dx * 0.8 + dy * dy * 0.5).min(1.0);
                // A faint diagonal sheen, as on curved glass.
                let band = ((x as f32 - cx * 0.55) - (y as f32 - cy) * 1.8) / (cx * 0.18);
                let sheen = (-band * band).exp() * 0.12;
                img.px[(y * gw + x) as usize] = mix(mix(light, edge, d), 0xffffff, sheen);
            }
        }
        let ink = mix(c.bg, c.border, 0.4);
        // Units on the glass, local pixels.
        let lx = |u: f32| u * s - gx as f32;
        let ly = |u: f32| u * s - gy as f32;
        let mut names = font.at_size((15.0 * s).max(7.0));
        let mut small = font.at_size((11.0 * s).max(6.0));
        let scale_x = |p: f32| lx(SCALE.0 + (SCALE.1 - SCALE.0) * p);
        for (row, label, stations, line_y) in [
            (0, "LV", &LONG_WAVE[..], 618.0f32),
            (1, "MV", &MEDIUM_WAVE[..], 672.0),
        ] {
            let yl = ly(line_y);
            let (a, b) = (scale_x(0.0), scale_x(1.0));
            img.shape(
                (a, yl - 2.0, b, yl + 2.0),
                |x, y| sd_segment(x, y, (a, yl), (b, yl), (1.0 * s).max(0.7)),
                |_, _| ink,
                0.9,
            );
            for i in 0..=74 {
                let p = i as f32 / 74.0;
                let x = scale_x(p);
                let tall = if i % 5 == 0 { 8.0 } else { 4.5 } * s;
                img.shape(
                    (x - 2.0, yl, x + 2.0, yl + tall + 1.0),
                    |px, py| sd_segment(px, py, (x, yl), (x, yl + tall), (0.9 * s).max(0.6)),
                    |_, _| ink,
                    0.85,
                );
            }
            let w = names.spaced_width(label, 0.0);
            names.blend_into(
                &mut img.px,
                img.w,
                lx(GLASS.0 + 22.0),
                (ly(line_y) - 2.0 * s).round() as i32,
                label,
                ink,
                0.75,
                0.0,
            );
            let _ = w;
            for &(name, at) in stations {
                let x = scale_x(at);
                let r = 2.6 * s;
                img.shape(
                    (x - r, yl - r, x + r, yl + r),
                    |px, py| ((px - x).powi(2) + (py - yl).powi(2)).sqrt() - r,
                    |_, _| ink,
                    1.0,
                );
                let w = names.spaced_width(name, 0.0);
                names.blend_into(
                    &mut img.px,
                    img.w,
                    x - w / 2.0,
                    (yl - 9.0 * s).round() as i32,
                    name,
                    ink,
                    0.95,
                    0.0,
                );
            }
            if row == 1 {
                for &(khz, at) in &KHZ {
                    let x = scale_x(at);
                    let w = small.spaced_width(khz, 0.0);
                    small.blend_into(
                        &mut img.px,
                        img.w,
                        x - w / 2.0,
                        (yl + 23.0 * s).round() as i32,
                        khz,
                        ink,
                        0.7,
                        0.0,
                    );
                }
            }
        }
        let kc = "kHz";
        let w = small.spaced_width(kc, 0.0);
        small.blend_into(
            &mut img.px,
            img.w,
            lx(GLASS.0 + 22.0) + names.spaced_width("MV", 0.0) / 2.0 - w / 2.0,
            ly(GLASS.3 - 11.0).round() as i32,
            kc,
            ink,
            0.6,
            0.0,
        );
    }

    /// The strip for these texts: RADIOTJÄNST, the status and the clock.
    fn draw_strip(&mut self, status: &str, clock: &str) {
        let key = (status.to_string(), clock.to_string());
        if self.strip_text.as_ref() == Some(&key) {
            return;
        }
        let s = self.s;
        let c = self.colours.clone();
        let (sx, sy, sw, sh) = self.strip;
        let img = &mut self.strip_img;
        for y in 0..sh {
            for x in 0..sw {
                let (bx, by) = (sx + x, sy + y);
                img.px[(y * sw + x) as usize] =
                    if bx >= 0 && by >= 0 && bx < self.base.w && by < self.base.h {
                        self.base.px[(by * self.base.w + bx) as usize]
                    } else {
                        c.bg
                    };
            }
        }
        let r = &mut self.strip_renderer;
        let baseline = (sh as f32 * 0.74).round() as i32;
        let pad = 40.0 * s;
        let spacing = 3.0 * s;
        let name = "RADIOTJÄNST";
        let left_end = pad + r.spaced_width(name, spacing);
        r.blend_into(
            &mut img.px,
            img.w,
            pad,
            baseline,
            name,
            c.accent,
            1.0,
            spacing,
        );
        let cw = r.spaced_width(clock, 0.0);
        let clock_left = sw as f32 - pad - cw;
        r.blend_into(
            &mut img.px,
            img.w,
            clock_left,
            baseline,
            clock,
            c.fg,
            1.0,
            0.0,
        );
        let room = (clock_left - left_end - 40.0 * s).max(0.0) as i32;
        let mut measure = |t: &str| i32::from(r.width(t));
        let text = layout::ellipsize(status, room, &mut measure);
        let tw = r.spaced_width(&text, 0.0);
        let mid = (left_end + clock_left) / 2.0;
        r.blend_into(
            &mut img.px,
            img.w,
            mid - tw / 2.0,
            baseline,
            &text,
            c.muted,
            1.0,
            0.0,
        );
        self.strip_text = Some(key);
    }

    /// The colour of the scene's pixel (x, y) for `look`.
    fn pixel(&self, x: i32, y: i32, look: &Look) -> u32 {
        let s = self.s;
        let c = &self.colours;
        let inside = |r: Rect| x >= r.0 && y >= r.1 && x < r.0 + r.2 && y < r.1 + r.3;
        let (sx, sy, sw, _) = self.strip;
        if inside(self.strip) {
            return self.strip_img.px[((y - sy) * sw + (x - sx)) as usize];
        }
        if inside(self.glass) {
            let (gx, gy, gw, _) = self.glass;
            let lit = self.glass_lit.px[((y - gy) * gw + (x - gx)) as usize];
            let under = self.base.px[(y * self.w + x) as usize];
            let dark = mix(c.bg, c.border, 0.55);
            let b = f32::from(look.glass) / 64.0;
            let mut out = mix(mix(lit, dark, 0.86), lit, b);
            // The needle: red-brown with a soft shadow.
            let p = f32::from(look.needle) / 4096.0;
            let nx = (SCALE.0 + (SCALE.1 - SCALE.0) * p) * s;
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (top, bottom) = ((GLASS.1 + 8.0) * s, (GLASS.3 - 8.0) * s);
            let width = (2.8 * s).max(1.4);
            let shadow = sd_segment(
                fx,
                fy,
                (nx + 2.0 * s, top + 2.0 * s),
                (nx + 2.0 * s, bottom + 2.0 * s),
                width * 1.6,
            );
            out = mix(
                out,
                c.bg,
                (0.5 - shadow).clamp(0.0, 1.0) * 0.22 * b.max(0.3),
            );
            let d = sd_segment(fx, fy, (nx, top), (nx, bottom), width);
            let needle = mix(c.warning, c.bg, 0.2);
            out = mix(out, needle, (0.5 - d).clamp(0.0, 1.0));
            // The rounded corners show the bezel behind.
            let glass = (GLASS.0 * s, GLASS.1 * s, GLASS.2 * s, GLASS.3 * s);
            let a = (0.5 - sd_rrect(fx, fy, glass, 12.0 * s)).clamp(0.0, 1.0);
            return mix(under, out, a);
        }
        if inside(self.eye) {
            let under = self.base.px[(y * self.w + x) as usize];
            return self.eye_pixel(x, y, look, under);
        }
        if inside(self.oval) {
            let (ox, oy, ow, oh) = self.oval;
            let row = ((f32::from(look.reveal) / 1024.0) * oh as f32).round() as i32;
            let py = y - oy;
            let printed = self.print.px[(py * ow + (x - ox)) as usize];
            let under = self.base.px[(y * self.w + x) as usize];
            if look.scanning && (py - row).abs() <= 1 && printed != under {
                let line = mix(c.accent, c.fg, 0.6);
                let a = if py == row { 0.85 } else { 0.35 };
                let shown = if py < row { printed } else { under };
                return mix(shown, line, a);
            }
            return if py < row { printed } else { under };
        }
        self.base.px[(y * self.w + x) as usize]
    }

    fn eye_pixel(&self, x: i32, y: i32, look: &Look, under: u32) -> u32 {
        let s = self.s;
        let c = &self.colours;
        let (ex, ey, er) = (EYE.0 * s, EYE.1 * s, EYE.2 * s);
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let (dx, dy) = (fx - ex, fy - ey);
        let dist = (dx * dx + dy * dy).sqrt();
        let window = (0.5 - (dist - er)).clamp(0.0, 1.0);
        if window <= 0.0 {
            return under;
        }
        let r = dist / er;
        let (glow, top, bottom, warn) = look.eye;
        let glow = f32::from(glow) / 64.0;
        let tint = if warn {
            c.warning
        } else {
            mix(c.accent, 0x60ff90, 0.18)
        };
        let lit = mix(tint, 0xffffff, 0.25);
        let glass = mix(c.bg, tint, 0.07);
        let mut out = glass;
        if r < 0.33 {
            // The cap over the cathode, with a lit rim.
            let rim = (1.0 - ((r - 0.31) / 0.03).abs()).clamp(0.0, 1.0);
            out = mix(mix(c.bg, c.border, 0.25), tint, rim * 0.5 * glow);
        } else if r < 0.96 {
            let ang = dy.atan2(dx).to_degrees();
            let gap = |centre: f32, width: f32| -> f32 {
                let d = ((ang - centre + 540.0).rem_euclid(360.0) - 180.0).abs();
                let px = (width / 2.0 - d).to_radians() * dist;
                (px + 0.5).clamp(0.0, 1.0)
            };
            let shadow = gap(-90.0, f32::from(top)).max(gap(90.0, f32::from(bottom)));
            let fall = 1.0 - (r - 0.33) / 0.63 * 0.55;
            let fan = glow * fall * (1.0 - shadow * 0.88);
            out = mix(glass, lit, fan.clamp(0.0, 1.0));
            // A soft edge out to the glass.
            let outer = smooth((r - 0.9) / 0.06);
            out = mix(out, glass, outer);
        }
        mix(under, out, window)
    }

    /// The pixels of `rect`, row by row.
    pub fn compose(&self, rect: Rect, look: &Look) -> Vec<u32> {
        let (x0, y0, w, h) = rect;
        let mut out = Vec::with_capacity((w.max(0) * h.max(0)) as usize);
        for y in y0..y0 + h {
            for x in x0..x0 + w {
                out.push(self.pixel(x, y, look));
            }
        }
        out
    }

    /// Get the strip ready for `look`.
    pub fn prepare(&mut self, look: &Look) {
        let (status, clock) = (look.status.clone(), look.clock.clone());
        self.draw_strip(&status, &clock);
    }

    /// The parts that differ between `old` and `new`, in scene pixels.
    pub fn changes(&self, old: &Look, new: &Look) -> Vec<Rect> {
        let mut out = Vec::new();
        if old.glass != new.glass {
            out.push(self.glass);
        } else if old.needle != new.needle {
            // Only the band the needle and its shadow left and entered.
            let x = |n: u16| (SCALE.0 + (SCALE.1 - SCALE.0) * f32::from(n) / 4096.0) * self.s;
            let (a, b) = (
                x(old.needle).min(x(new.needle)),
                x(old.needle).max(x(new.needle)),
            );
            let pad = 6.0 * self.s + 3.0;
            let (gx, gy, gw, gh) = self.glass;
            let x0 = ((a - pad).floor() as i32).max(gx);
            let x1 = ((b + pad).ceil() as i32).min(gx + gw);
            if x1 > x0 {
                out.push((x0, gy, x1 - x0, gh));
            }
        }
        if old.eye != new.eye {
            out.push(self.eye);
        }
        if old.status != new.status || old.clock != new.clock {
            out.push(self.strip);
        }
        if old.reveal != new.reveal || old.scanning != new.scanning {
            let (ox, oy, ow, oh) = self.oval;
            let row = |r: u16| (f32::from(r) / 1024.0 * oh as f32).round() as i32;
            let (a, b) = (
                row(old.reveal).min(row(new.reveal)),
                row(old.reveal).max(row(new.reveal)),
            );
            let (a, b) = if new.reveal < old.reveal {
                (0, oh)
            } else {
                (a, b)
            };
            let y0 = (a - 2).max(0);
            let y1 = (b + 2).min(oh);
            if y1 > y0 {
                out.push((ox, oy + y0, ow, y1 - y0));
            }
        }
        out
    }

    pub fn size(&self) -> Rect {
        (0, 0, self.w, self.h)
    }

    /// Bring the kept frame up to `look`; returns the parts that changed.
    pub fn update(&mut self, look: &Look) -> Vec<Rect> {
        self.prepare(look);
        let rects = match &self.frame {
            Some((old, _)) => self.changes(old, look),
            None => vec![self.size()],
        };
        let mut img = match self.frame.take() {
            Some((_, img)) => img,
            None => Img::new(self.w, self.h, self.colours.bg),
        };
        for &r in &rects {
            let px = self.compose(r, look);
            let (x0, y0, w, h) = r;
            for row in 0..h {
                let from = (row * w) as usize;
                let at = ((y0 + row) * img.w + x0) as usize;
                img.px[at..at + w as usize].copy_from_slice(&px[from..from + w as usize]);
            }
        }
        self.frame = Some((look.clone(), img));
        rects
    }

    /// The kept frame's pixels of `rect`, row by row.
    pub fn pixels(&self, rect: Rect) -> Vec<u32> {
        let Some((_, img)) = &self.frame else {
            return Vec::new();
        };
        let (x0, y0, w, h) = rect;
        let mut out = Vec::with_capacity((w.max(0) * h.max(0)) as usize);
        for y in y0..y0 + h {
            let at = (y * img.w + x0) as usize;
            out.extend_from_slice(&img.px[at..at + w as usize]);
        }
        out
    }
}

// ---- placing the scene on the monitors ---------------------------------------

/// One monitor: where the scene goes (top left, scale) and the room for
/// the prompt below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub s: f32,
    pub prompt_top: i32,
    pub prompt_bottom: i32,
}

/// Lay out one monitor with room for a prompt block of `block` pixels
/// (none for 0). `None` for a monitor too small for the scene.
pub fn arrange(area: Area, block: i32) -> (Option<Place>, i32, i32) {
    let (x, y) = (i32::from(area.x), i32::from(area.y));
    let (w, h) = (i32::from(area.width).max(1), i32::from(area.height).max(1));
    let margin = (h * 3 / 100).max(4);
    let room_h = if block > 0 {
        h - block - 3 * margin
    } else {
        h - 2 * margin
    };
    let room_w = w * 94 / 100;
    let s = (room_w as f32 / UW).min(room_h as f32 / UH).min(MAX_SCALE);
    let sh = (UH * s).ceil() as i32;
    let sw = (UW * s).ceil() as i32;
    if s < 0.18 {
        return (None, y + margin, y + h - margin);
    }
    let top = if block > 0 {
        let total = sh + margin + block;
        y + ((h - total) / 2).max(margin)
    } else {
        y + (h - sh) / 2
    };
    let place = Place {
        x: x + (w - sw) / 2,
        y: top,
        s,
        prompt_top: top + sh + margin,
        prompt_bottom: y + h - margin,
    };
    (Some(place), place.prompt_top, place.prompt_bottom)
}

/// The layout's state between frames.
#[derive(Default)]
pub struct State {
    screens: Vec<(Place, Scene)>,
    /// The colours and scale the scenes were drawn for.
    key: Option<(Colours, Vec<u32>)>,
    frame: Duration,
    next: Option<Instant>,
    start: Option<Instant>,
    flash: f32,
    bass: f32,
    last: Option<Instant>,
}

impl Lock {
    pub(crate) fn jussi_layout(&mut self, area: Area) -> Spots {
        let screens = if self.outputs.is_empty() {
            vec![area]
        } else {
            self.outputs.clone()
        };
        let u = i32::from(self.renderer.line_height()).max(1);
        let clock_ascent = self
            .clock_renderer
            .ink("0123456789-:")
            .map_or(i32::from(self.clock_renderer.ascent()), |i| -i.1);
        let info_ascent = i32::from(self.info_renderer.ascent());
        let music = self.music.is_some();
        let block = demo::prompt_block(u, clock_ascent, music);
        let colours = Colours::new(&self.cfg.palette, self.cfg.warning);
        let mut out = None;
        let mut places = Vec::new();
        for screen in screens {
            let prompt = screen == area;
            let (place, top, bottom) = arrange(screen, if prompt { block } else { 0 });
            if prompt {
                let s = chunky::Screen {
                    place: None,
                    cw: 0,
                    ch: 0,
                    bezel: 0,
                    prompt_top: top,
                    prompt_bottom: bottom,
                };
                out = Some(chunky::spots(&s, u, clock_ascent, info_ascent, music));
            }
            if let Some(place) = place {
                places.push(place);
            }
        }
        // Scenes are drawn again only for a new size or new colours.
        let key = (
            colours.clone(),
            places.iter().map(|p| p.s.to_bits()).collect::<Vec<_>>(),
        );
        if self.jussi.key.as_ref() != Some(&key) {
            self.jussi.screens = places
                .iter()
                .map(|&p| (p, Scene::new(p.s, colours.clone(), &self.renderer)))
                .collect();
            self.jussi.key = Some(key);
        } else {
            for (screen, &place) in self.jussi.screens.iter_mut().zip(places.iter()) {
                screen.0 = place;
            }
        }
        let pixels = places
            .iter()
            .map(|p| i64::from((UW * p.s) as i32) * i64::from((UH * p.s) as i32) / 6)
            .sum();
        self.jussi.frame = demo::frame_for(pixels);
        out.unwrap_or(Spots {
            info: 0,
            clock: 0,
            entry: 0,
            away: 0,
            rows: 0,
            step: u,
            limit: 0,
        })
    }

    fn jussi_look(&mut self) -> (Look, bool) {
        let now = Instant::now();
        let start = *self.jussi.start.get_or_insert(now);
        let t = now.saturating_duration_since(start).as_secs_f32();
        // `[jussi] retune = false`: tuned once, the radio then rests.
        let t = if self.cfg.variants.jussi_retune {
            t
        } else {
            t.min(RELOAD - 1.0)
        };
        let dt = self.jussi.last.map_or(0.0, |last| {
            now.saturating_duration_since(last).as_secs_f32()
        });
        self.jussi.last = Some(now);
        let spectrum = self
            .visual
            .as_mut()
            .and_then(crate::visual::Visual::spectrum)
            .map(|values| {
                let low = &values[..values.len().min(6)];
                low.iter().sum::<f32>() / low.len().max(1) as f32
            });
        let following = spectrum.is_some() && !self.cfg.reduced_motion;
        let st = &mut self.jussi;
        (st.flash, st.bass) = demo::beat(st.flash, spectrum.unwrap_or(0.0), st.bass, dt);
        let clock = chrono::Local::now().format("%H:%M").to_string();
        let away = crate::core::away_text(self.started.elapsed().as_secs());
        let wrong = self.state == crate::State::Wrong;
        let facts = Facts {
            clock: &clock,
            away: &away,
            tune: self.music_tune.as_deref(),
            // Quantised, so a fading beat redraws the eye a few times.
            flash: (st.flash * 6.0).round() / 6.0,
            wrong,
            reduced: self.cfg.reduced_motion,
        };
        let look = look(t, &facts);
        let busy = moving(t, self.cfg.reduced_motion) || following || st.flash > 0.01 || wrong;
        (look, busy)
    }

    /// Draw the scenes into the backing pixmap: everything with `full`,
    /// otherwise what changed. Returns the screen rectangles drawn.
    pub(crate) fn jussi_paint(&mut self, full: bool) -> Result<Vec<Rect>> {
        let now = Instant::now();
        let (look, busy) = self.jussi_look();
        let st = &mut self.jussi;
        let s = &self.surface;
        let big_endian = s.c.setup().image_byte_order == ImageOrder::MSB_FIRST;
        let mut drawn = Vec::new();
        for (place, scene) in st.screens.iter_mut() {
            let changed = scene.update(&look);
            let rects = if full { vec![scene.size()] } else { changed };
            for (rx, ry, rw, rh) in rects {
                if rw <= 0 || rh <= 0 {
                    continue;
                }
                let step = (MAX_IMAGE_BYTES / (rw as usize * 4)).max(1) as i32;
                let mut y = ry;
                while y < ry + rh {
                    let end = (y + step).min(ry + rh);
                    let pixels = scene.pixels((rx, y, rw, end - y));
                    let bytes: Vec<u8> = pixels
                        .iter()
                        .flat_map(|p| {
                            if big_endian {
                                p.to_be_bytes()
                            } else {
                                p.to_le_bytes()
                            }
                        })
                        .collect();
                    s.c.put_image(
                        ImageFormat::Z_PIXMAP,
                        s.back,
                        s.gc,
                        rw.clamp(0, i32::from(u16::MAX)) as u16,
                        (end - y).clamp(0, i32::from(u16::MAX)) as u16,
                        layout::clamp16(place.x + rx),
                        layout::clamp16(place.y + y),
                        0,
                        s.depth,
                        &bytes,
                    )?;
                    y = end;
                }
                drawn.push((place.x + rx, place.y + ry, rw, rh));
            }
        }
        let frame = if busy {
            st.frame.max(demo::FRAME)
        } else {
            RESTING
        };
        let due = st
            .next
            .map_or(now, |due| due.max(now.checked_sub(frame).unwrap_or(now)));
        st.next = Some(due + frame);
        Ok(drawn)
    }

    pub(crate) fn jussi_tick(&mut self, display_on: bool) -> Result<()> {
        if !display_on || self.jussi.next.map_or(true, |due| Instant::now() < due) {
            return Ok(());
        }
        for (x, y, w, h) in self.jussi_paint(false)? {
            self.surface.present_rect(
                layout::clamp16(x),
                layout::clamp16(y),
                w.clamp(0, i32::from(u16::MAX)) as u16,
                h.clamp(0, i32::from(u16::MAX)) as u16,
            )?;
        }
        Ok(())
    }

    pub(crate) fn jussi_timeout(&self, display_on: bool) -> Option<Duration> {
        if !display_on || self.cfg.layout != crate::config::Layout::Jussi {
            return None;
        }
        Some(self.jussi.next.map_or(Duration::ZERO, |due| {
            due.saturating_duration_since(Instant::now())
        }))
    }
}

/// For tests and previews: a renderer of the theme font.
#[cfg(test)]
fn test_font() -> Option<TextRenderer> {
    let path = crate::core::find_font(None);
    if path.is_empty() {
        return None;
    }
    TextRenderer::new(&path, 16.0, &x11rb::protocol::xproto::Setup::default()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i16, y: i16, width: u16, height: u16) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    fn facts() -> Facts<'static> {
        Facts {
            clock: "12:34",
            away: "afk 3 min",
            tune: None,
            ..Facts::default()
        }
    }

    fn jussi_colours() -> Colours {
        let pal = crate::palette::Palette {
            background: 0,
            foreground: 0xe4ddc7,
            muted: 0xa2aa94,
            border: 0x344438,
            focus: 0xa8ba8c,
        };
        Colours::new(&pal, crate::config::DEFAULT_WARNING)
    }

    #[test]
    fn the_portrait_is_the_converted_artwork() {
        assert_eq!(PORTRAIT.len(), PW * PH);
        // A picture: dark and light both plenty, and a face in the upper
        // middle brighter than the corners.
        let dark = PORTRAIT.iter().filter(|&&v| v < 60).count();
        let light = PORTRAIT.iter().filter(|&&v| v > 190).count();
        assert!(dark > 4000 && light > 1500, "{dark} {light}");
        let at = |x: usize, y: usize| u32::from(PORTRAIT[y * PW + x]);
        let face: u32 = (60..80)
            .flat_map(|y| (90..110).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .sum();
        let corner: u32 = (0..20)
            .flat_map(|y| (0..20).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .sum();
        assert!(face > corner * 2, "{face} {corner}");
    }

    #[test]
    fn the_radio_warms_sweeps_and_settles_on_stockholm() {
        let f = facts();
        let first = look(0.0, &f);
        assert_eq!(first.glass, 0);
        assert_eq!(first.reveal, 0);
        assert!(first.status.is_empty());
        // The needle goes right first, then back to the station.
        assert!(needle(0, SWEEP_TURN) > 0.9);
        assert!((needle(0, SWEEP_END) - HOME).abs() < 1e-4);
        assert!((needle(1, 0.0) - HOME).abs() < 1e-4);
        let mut names = Vec::new();
        let mut t = 0.0;
        while t < SWEEP_END {
            let l = look(t, &f);
            if !l.status.is_empty() && names.last() != Some(&l.status) {
                names.push(l.status.clone());
            }
            t += 0.02;
        }
        for name in ["LUXEMBOURG", "MOTALA", "OSLO", "HÖRBY", "STOCKHOLM"] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
        assert_eq!(names.last().map(String::as_str), Some("STOCKHOLM"));
        // Tuned: the eye nearly closed, the portrait in, then the away
        // time or the tune in the strip.
        let rest = look(60.0, &f);
        assert_eq!(rest.glass, 64);
        assert_eq!(rest.reveal, 1024);
        assert!(!rest.scanning);
        assert!(rest.eye.1 <= 6 && rest.eye.0 > 50);
        assert_eq!(rest.status, "afk 3 min");
        let tune = Facts {
            tune: Some("Adolphe Adam - O helga natt"),
            ..facts()
        };
        assert_eq!(look(60.0, &tune).status, "Adolphe Adam - O helga natt");
        // It tunes in again after a while.
        assert!(look(RELOAD + 1.0, &f).reveal == 0);
        assert!(moving(1.0, false) && !moving(60.0, false) && moving(RELOAD + 3.0, false));
    }

    #[test]
    fn the_portrait_comes_in_from_the_top() {
        let f = facts();
        let mut last = 0;
        let mut t = 0.0;
        while t < BUILD_END + 1.0 {
            let l = look(t, &f);
            assert!(l.reveal >= last);
            last = l.reveal;
            t += 0.1;
        }
        assert_eq!(last, 1024);
    }

    #[test]
    fn a_failure_opens_the_eye_in_the_warning_colour() {
        let wrong = Facts {
            wrong: true,
            ..facts()
        };
        let l = look(60.0, &wrong);
        assert!(l.eye.3 && l.eye.1 > 90);
        assert!(!look(60.0, &facts()).eye.3);
    }

    #[test]
    fn reduced_motion_shows_the_tuned_radio_at_once() {
        let f = Facts {
            reduced: true,
            flash: 1.0,
            ..facts()
        };
        let l = look(0.0, &f);
        assert_eq!((l.glass, l.reveal), (64, 1024));
        assert!(!l.scanning);
        assert_eq!(look(0.0, &f).eye, look(30.0, &f).eye);
        assert!(!moving(0.0, true));
    }

    #[test]
    fn the_beat_narrows_the_eye() {
        let calm = look(60.0, &facts());
        let beat = look(
            60.0,
            &Facts {
                flash: 1.0,
                ..facts()
            },
        );
        assert!(beat.eye.1 < calm.eye.1);
    }

    #[test]
    fn the_scene_stays_off_the_prompt() {
        for (a, u) in [
            (area(0, 0, 1920, 1080), 26),
            (area(0, 0, 2560, 1440), 34),
            (area(0, 0, 1366, 768), 22),
            (area(1920, -200, 1280, 1024), 24),
            (area(0, 0, 3840, 2160), 52),
        ] {
            let block = demo::prompt_block(u, u * 2, true);
            let (place, top, bottom) = arrange(a, block);
            let p = place.expect("fits");
            let (w, h) = ((UW * p.s).ceil() as i32, (UH * p.s).ceil() as i32);
            let (ax, ay) = (i32::from(a.x), i32::from(a.y));
            assert!(p.x >= ax && p.y >= ay);
            assert!(p.x + w <= ax + i32::from(a.width));
            assert!(p.y + h <= top && top < bottom, "{a:?}");
            assert!(bottom - top >= block, "{a:?}");
            assert!(p.s <= MAX_SCALE);
        }
        assert!(arrange(area(0, 0, 160, 120), 100).0.is_none());
    }

    #[test]
    fn colours_come_from_the_theme() {
        let c = jussi_colours();
        assert_eq!(c.accent, 0xa8ba8c);
        assert_eq!(c.ramp[3], 0xa8ba8c);
        // Dark to light.
        for w in c.ramp.windows(2) {
            assert!(luma(w[0]) < luma(w[1]), "{:06x} {:06x}", w[0], w[1]);
        }
        // Niru Noir's grey accent is too dark on black: the foreground.
        let noir = Colours::new(&crate::palette::Palette::default(), 0xff5555);
        assert_eq!(noir.accent, 0xe5e5e5);
    }

    #[test]
    fn a_resting_scene_draws_nothing_and_a_moving_one_little() {
        let Some(font) = test_font() else {
            return;
        };
        let mut scene = Scene::new(0.5, jussi_colours(), &font);
        let f = facts();
        let a = look(60.0, &f);
        let b = look(61.0, &f);
        scene.prepare(&a);
        assert!(scene.changes(&a, &b).is_empty());
        // While the portrait comes in only a band of rows changes.
        let c = look(BUILD_START + 5.0, &f);
        let d = look(BUILD_START + 5.04, &f);
        let rects = scene.changes(&c, &d);
        let portrait: Vec<_> = rects.iter().filter(|r| r.2 == scene.oval.2).collect();
        assert_eq!(portrait.len(), 1);
        assert!(portrait[0].3 <= 8, "{:?}", portrait[0]);
        // The composed scene is deterministic and the eye glows in the
        // accent when tuned.
        let one = scene.compose(scene.size(), &a);
        let two = scene.compose(scene.size(), &a);
        assert_eq!(one, two);
        let (ex, ey) = ((EYE.0 * 0.5) as i32, ((EYE.1 - EYE.2 * 0.6) * 0.5) as i32);
        let lit = scene.compose((ex - 4, ey, 1, 1), &a)[0];
        assert!(luma(lit) > 80.0, "{lit:06x}");
        // The kept frame follows the looks and changes only where needed.
        assert_eq!(scene.update(&c), vec![scene.size()]);
        assert_eq!(scene.update(&d), rects);
        assert!(scene.update(&d).is_empty());
        assert_eq!(scene.pixels(scene.size()), scene.compose(scene.size(), &d));
    }

    /// Pictures of the scene for looking at:
    /// `JUSSI_PREVIEW=dir cargo test --release jussi::tests::preview -- --ignored`.
    #[test]
    #[ignore]
    fn preview() {
        let Some(dir) = std::env::var_os("JUSSI_PREVIEW") else {
            return;
        };
        let Some(font) = test_font() else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        let themes = [
            ("jussi", 0xa8ba8c, 0xe4ddc7, 0xa2aa94, 0x344438),
            ("noir", 0x5a5a60, 0xe5e5e5, 0xa8a8a8, 0x2a2a2d),
            ("satie", 0xb08d7d, 0xdedad4, 0x8f8b86, 0x2a2724),
        ];
        let scale: f32 = std::env::var("JUSSI_SCALE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.75);
        for (name, focus, fg, muted, border) in themes {
            let pal = crate::palette::Palette {
                background: 0,
                foreground: fg,
                muted,
                border,
                focus,
            };
            let mut scene = Scene::new(
                scale,
                Colours::new(&pal, crate::config::DEFAULT_WARNING),
                &font,
            );
            let tune = Facts {
                tune: Some("Adolphe Adam - O helga natt"),
                ..facts()
            };
            let shots = [
                ("warming", 1.2, facts()),
                ("tuning", 5.0, facts()),
                ("loading", 11.5, facts()),
                ("rested", 60.0, tune),
                (
                    "wrong",
                    60.3,
                    Facts {
                        wrong: true,
                        ..tune
                    },
                ),
            ];
            for (shot, t, f) in shots {
                let l = look(t, &f);
                scene.prepare(&l);
                let px = scene.compose(scene.size(), &l);
                let mut out = format!("P6\n{} {}\n255\n", scene.w, scene.h).into_bytes();
                for p in px {
                    out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
                }
                std::fs::write(dir.join(format!("{name}-{shot}.ppm")), out).unwrap();
            }
        }
    }
}
