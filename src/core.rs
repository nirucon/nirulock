//! Shared rendering for NIRUSCREENSAVER and NIRULOCK.
//!
//! Both programs draw the same screen: hostname, a large clock and, while
//! idle, how long the machine has been away. They differ only in what they do
//! with input, which is why the drawing lives here and the input policy does
//! not.
//!
//! The code is duplicated deliberately: each repository builds on its own with
//! no private dependency, which keeps installation simple. Lock-specific coverage
//! and resource handling are maintained here independently of the saver.
//!
//! Shared with NIRUSCREENSAVER, file for file: `core.rs`, `cava.rs`,
//! `palette.rs` and most of `config.rs`. They have diverged (the compositor
//! opacity hint exists only here). `cava.rs` is kept self-contained, DPMS
//! watch and silence pause included, so NIRUSCREENSAVER can copy it
//! verbatim; it depends only on `Surface` and `Palette` from these files.

use ab_glyph::{Font, ScaleFont};
use x11rb::{
    connection::Connection, protocol::xproto::*, rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

/// Text height and glyph cache for one font at one size.
///
/// This is the same technique as NIRUBAR's renderer: rasterise each glyph once
/// into a coverage mask, then blend it against the background on upload. X11
/// has no alpha blending in CopyArea, so pre-blending is the only way to get
/// antialiased text without a compositor.
pub struct TextRenderer {
    font: ab_glyph::FontArc,
    size: f32,
    line_height: i16,
    masks: std::collections::HashMap<char, Mask>,
    image_byte_order: ImageOrder,
}

#[derive(Clone)]
struct Mask {
    width: u16,
    height: u16,
    x: i16,
    y: i16,
    coverage: Vec<u8>,
}

impl TextRenderer {
    pub fn new(
        font_path: &str,
        size: f32,
        setup: &x11rb::protocol::xproto::Setup,
    ) -> crate::Result<Self> {
        let bytes = std::fs::read(font_path)?;
        let font =
            ab_glyph::FontArc::try_from_vec(bytes).map_err(|_| "cannot parse the font file")?;
        let line_height = {
            let scaled = font.as_scaled(ab_glyph::PxScale::from(size));
            scaled.height().ceil() as i16
        };
        Ok(Self {
            font,
            size,
            line_height,
            masks: std::collections::HashMap::new(),
            image_byte_order: setup.image_byte_order,
        })
    }

    pub fn line_height(&self) -> i16 {
        self.line_height
    }

    /// A separate glyph cache at another size, sharing the loaded font bytes.
    pub fn at_size(&self, size: f32) -> Self {
        Self {
            font: self.font.clone(),
            size,
            line_height: self
                .font
                .as_scaled(ab_glyph::PxScale::from(size))
                .height()
                .ceil() as i16,
            masks: std::collections::HashMap::new(),
            image_byte_order: self.image_byte_order,
        }
    }

    /// True when the font has a glyph for `ch` (not the missing-glyph box).
    pub fn has_glyph(&self, ch: char) -> bool {
        self.font.glyph_id(ch).0 != 0
    }

    /// Ascent above the baseline, in whole pixels.
    pub fn ascent(&self) -> i16 {
        self.font
            .as_scaled(ab_glyph::PxScale::from(self.size))
            .ascent()
            .ceil() as i16
    }

    /// Descent below the baseline, in whole pixels (positive).
    pub fn descent(&self) -> i16 {
        (-self
            .font
            .as_scaled(ab_glyph::PxScale::from(self.size))
            .descent())
        .ceil() as i16
    }

    /// Where each glyph's pen starts, relative to the start of the line, in
    /// whole pixels. The pen moves by the exact (fractional) advances and
    /// kerning and is rounded per glyph, so the drawn line is exactly as
    /// wide as [`TextRenderer::width`] says; rounding every advance up made
    /// long lines drift right of their measured centre.
    fn pens(&self, text: &str) -> Vec<(char, i32)> {
        let scaled = self.font.as_scaled(ab_glyph::PxScale::from(self.size));
        let mut pen = 0.0f32;
        let mut previous = None;
        let mut out = Vec::with_capacity(text.len());
        for ch in text.chars() {
            let id = self.font.glyph_id(ch);
            if let Some(previous) = previous {
                pen += scaled.kern(previous, id);
            }
            out.push((ch, pen.round() as i32));
            pen += scaled.h_advance(id);
            previous = Some(id);
        }
        out
    }

    /// Width of a string, using the font's advances and kerning.
    pub fn width(&self, text: &str) -> i16 {
        let scaled = self.font.as_scaled(ab_glyph::PxScale::from(self.size));
        let mut total = 0.0f32;
        let mut previous = None;
        for ch in text.chars() {
            let id = self.font.glyph_id(ch);
            if let Some(previous) = previous {
                total += scaled.kern(previous, id);
            }
            total += scaled.h_advance(id);
            previous = Some(id);
        }
        total.ceil().clamp(0.0, f32::from(i16::MAX)) as i16
    }

    /// The inked box of `text` drawn from pen 0 on baseline 0:
    /// `(left, top, right, bottom)` in pixels, top negative above the
    /// baseline. `None` for text without ink (empty or only spaces).
    /// Centring on this box, not on the advance width, keeps lines with a
    /// trailing space ("password: ") or wide side bearings optically centred.
    pub fn ink(&mut self, text: &str) -> Option<(i32, i32, i32, i32)> {
        let mut out: Option<(i32, i32, i32, i32)> = None;
        for (ch, pen) in self.pens(text) {
            let mask = self.mask(ch);
            if mask.width == 0 || mask.height == 0 {
                continue;
            }
            let left = pen + i32::from(mask.x);
            let top = i32::from(mask.y);
            let right = left + i32::from(mask.width);
            let bottom = top + i32::from(mask.height);
            out = Some(match out {
                None => (left, top, right, bottom),
                Some((l, t, r, b)) => (l.min(left), t.min(top), r.max(right), b.max(bottom)),
            });
        }
        out
    }

    /// The left pen position that centres the ink of `text` on `centre_x`.
    pub fn centred_left(&mut self, centre_x: i16, text: &str) -> i16 {
        let offset = match self.ink(text) {
            Some((left, _, right, _)) => (left + right) / 2,
            None => i32::from(self.width(text)) / 2,
        };
        (i32::from(centre_x) - offset).clamp(i16::MIN as i32, i16::MAX as i32) as i16
    }

    /// Draw text with its ink centred on `centre_x`, baseline at `baseline`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_centred(
        &mut self,
        c: &RustConnection,
        gc: Gcontext,
        target: Drawable,
        depth: u8,
        centre_x: i16,
        baseline: i16,
        text: &str,
        fg: u32,
        bg: u32,
    ) -> crate::Result<()> {
        let left = self.centred_left(centre_x, text);
        self.draw_left(c, gc, target, depth, left, baseline, text, fg, bg)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_left(
        &mut self,
        c: &RustConnection,
        gc: Gcontext,
        target: Drawable,
        depth: u8,
        left_x: i16,
        baseline: i16,
        text: &str,
        fg: u32,
        bg: u32,
    ) -> crate::Result<()> {
        for (ch, pen) in self.pens(text) {
            let mask = self.mask(ch);
            let x = (i32::from(left_x) + pen).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
            self.blend(c, gc, target, depth, &mask, x, baseline, fg, bg)?;
        }
        Ok(())
    }

    /// Blend `text` into an RGB picture (`w` pixels wide, row by row) over
    /// what is already there, pen from `left`, baseline at `baseline`, with
    /// `alpha` (0..1) of `fg`. `spacing` pixels go between letters. Pixels
    /// outside the picture are skipped. Returns the pen after the text.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_into(
        &mut self,
        px: &mut [u32],
        w: i32,
        left: f32,
        baseline: i32,
        text: &str,
        fg: u32,
        alpha: f32,
        spacing: f32,
    ) -> f32 {
        let h = if w > 0 { px.len() as i32 / w } else { 0 };
        let mut pen = left;
        for (k, (ch, offset)) in self.pens(text).into_iter().enumerate() {
            let mask = self.mask(ch);
            let x0 = (left + offset as f32 + k as f32 * spacing).round() as i32 + i32::from(mask.x);
            let y0 = baseline + i32::from(mask.y);
            for my in 0..i32::from(mask.height) {
                let y = y0 + my;
                if y < 0 || y >= h {
                    continue;
                }
                for mx in 0..i32::from(mask.width) {
                    let x = x0 + mx;
                    if x < 0 || x >= w {
                        continue;
                    }
                    let a = mask.coverage[(my * i32::from(mask.width) + mx) as usize];
                    if a == 0 {
                        continue;
                    }
                    let at = (y * w + x) as usize;
                    px[at] = crate::demo::mix(px[at], fg, f32::from(a) / 255.0 * alpha);
                }
            }
            pen = left + offset as f32 + k as f32 * spacing;
        }
        if let Some(last) = text.chars().last() {
            let scaled = self.font.as_scaled(ab_glyph::PxScale::from(self.size));
            pen += scaled.h_advance(self.font.glyph_id(last)) + spacing;
        }
        pen
    }

    /// The width of `text` with `spacing` pixels between letters.
    pub fn spaced_width(&self, text: &str, spacing: f32) -> f32 {
        let n = text.chars().count();
        f32::from(self.width(text)) + spacing * n.saturating_sub(1) as f32
    }

    fn mask(&mut self, ch: char) -> Mask {
        if let Some(m) = self.masks.get(&ch) {
            return m.clone();
        }
        let id = self.font.glyph_id(ch);
        let glyph = id.with_scale_and_position(self.size, ab_glyph::point(0.0, 0.0));
        let mut out = Mask {
            width: 0,
            height: 0,
            x: 0,
            y: 0,
            coverage: Vec::new(),
        };
        if let Some(outline) = self.font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            let w = b.width().ceil() as u16;
            let h = b.height().ceil() as u16;
            if w > 0 && h > 0 {
                let mut coverage = vec![0u8; usize::from(w) * usize::from(h)];
                outline.draw(|gx, gy, cov| {
                    let px = gx as usize;
                    let py = gy as usize;
                    if px < usize::from(w) && py < usize::from(h) {
                        coverage[py * usize::from(w) + px] =
                            (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
                    }
                });
                out = Mask {
                    width: w,
                    height: h,
                    x: b.min.x.floor() as i16,
                    y: b.min.y.floor() as i16,
                    coverage,
                };
            }
        }
        self.masks.insert(ch, out.clone());
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn blend(
        &self,
        c: &RustConnection,
        gc: Gcontext,
        target: Drawable,
        depth: u8,
        mask: &Mask,
        pen: i16,
        baseline: i16,
        fg: u32,
        bg: u32,
    ) -> crate::Result<()> {
        if mask.width == 0 || mask.height == 0 {
            return Ok(());
        }
        let (fr, fgc, fb) = split(fg);
        let (br, bgc, bb) = split(bg);
        let pixels: Vec<u32> = mask
            .coverage
            .iter()
            .map(|&a| {
                if a == 0 {
                    return bg;
                }
                let a = u32::from(a);
                let mix = |f: u32, b: u32| ((f * a + b * (255 - a)) / 255) & 255;
                (mix(fr, br) << 16) | (mix(fgc, bgc) << 8) | mix(fb, bb)
            })
            .collect();
        let bytes: Vec<u8> = pixels
            .iter()
            .flat_map(|p| {
                if self.image_byte_order == ImageOrder::MSB_FIRST {
                    p.to_be_bytes()
                } else {
                    p.to_le_bytes()
                }
            })
            .collect();
        // A single glyph is small; one upload is enough.
        c.put_image(
            ImageFormat::Z_PIXMAP,
            target,
            gc,
            mask.width,
            mask.height,
            pen.saturating_add(mask.x),
            baseline.saturating_add(mask.y),
            0,
            depth,
            &bytes,
        )?;
        Ok(())
    }
}

fn split(colour: u32) -> (u32, u32, u32) {
    ((colour >> 16) & 255, (colour >> 8) & 255, colour & 255)
}

/// Hostname without the domain, or `unknown`.
pub fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "unknown".into())
}

/// Clock text: ISO date and `hh:mm`, Swedish order, English locale.
pub fn clock_text(now: chrono::DateTime<chrono::Local>) -> String {
    format!("{}  {}", now.format("%Y-%m-%d"), now.format("%H:%M"))
}

/// "afk 1 h 04 min" style text for the time away from the keyboard.
pub fn away_text(seconds: u64) -> String {
    let minutes = seconds / 60;
    let hours = minutes / 60;
    let rest = minutes % 60;
    if hours == 0 {
        format!("afk {rest} min")
    } else {
        format!("afk {hours} h {rest:02} min")
    }
}

/// A full-screen override-redirect window and the resources to draw on it.
pub struct Surface {
    pub c: RustConnection,
    pub screen_num: usize,
    pub width: u16,
    pub height: u16,
    pub depth: u8,
    pub win: Window,
    pub gc: Gcontext,
    /// Off-screen copy: every frame is composed here and copied once, so the
    /// screen never shows a half-drawn frame.
    pub back: Pixmap,
}

impl Surface {
    pub fn new(name: &str) -> crate::Result<Self> {
        let (c, screen_num) = x11rb::connect(None)?;
        let screen = &c.setup().roots[screen_num];
        let width = screen.width_in_pixels;
        let height = screen.height_in_pixels;
        let depth = screen.root_depth;
        let win = c.generate_id()?;
        let gc = c.generate_id()?;
        let back = c.generate_id()?;
        c.create_window(
            depth,
            win,
            screen.root,
            0,
            0,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            screen.root_visual,
            &CreateWindowAux::new()
                // Override redirect: no window manager involvement, so the
                // screen cannot be moved, resized or covered.
                .override_redirect(1)
                // Opaque black, never 0. A pixel value of 0 means "transparent"
                // on a 32-bit visual, which made the idle screen see-through
                // and showed the desktop behind it.
                .background_pixel(0x000000)
                .event_mask(EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::BUTTON_PRESS),
        )?;
        // CopyArea must not generate GraphicsExpose/NoExposure events. Every
        // CAVA frame copies a rectangle; leaving exposures enabled made the
        // event loop spin at hundreds of frames per second.
        c.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
        c.create_pixmap(depth, back, screen.root, width, height)?;
        // A compositor must not dim the lock screen. picom applies a default
        // opacity to frames of clients it does not know, and a lock window at
        // 90% opacity shows the desktop through it: on Void the page behind
        // stayed readable while the keyboard was still grabbed. Asking for
        // full opacity by name is the only thing a compositor is obliged to
        // honour, and a window class gives it a stable name to match rules on.
        c.change_property32(
            PropMode::REPLACE,
            win,
            c.intern_atom(false, b"_NET_WM_WINDOW_OPACITY")?
                .reply()?
                .atom,
            AtomEnum::CARDINAL,
            &[u32::MAX],
        )?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            format!("{name}\0{name}\0").as_bytes(),
        )?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            c.intern_atom(false, b"_NET_WM_NAME")?.reply()?.atom,
            c.intern_atom(false, b"UTF8_STRING")?.reply()?.atom,
            name.as_bytes(),
        )?;
        // Keep the surface hidden until the caller has acquired input.
        // Hide the pointer.
        //
        // A glyph cursor still draws a 1x1 pixel, which looked like a small
        // cross on the lock screen. A pixmap cursor built from a 1x1 pixmap
        // that was never drawn is fully transparent, so the pointer disappears
        // while the keyboard grab keeps it from doing anything.
        let blank = c.generate_id()?;
        let shape = c.generate_id()?;
        c.create_pixmap(1, shape, screen.root, 1, 1)?;
        c.create_cursor(blank, shape, shape, 0, 0, 0, 0, 0, 0, 0, 0)?;
        c.change_window_attributes(win, &ChangeWindowAttributesAux::new().cursor(blank))?;
        c.free_cursor(blank)?;
        c.free_pixmap(shape)?;
        c.flush()?;
        Ok(Self {
            c,
            screen_num,
            width,
            height,
            depth,
            win,
            gc,
            back,
        })
    }

    /// Resize coverage first, then prepare a fully initialized replacement buffer.
    /// A failed allocation leaves the expanded window opaque, not the desktop.
    pub fn resize(&mut self, width: u16, height: u16) -> crate::Result<bool> {
        let geometry = self.c.get_geometry(self.win)?.reply()?;
        if geometry.x != 0
            || geometry.y != 0
            || geometry.width != width
            || geometry.height != height
        {
            self.c
                .configure_window(
                    self.win,
                    &ConfigureWindowAux::new()
                        .x(0)
                        .y(0)
                        .width(u32::from(width))
                        .height(u32::from(height)),
                )?
                .check()?;
        }
        if (width, height) == (self.width, self.height) {
            return Ok(false);
        }
        let back = self.c.generate_id()?;
        self.c
            .create_pixmap(self.depth, back, self.win, width, height)?
            .check()?;
        self.c
            .change_gc(self.gc, &ChangeGCAux::new().foreground(0))?;
        self.c.poly_fill_rectangle(
            back,
            self.gc,
            &[Rectangle {
                x: 0,
                y: 0,
                width,
                height,
            }],
        )?;
        let old = std::mem::replace(&mut self.back, back);
        self.width = width;
        self.height = height;
        self.c.free_pixmap(old)?;
        Ok(true)
    }

    /// Fill the backing pixmap with a solid colour.
    pub fn clear(&self, colour: u32) -> crate::Result<()> {
        self.c
            .change_gc(self.gc, &ChangeGCAux::new().foreground(colour))?;
        self.c.poly_fill_rectangle(
            self.back,
            self.gc,
            &[Rectangle {
                x: 0,
                y: 0,
                width: self.width,
                height: self.height,
            }],
        )?;
        Ok(())
    }

    /// Copy only one rectangle from the backing pixmap to the screen.
    pub fn present_rect(&self, x: i16, y: i16, width: u16, height: u16) -> crate::Result<()> {
        self.c
            .copy_area(self.back, self.win, self.gc, x, y, x, y, width, height)?;
        self.c.flush()?;
        Ok(())
    }

    /// Release the keyboard and pointer grabs.
    pub fn release_input(&self) -> crate::Result<()> {
        self.c.ungrab_keyboard(x11rb::CURRENT_TIME)?;
        self.c.ungrab_pointer(x11rb::CURRENT_TIME)?;
        self.c.flush()?;
        Ok(())
    }

    /// Copy the backing pixmap to the screen in one request.
    pub fn present(&self) -> crate::Result<()> {
        self.c.copy_area(
            self.back,
            self.win,
            self.gc,
            0,
            0,
            0,
            0,
            self.width,
            self.height,
        )?;
        self.c.flush()?;
        Ok(())
    }
}

/// Pick a monospace font: an explicit path, then fontconfig, then common paths.
pub fn find_font(explicit: Option<&str>) -> String {
    if let Some(p) = explicit {
        if std::path::Path::new(p).is_file() {
            return p.to_string();
        }
    }
    if let Ok(out) = std::process::Command::new("fc-match")
        .args([
            "-f",
            "%{file}",
            "JetBrainsMono Nerd Font,DejaVu Sans Mono:style=Regular",
        ])
        .output()
    {
        if out.status.success() {
            let path = String::from_utf8_lossy(&out.stdout).to_string();
            if std::path::Path::new(&path).is_file() {
                return path;
            }
        }
    }
    for candidate in [
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
        "/usr/share/fonts/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/dejavu-fonts-ttf/DejaVuSansMono.ttf",
    ] {
        if std::path::Path::new(candidate).is_file() {
            return candidate.to_string();
        }
    }
    String::new()
}

/// A proportional font with the music note (U+266A) for the pause music's
/// info line, when the theme's monospace font has none.
pub fn find_note_font() -> Option<String> {
    if let Ok(out) = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "DejaVu Sans:charset=266a"])
        .output()
    {
        if out.status.success() {
            let path = String::from_utf8_lossy(&out.stdout).to_string();
            if std::path::Path::new(&path).is_file() {
                return Some(path);
            }
        }
    }
    [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu-fonts-ttf/DejaVuSans.ttf",
    ]
    .iter()
    .find(|candidate| std::path::Path::new(candidate).is_file())
    .map(|candidate| candidate.to_string())
}

/// Pick an optional runic font. The lock/saver never requires one: if it is
/// missing, the runic layout simply omits the ornament rather than drawing
/// missing-glyph boxes.
pub fn find_rune_font(explicit: Option<&str>) -> Option<String> {
    if let Some(path) = explicit {
        if std::path::Path::new(path).is_file() {
            return Some(path.to_string());
        }
    }
    if let Ok(out) = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "Noto Sans Runic:style=Regular"])
        .output()
    {
        if out.status.success() {
            let path = String::from_utf8_lossy(&out.stdout).to_string();
            if std::path::Path::new(&path).is_file() {
                return Some(path);
            }
        }
    }
    for candidate in [
        "/usr/share/fonts/truetype/noto/NotoSansRunic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansRunic-Regular.ttf",
    ] {
        if std::path::Path::new(candidate).is_file() {
            return Some(candidate.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn away_text_formats_hours_and_minutes() {
        assert_eq!(away_text(0), "afk 0 min");
        assert_eq!(away_text(59), "afk 0 min");
        assert_eq!(away_text(12 * 60), "afk 12 min");
        assert_eq!(away_text(64 * 60), "afk 1 h 04 min");
        assert_eq!(away_text(3 * 3600 + 5 * 60), "afk 3 h 05 min");
    }

    #[test]
    fn clock_is_iso_without_weekday() {
        let now = chrono::Local::now();
        let t = clock_text(now);
        assert_eq!(t.len(), 17);
        assert!(!t.contains("lör"));
    }

    #[test]
    fn split_channels() {
        assert_eq!(split(0x0f10ff), (0x0f, 0x10, 0xff));
    }
}
