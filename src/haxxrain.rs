//! The `haxxrain` layout ("NIRUX haxxrain"): binary rain behind the chrome
//! NIRUX logo, the prompt under the logo in the NIRUX retro font. The scene
//! is NIRUKIT's (`nirukit::retro::haxxrain`, shared with NIRUSCREENSAVER);
//! this file feeds it the lock's state and puts what changed on screen.
//!
//! Silent: no pause music, no sounds. 15 frames a second while the display
//! is on, only the cells that changed; nothing with the display off. With
//! reduced motion (or the battery saver) the rain stands still and only
//! the prompt and the clock change.
//!
//! The rain and the decoded band spell "NIRUX", "A MINIMAL X11 DESKTOP"
//! and the time away ("AFK 17 MIN"), counted from the last input before
//! the lock: NIRUIDLE's `NIRU_LAST_INPUT` for the idle lock, else the X
//! server's idle time when the lock started (a manual lock: the lock key).
//! The clock stands in the prompt only. The host name is never shown here:
//! `show_hostname` is accepted and ignored by this layout.

use crate::{display::Area, Lock, Result};
use nirukit::retro::{haxxrain, paint};
use std::time::{Duration, Instant};
use x11rb::protocol::xproto::ConnectionExt as _;

const FRAME: Duration = Duration::from_nanos((1e9 / haxxrain::FPS as f64) as u64);

/// The layout's state between frames.
#[derive(Default)]
pub struct State {
    /// Per monitor: its top left and the scene.
    screens: Vec<((i32, i32), haxxrain::Scene)>,
    /// Per monitor: the scene's upload (MIT-SHM where the server has it).
    /// Kept when the scenes are made again: a segment of the same size is
    /// used again.
    uploads: Vec<paint::Upload>,
    /// The next frame, already on the backing pixmap: the screen
    /// rectangles to copy at its deadline, and whether it moves.
    ready: Vec<paint::Rect>,
    ready_moving: bool,
    /// The scenes' clock at the last frame drawn, seconds.
    last_t: f32,
    /// The monitors and colours the scenes were made for.
    key: Option<(Vec<Area>, Area, u64)>,
    start: Option<Instant>,
    /// The last input before the lock, Unix seconds (read once).
    last_input: Option<u64>,
    next: Option<Instant>,
    seed: u32,
    /// `NIRU_SCENE_TRACE=1`: one line a frame on standard error.
    trace: Option<bool>,
}

fn colours_key(pal: &nirukit::retro::palette::Palette, warning: u32) -> u64 {
    [
        pal.background,
        pal.foreground,
        pal.muted,
        pal.border,
        pal.focus,
        warning,
    ]
    .iter()
    .fold(0xcbf2_9ce4_8422_2325u64, |h, v| {
        (h ^ u64::from(*v)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl Lock {
    /// A scene for every monitor; the prompt's monitor gets the prompt.
    /// True when they were made again.
    fn haxxrain_layout(&mut self) -> bool {
        let area = self.prompt_area;
        let screens = if self.outputs.is_empty() {
            vec![area]
        } else {
            self.outputs.clone()
        };
        let key = (
            screens.clone(),
            area,
            colours_key(&self.cfg.palette, self.cfg.warning)
                ^ u64::from(self.cfg.layout == crate::config::Layout::HaxxrainCalm),
        );
        if self.haxxrain.key.as_ref() == Some(&key) {
            return false;
        }
        if self.haxxrain.seed == 0 {
            self.haxxrain.seed = (self.rng as u32) | 1;
        }
        let colours = haxxrain::Colours::new(&self.cfg.palette, self.cfg.warning);
        let reduced = self.cfg.reduced_motion;
        let calm = self.cfg.layout == crate::config::Layout::HaxxrainCalm;
        let seed = self.haxxrain.seed;
        let font = &self.renderer;
        self.haxxrain.screens = screens
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let role = if *s == area {
                    haxxrain::Role::Prompt
                } else {
                    haxxrain::Role::Logo
                };
                let make = if calm {
                    haxxrain::Scene::new_calm
                } else {
                    haxxrain::Scene::new
                };
                let scene = make(
                    i32::from(s.width),
                    i32::from(s.height),
                    role,
                    colours.clone(),
                    Some(font),
                    seed.wrapping_add(i as u32 * 0x9e37),
                    reduced,
                );
                ((i32::from(s.x), i32::from(s.y)), scene)
            })
            .collect();
        self.haxxrain.key = Some(key);
        true
    }

    /// The prompt as the scene shows it.
    fn haxxrain_prompt(&self) -> haxxrain::Prompt {
        use haxxrain::Tone;
        let mut status = Vec::new();
        match (self.state, self.pam_message.as_ref()) {
            (crate::State::Wrong, Some(message)) => status.push((message.clone(), Tone::Warning)),
            (crate::State::Wrong, None) => status.push((self.message.clone(), Tone::Warning)),
            (crate::State::Prompt, Some(message)) => status.push((message.clone(), Tone::Muted)),
            _ => {}
        }
        if self.failed > 0 {
            status.push((crate::failed_text(self.failed), Tone::Muted));
        }
        if self.caps {
            status.push(("Caps Lock is on".into(), Tone::Accent));
        }
        let chars = self.input.chars().count().min(crate::ENTRY_MAX_STARS);
        let checking = self.state == crate::State::Checking;
        haxxrain::Prompt {
            date: chrono::Local::now().format("%a %d %b %Y").to_string(),
            label: if checking { "CHECKING..." } else { "PASSWORD" }.into(),
            entry: crate::echo(self.cfg.prompt_echo, chars, self.pulse),
            keyboard: self
                .keyboard
                .indicator()
                .filter(|_| !checking)
                .map(str::to_string),
            wrong: self.state == crate::State::Wrong,
            status,
        }
    }

    /// Bring the scenes to `at` and put what changed (everything with
    /// `full`) on the backing pixmap. Returns the screen rectangles and
    /// whether the scenes move.
    fn haxxrain_paint(&mut self, full: bool, at: Instant) -> Result<(Vec<paint::Rect>, bool)> {
        let began = Instant::now();
        let start = *self.haxxrain.start.get_or_insert(at);
        // The scenes' clock never goes back: the next frame may already
        // be on the backing pixmap.
        let t = at
            .saturating_duration_since(start)
            .as_secs_f32()
            .max(self.haxxrain.last_t);
        self.haxxrain.last_t = t;
        let time = chrono::Local::now().format("%H:%M").to_string();
        let since = match self.haxxrain.last_input {
            Some(since) => since,
            None => {
                use x11rb::{
                    connection::Connection as _, protocol::screensaver::ConnectionExt as _,
                };
                let root = self.surface.c.setup().roots[self.surface.screen_num].root;
                let x_idle = self
                    .surface
                    .c
                    .screensaver_query_info(root)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .map(|i| u64::from(i.ms_since_user_input) / 1000);
                let since = haxxrain::last_input_unix(x_idle);
                self.haxxrain.last_input = Some(since);
                since
            }
        };
        let afk = haxxrain::afk_text(haxxrain::now_unix().saturating_sub(since));
        let prompt = self.haxxrain_prompt();
        let facts = haxxrain::Facts {
            time: &time,
            afk: &afk,
            prompt: Some(&prompt),
        };
        let trace = *self
            .haxxrain
            .trace
            .get_or_insert_with(|| std::env::var_os("NIRU_SCENE_TRACE").is_some_and(|v| v == "1"));
        let mut drawn = Vec::new();
        let mut moving = false;
        let st = &mut self.haxxrain;
        st.uploads.resize_with(st.screens.len(), paint::Upload::new);
        for upload in &mut st.uploads {
            upload.begin(&self.surface.c)?;
        }
        for (((x, y), scene), upload) in st.screens.iter_mut().zip(&mut st.uploads) {
            if full {
                scene.redraw_all();
            }
            let rects = scene.update(t, &facts);
            moving |= scene.moving();
            drawn.extend(upload.put(&self.surface, *x, *y, scene.picture(), &rects)?);
        }
        if trace {
            let area: i64 = drawn.iter().map(|r| i64::from(r.2) * i64::from(r.3)).sum();
            eprintln!(
                "scene {t:.6} haxxrain {} {area} {:.3}",
                drawn.len(),
                began.elapsed().as_secs_f64() * 1e3
            );
        }
        Ok((drawn, moving))
    }

    /// The next frame on an even clock (absolute deadlines: one late frame
    /// does not shift the ones after it); with reduced motion the next
    /// minute (the clock), or the cursor's blink while typing is shown
    /// still.
    fn haxxrain_schedule(&mut self, moving: bool, now: Instant) {
        self.haxxrain.next = Some(if moving {
            let due = self.haxxrain.next.unwrap_or(now);
            due.max(now.checked_sub(FRAME).unwrap_or(now)) + FRAME
        } else {
            use chrono::Timelike;
            let local = chrono::Local::now();
            let into =
                f64::from(local.second()) + f64::from(local.nanosecond() % 1_000_000_000) / 1e9;
            now + Duration::from_secs_f64((60.0 - into).max(0.05))
        });
    }

    /// The whole screen, from `draw`; nothing while the display is off.
    pub(crate) fn haxxrain_draw(&mut self) -> Result<()> {
        let on = self
            .power
            .as_ref()
            .is_none_or(nirukit::retro::cava::DisplayPower::on);
        if !on {
            return Ok(());
        }
        let made = self.haxxrain_layout();
        if made {
            self.surface.clear(self.cfg.palette.background)?;
            self.haxxrain.ready.clear();
        }
        let now = Instant::now();
        let (_, moving) = self.haxxrain_paint(made, now)?;
        // A frame already prepared keeps its deadline (this one showed it
        // a little early, with what just changed).
        if self.haxxrain.ready.is_empty() {
            self.haxxrain_schedule(moving, now);
        }
        self.surface.present()
    }

    /// Copy screen rectangles from the backing pixmap to the window.
    fn haxxrain_show(&self, rects: &[paint::Rect]) -> Result<()> {
        let s = &self.surface;
        for &(x, y, w, h) in rects {
            s.c.copy_area(
                s.back,
                s.win,
                s.gc,
                paint::clamp16(x),
                paint::clamp16(y),
                paint::clamp16(x),
                paint::clamp16(y),
                w.clamp(0, i32::from(u16::MAX)) as u16,
                h.clamp(0, i32::from(u16::MAX)) as u16,
            )?;
        }
        Ok(())
    }

    /// A frame. While the rain moves, each frame is drawn one frame ahead
    /// onto the backing pixmap, for its own deadline; at the deadline only
    /// its copy to the window is left, sent at once. So a frame reaches
    /// the screen on time however long the drawing takes (a slow CPU, a
    /// power saver), within a frame.
    pub(crate) fn haxxrain_tick(&mut self, display_on: bool) -> Result<()> {
        if !display_on {
            return Ok(());
        }
        if self.haxxrain.key.is_none() {
            return self.haxxrain_draw();
        }
        let now = Instant::now();
        let Some(due) = self.haxxrain.next.filter(|due| now >= *due) else {
            return Ok(());
        };
        let ready = std::mem::take(&mut self.haxxrain.ready);
        let moving = if ready.is_empty() {
            // Nothing prepared: this frame now, as it stands at its
            // deadline when on time.
            let at = if now.duration_since(due) < FRAME {
                due
            } else {
                now
            };
            let (rects, moving) = self.haxxrain_paint(false, at)?;
            self.haxxrain_show(&rects)?;
            moving
        } else {
            self.haxxrain_show(&ready)?;
            self.haxxrain.ready_moving
        };
        x11rb::connection::Connection::flush(&self.surface.c)?;
        self.haxxrain_schedule(moving, now);
        // Drawn ahead only through MIT-SHM: without it the frame's bytes
        // go through the X socket, and drawing at the deadline as before
        // keeps that path as it was.
        let shared = self.haxxrain.uploads.iter().all(paint::Upload::shared);
        if moving && shared {
            if let Some(next) = self.haxxrain.next {
                let (rects, still) = self.haxxrain_paint(false, next)?;
                self.haxxrain.ready = rects;
                self.haxxrain.ready_moving = still;
            }
        }
        Ok(())
    }

    /// The next frame's deadline, for the loop's precise wait.
    pub(crate) fn haxxrain_due(&self, display_on: bool) -> Option<Instant> {
        if !display_on || !self.cfg.layout.is_haxxrain() {
            return None;
        }
        self.haxxrain.next
    }

    pub(crate) fn haxxrain_timeout(&self, display_on: bool) -> Option<Duration> {
        if !display_on || !self.cfg.layout.is_haxxrain() {
            return None;
        }
        self.haxxrain
            .next
            .map(|due| due.saturating_duration_since(Instant::now()))
    }

    /// The display went off or on: nothing is drawn while it is off, and
    /// everything when it comes back.
    pub(crate) fn haxxrain_display(&mut self, on: bool) {
        self.haxxrain.ready.clear();
        if on {
            // Made again and drawn whole at the next tick.
            self.haxxrain.key = None;
            self.haxxrain.next = Some(Instant::now());
        } else {
            self.haxxrain.next = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_come_at_fifteen_a_second() {
        assert!(FRAME >= Duration::from_millis(50) && FRAME <= Duration::from_millis(70));
    }

    #[test]
    fn the_colours_key_follows_the_theme() {
        let a = nirukit::retro::palette::Palette::default();
        let mut b = a.clone();
        b.focus = 0x88c0d0;
        assert_ne!(colours_key(&a, 1), colours_key(&b, 1));
        assert_ne!(colours_key(&a, 1), colours_key(&a, 2));
    }
}
