//! Shared rendering for NIRUSCREENSAVER and NIRULOCK.
//!
//! Both programs draw the same screen: hostname, a large clock and, while
//! idle, how long the machine has been away. They differ only in what they do
//! with input, which is why the drawing lives here and the input policy does
//! not.
//!
//! The text renderer and the parts NIRUSCREENSAVER shares verbatim (CAVA,
//! palette, quotes, the audio detector, the pause-music player) come from
//! NIRUKIT's `retro` feature. This file keeps the lock's own window: the
//! compositor opacity hint, input release and resize exist only here.

use x11rb::{
    connection::Connection, protocol::xproto::*, rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

pub use nirukit::retro::text::TextRenderer;

/// Frugal mode: NIRUWM's session daemon sets the root property
/// `_NIRUX_FRUGAL` to "1" on battery; with `battery_saver = true` the lock
/// then shows a still scene.
/// The atom is only looked up, never created.
pub fn frugal(c: &RustConnection, screen_num: usize) -> bool {
    let Some(root) = c.setup().roots.get(screen_num).map(|s| s.root) else {
        return false;
    };
    let Some(atom) = c
        .intern_atom(true, b"_NIRUX_FRUGAL")
        .ok()
        .and_then(|r| r.reply().ok())
        .map(|r| r.atom)
        .filter(|a| *a != 0)
    else {
        return false;
    };
    c.get_property(false, root, atom, AtomEnum::ANY, 0, 1)
        .ok()
        .and_then(|r| r.reply().ok())
        .is_some_and(|r| r.value == b"1")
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

impl nirukit::retro::Surface for Surface {
    fn conn(&self) -> &RustConnection {
        &self.c
    }
    fn gc(&self) -> Gcontext {
        self.gc
    }
    fn back(&self) -> Pixmap {
        self.back
    }
    fn depth(&self) -> u8 {
        self.depth
    }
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

    /// `nirulock --preview`: an ordinary window the window manager places,
    /// moves and closes, at most `width` x `height` and never larger than
    /// 80 % of the screen. Never override-redirect, never grabbing: it
    /// cannot cover the screen or hold the input. Mapped at once.
    pub fn window(name: &str, class: &str, width: u16, height: u16) -> crate::Result<Self> {
        let (c, screen_num) = x11rb::connect(None)?;
        let screen = &c.setup().roots[screen_num];
        let max_w = (u32::from(screen.width_in_pixels) * 4 / 5).max(320) as u16;
        let max_h = (u32::from(screen.height_in_pixels) * 4 / 5).max(200) as u16;
        let width = width.min(max_w).max(320);
        let height = height.min(max_h).max(200);
        let depth = screen.root_depth;
        let root = screen.root;
        let visual = screen.root_visual;
        let win = c.generate_id()?;
        let gc = c.generate_id()?;
        let back = c.generate_id()?;
        c.create_window(
            depth,
            win,
            root,
            0,
            0,
            width,
            height,
            0,
            WindowClass::INPUT_OUTPUT,
            visual,
            &CreateWindowAux::new()
                .override_redirect(0)
                .background_pixel(0x000000)
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::KEY_PRESS
                        | EventMask::BUTTON_PRESS
                        | EventMask::STRUCTURE_NOTIFY,
                ),
        )?;
        c.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
        c.create_pixmap(depth, back, root, width, height)?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            format!("{class}\0{class}\0").as_bytes(),
        )?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            name.as_bytes(),
        )?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            c.intern_atom(false, b"_NET_WM_NAME")?.reply()?.atom,
            c.intern_atom(false, b"UTF8_STRING")?.reply()?.atom,
            name.as_bytes(),
        )?;
        let protocols = c.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
        let delete = c.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
        c.change_property32(PropMode::REPLACE, win, protocols, AtomEnum::ATOM, &[delete])?;
        c.map_window(win)?;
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

    /// The preview window's new size: only the backing pixmap follows (the
    /// window manager sized the window). True when it changed.
    pub fn follow_size(&mut self, width: u16, height: u16) -> crate::Result<bool> {
        if (width, height) == (self.width, self.height) || width == 0 || height == 0 {
            return Ok(false);
        }
        let back = self.c.generate_id()?;
        self.c
            .create_pixmap(self.depth, back, self.win, width, height)?
            .check()?;
        let old = std::mem::replace(&mut self.back, back);
        self.width = width;
        self.height = height;
        self.c.free_pixmap(old)?;
        Ok(true)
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
        .args(["-f", "%{file}", nirukit::look::MONO_PATTERN])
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

/// The file of a Nirufont family, only when fontconfig really has that
/// family: `fc-match` always answers with some font, and anything but the
/// asked family means Nirufont is not installed.
fn nirufont_file(pattern: &str, family: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{family}\n%{file}", pattern])
        .output()
        .ok()
        .filter(|out| out.status.success())?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (families, path) = text.split_once('\n')?;
    families
        .split(',')
        .any(|f| f.trim() == family)
        .then(|| path.trim().to_string())
        .filter(|path| std::path::Path::new(path).is_file())
}

/// Nirufont Sans for the quotes and the runic layout's transliteration, when
/// installed. Without Nirufont they stay in the theme's monospace font, as
/// before.
pub fn find_sans_font() -> Option<String> {
    nirufont_file(nirukit::look::SANS_PATTERN, "Nirufont Sans")
}

/// Nirufont Elderfuthark Carved, the runes the `runic` layout carves the
/// Hávamál stanzas in, when installed.
pub fn find_carved_font() -> Option<String> {
    nirufont_file(
        nirukit::look::RUNES_CARVED_PATTERN,
        "Nirufont Elderfuthark Carved",
    )
}

/// Pick an optional runic font: `rune_font_path`, Nirufont Elderfuthark
/// Carved, then Noto Sans Runic. The lock/saver never requires one: if it is
/// missing, the runic layout simply omits the ornament rather than drawing
/// missing-glyph boxes.
pub fn find_rune_font(explicit: Option<&str>) -> Option<String> {
    if let Some(path) = explicit {
        if std::path::Path::new(path).is_file() {
            return Some(path.to_string());
        }
    }
    if let Some(path) = find_carved_font() {
        return Some(path);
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
    fn nirufont_lookups_never_name_another_family() {
        // With or without Nirufont (CI has none): a path is only returned
        // for the asked family, and it exists.
        for path in [find_sans_font(), find_carved_font()].into_iter().flatten() {
            assert!(std::path::Path::new(&path).is_file());
            assert!(path.contains("Nirufont"), "{path}");
        }
        assert_eq!(nirufont_file("No Such Font Family 9", "No Such"), None);
    }

    #[test]
    fn clock_is_iso_without_weekday() {
        let now = chrono::Local::now();
        let t = clock_text(now);
        assert_eq!(t.len(), 17);
        assert!(!t.contains("lör"));
    }
}
