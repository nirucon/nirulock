//! The `hifi`, `board` and `noir` layouts: scenes drawn by NIRUKIT
//! (`nirukit::retro::{hifi, board, noir}`, shared with NIRUSCREENSAVER)
//! above the usual prompt block.
//!
//! * `hifi`: a 1970s hi-fi rack. Two VU needles follow NIRUAUVI's left and
//!   right levels with real meter ballistics, the peak lamps light on loud
//!   peaks, and the cassette's reels turn while music plays. Without
//!   NIRUAUVI the needles rest (the CAVA spectrum is mono and is never shown
//!   as stereo); the reels still follow the audio detector.
//! * `board`: a split-flap board with the date and clock, AWAY SINCE, NOW
//!   PLAYING, NEXT (the next event from NIRUBAR's calendars) and a quote.
//!   By default it shows only times and generic words (`[board]
//!   show_details`); flaps can rattle (`[board] flap_sound`, off).
//! * `noir`: a 1940s film noir room with rain on the window, the blinds'
//!   shadows, a car's lights now and then and a quote typed on the wall.
//!   Silent unless `[noir] rain_sound = true`, which plays a quiet rain
//!   loop as this layout's pause music (never SID).
//!
//! All three draw nothing with the display off, keep still with reduced
//! motion or the battery saver, and wake the loop only when something
//! moves or changes: at rest the board and the rack cost nothing, and a
//! silent rack waits for the audio detector's wake-up.

use crate::{chunky, config::Layout, demo::Spots, display::Area, Lock, Result};
use nirukit::retro::{
    agenda, audio, board, hifi, levels::Levels, media::Media, music, noir, paint, quotes, sounds,
};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The board's frame interval while flaps fall, and the rack's while the
/// needles or reels move.
const FLAP_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// A new quote on the board this often.
const BOARD_QUOTE: Duration = Duration::from_secs(180);
/// The next calendar event is looked up again this often.
const AGENDA_EVERY: Duration = Duration::from_secs(15 * 60);
/// The file name of the rain loop in the runtime directory: its name is
/// what the info line shows while it plays.
pub const RAIN_FILE: &str = "Rain on the window.wav";
const FLAP_FILE: &str = "nirulock-flaps.wav";

/// One monitor's scene.
enum Scene {
    Hifi(Box<hifi::Scene>),
    Board(board::Scene),
    Noir(Box<noir::Scene>),
}

impl Scene {
    fn picture(&self) -> Option<&paint::Img> {
        match self {
            Self::Hifi(s) => s.picture(),
            Self::Board(s) => s.picture(),
            Self::Noir(s) => Some(s.picture()),
        }
    }
}

/// The layouts' state between frames.
#[derive(Default)]
pub struct State {
    /// Per monitor: top left and the scene.
    screens: Vec<((i32, i32), Scene)>,
    /// Per monitor: the scene's upload (MIT-SHM where the server has it;
    /// PutImage as before otherwise). Kept when the scenes are made
    /// again: a segment of the same size is used again.
    uploads: Vec<paint::Upload>,
    /// The colours and scales the scenes were drawn for.
    key: Option<(u64, Vec<u32>)>,
    started: bool,
    /// The scene clock's start and the last frame's time.
    start: Option<Instant>,
    last: Option<Instant>,
    /// The next frame, when one is due.
    next: Option<Instant>,
    /// One socket the quote loader, the calendar thread, the media
    /// follower and the audio detector write to.
    wake: Option<(UnixStream, UnixStream)>,
    audio: Option<audio::Audio>,
    levels: Option<Levels>,
    rack: Option<hifi::Rack>,
    flaps: board::Board,
    /// The board's rows as last set.
    rows: Vec<String>,
    loader: Option<quotes::Loader>,
    quotes: Vec<quotes::Quote>,
    deck: Option<quotes::Deck>,
    quote: Option<quotes::Quote>,
    quote_due: Option<Instant>,
    agenda: Option<mpsc::Receiver<Option<agenda::Upcoming>>>,
    upcoming: Option<agenda::Upcoming>,
    agenda_due: Option<Instant>,
    media: Option<Media>,
    players: Option<music::Players>,
    flap_file: Option<std::path::PathBuf>,
    flap_player: Option<std::process::Child>,
    /// A failure was shown last frame (its end redraws).
    wrong: bool,
    /// `NIRU_SCENE_TRACE=1`: one line a frame on standard error (the
    /// scene time, what moved), for the smoothness measurements.
    trace: bool,
    /// How late this frame started after it was due, for the trace.
    late: Duration,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(mut child) = self.flap_player.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn is_vintage(layout: Layout) -> bool {
    matches!(layout, Layout::Hifi | Layout::Board | Layout::Noir)
}

/// The rain loop for `[noir] rain_sound`, written once into the runtime
/// directory.
pub fn rain_file() -> Option<std::path::PathBuf> {
    sounds::file(RAIN_FILE, sounds::rain)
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
    /// Start what the layout needs: the audio detector, the quotes, the
    /// calendar. Called once, from the first layout.
    fn vintage_start(&mut self) {
        let st = &mut self.vintage;
        if st.started {
            return;
        }
        st.started = true;
        st.trace = std::env::var_os("NIRU_SCENE_TRACE").is_some_and(|v| v == "1");
        st.wake = UnixStream::pair().ok().and_then(|(r, w)| {
            r.set_nonblocking(true).ok()?;
            w.set_nonblocking(true).ok()?;
            Some((r, w))
        });
        let wake = st.wake.as_ref().and_then(|(_, w)| w.try_clone().ok());
        let writer = || wake.as_ref().and_then(|w| w.try_clone().ok());
        let layout = self.cfg.layout;
        if matches!(layout, Layout::Hifi | Layout::Board) {
            st.audio = Some(audio::Audio::start("nirulock", writer()));
        }
        if layout == Layout::Hifi {
            // A still rack looks the same every time (for golden images).
            let seed = if self.cfg.reduced_motion {
                0
            } else {
                self.rng as u32
            };
            st.rack = Some(hifi::Rack::new(seed));
            st.levels = Some(Levels::new());
        }
        if matches!(layout, Layout::Board | Layout::Noir) {
            st.loader = quotes::Loader::start(writer(), self.cfg.quotes.clone());
            st.deck = Some(quotes::Deck::new(self.rng));
        }
        if layout == Layout::Board {
            st.agenda_due = Some(Instant::now());
            if self.cfg.board.show_details {
                st.media = writer().map(Media::with_wake);
            }
            if self.cfg.board.flap_sound {
                st.players = Some(music::Players::find());
                st.flap_file = sounds::file(FLAP_FILE, sounds::flaps);
            }
        }
    }

    pub(crate) fn vintage_layout(&mut self, area: Area) -> Spots {
        self.vintage_start();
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
        let block = crate::demo::prompt_block(u, clock_ascent, music);
        let (uw, uh, max) = match self.cfg.layout {
            Layout::Hifi => (hifi::UW, hifi::UH, hifi::MAX_SCALE),
            Layout::Board => (board::UW, board::UH, board::MAX_SCALE),
            _ => (noir::UW, noir::UH, noir::MAX_SCALE),
        };
        let mut out = None;
        let mut places = Vec::new();
        for screen in screens {
            let prompt = screen == area;
            let rect = (
                i32::from(screen.x),
                i32::from(screen.y),
                i32::from(screen.width),
                i32::from(screen.height),
            );
            let (place, top, bottom) =
                paint::arrange(rect, uw, uh, if prompt { block } else { 0 }, max);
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
        let key = (
            colours_key(&self.cfg.palette, self.cfg.warning),
            places.iter().map(|p| p.2.to_bits()).collect::<Vec<_>>(),
        );
        if self.vintage.key.as_ref() != Some(&key) {
            let pal = &self.cfg.palette;
            let warning = self.cfg.warning;
            let font = &self.renderer;
            let layout = self.cfg.layout;
            let mut screens: Vec<((i32, i32), Scene)> = places
                .iter()
                .map(|&(x, y, s)| {
                    let scene = match layout {
                        Layout::Hifi => Scene::Hifi(Box::new(hifi::Scene::new(
                            s,
                            hifi::Colours::new(pal, warning),
                            font,
                        ))),
                        Layout::Board => Scene::Board(board::Scene::new(
                            s,
                            board::Colours::new(pal, warning),
                            font,
                        )),
                        _ => Scene::Noir(Box::new(noir::Scene::new(
                            s,
                            noir::Colours::new(pal, warning),
                            font,
                        ))),
                    };
                    ((x, y), scene)
                })
                .collect();
            // A new noir scene types the quote that shows, at once.
            if let Some(q) = self.vintage.quote.clone() {
                let t = self.vintage_time(Instant::now());
                for (_, scene) in &mut screens {
                    if let Scene::Noir(n) = scene {
                        n.set_quote(&q.lines, q.attribution.first().map(String::as_str), t, true);
                    }
                }
            }
            self.vintage.screens = screens;
            self.vintage.key = Some(key);
        } else {
            for (screen, &(x, y, _)) in self.vintage.screens.iter_mut().zip(places.iter()) {
                screen.0 = (x, y);
            }
        }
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

    fn vintage_time(&mut self, now: Instant) -> f32 {
        let start = *self.vintage.start.get_or_insert(now);
        now.saturating_duration_since(start).as_secs_f32()
    }

    fn display_on(&self) -> bool {
        self.power
            .as_ref()
            .is_none_or(nirukit::retro::cava::DisplayPower::on)
    }

    /// Take what the helper threads sent: quotes, the next event, the
    /// media line.
    fn vintage_collect(&mut self, now: Instant) {
        let st = &mut self.vintage;
        if let Some(q) = st.loader.as_ref().and_then(quotes::Loader::take) {
            st.quotes = q;
            // The board shows one at once; the noir room types the next
            // when the scene asks for it.
            st.quote_due = (self.cfg.layout == Layout::Board).then_some(now);
        }
        if let Some(rx) = st.agenda.as_ref() {
            match rx.try_recv() {
                Ok(next) => {
                    st.upcoming = next;
                    st.agenda = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => st.agenda = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if st.agenda.is_none() && st.agenda_due.is_some_and(|due| now >= due) {
            let (send, receive) = mpsc::channel();
            let wake = st.wake.as_ref().and_then(|(_, w)| w.try_clone().ok());
            let at = chrono::Local::now().timestamp();
            let spawned = std::thread::Builder::new()
                .name("nirulock-agenda".into())
                .spawn(move || {
                    let _ = send.send(agenda::next(at));
                    if let Some(mut w) = wake {
                        let _ = std::io::Write::write(&mut w, &[1]);
                    }
                })
                .is_ok();
            if spawned {
                st.agenda = Some(receive);
            }
            st.agenda_due = Some(now + AGENDA_EVERY);
        }
        // A past event is not "next".
        if st
            .upcoming
            .as_ref()
            .is_some_and(|u| u.at < chrono::Local::now().timestamp())
        {
            st.upcoming = None;
            st.agenda_due = Some(now);
        }
    }

    /// The next quote that fits: on the board's four rows, or on the
    /// noir wall.
    fn vintage_pick_quote(&mut self) -> Option<quotes::Quote> {
        let st = &mut self.vintage;
        let deck = st.deck.as_mut()?;
        for _ in 0..st.quotes.len().min(40) {
            let q = &st.quotes[deck.draw(st.quotes.len())?];
            let fits = match self.cfg.layout {
                Layout::Board => board::wrap_quote(q).is_some(),
                _ => q.lines.iter().map(|l| l.chars().count() + 1).sum::<usize>() <= 170,
            };
            if fits {
                return Some(q.clone());
            }
        }
        None
    }

    fn board_facts(&mut self) -> board::Facts {
        use chrono::{Datelike, Timelike};
        let now = chrono::Local::now();
        let swedish = board::swedish();
        let away_since =
            now - chrono::Duration::from_std(self.started.elapsed()).unwrap_or_default();
        let st = &self.vintage;
        let heard = st
            .audio
            .as_ref()
            .is_some_and(|a| a.other_heard() == audio::Heard::Playing);
        let playing = if self.music_info.is_some() {
            match &self.music_tune {
                Some(t) => board::Playing::Track(t.clone()),
                None => board::Playing::Music,
            }
        } else if heard {
            match st.media.as_ref().and_then(Media::line) {
                Some(line) => board::Playing::Track(line),
                None => board::Playing::Music,
            }
        } else {
            board::Playing::Nothing
        };
        let next = st.upcoming.as_ref().map(|u| {
            let when = if u.start.date() == now.date_naive() {
                u.start.format("%H:%M").to_string()
            } else {
                format!(
                    "{} {}",
                    board::weekday_text(u.start.weekday().num_days_from_monday(), swedish),
                    u.start.format("%H:%M")
                )
            };
            board::Next {
                when,
                title: u.title.clone(),
            }
        });
        board::Facts {
            date: board::date_text(
                now.weekday().num_days_from_monday(),
                now.day(),
                now.month(),
                swedish,
            ),
            clock: format!("{:02}:{:02}", now.hour(), now.minute()),
            away_since: away_since.format("%H:%M").to_string(),
            playing,
            next,
            quote: st.quote.clone(),
            details: self.cfg.board.show_details,
            swedish,
        }
    }

    /// Bring the scenes up to now and put what changed (everything with
    /// `full`) on the backing pixmap. Returns the screen rectangles.
    pub(crate) fn vintage_paint(&mut self, full: bool) -> Result<Vec<paint::Rect>> {
        let now = Instant::now();
        self.vintage_collect(now);
        let t = self.vintage_time(now);
        let dt = self
            .vintage
            .last
            .map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        self.vintage.last = Some(now);
        let reduced = self.cfg.reduced_motion;
        let wrong = self.state == crate::State::Wrong;
        let display_on = self.display_on();
        let mut busy;
        let mut changes: Vec<Vec<paint::Rect>> = Vec::new();
        match self.cfg.layout {
            Layout::Hifi => {
                let st = &mut self.vintage;
                let heard = st
                    .audio
                    .as_ref()
                    .map_or(audio::Heard::Silent, audio::Audio::heard);
                if let Some(a) = st.audio.as_ref() {
                    a.set_enabled(display_on);
                }
                let levels = st.levels.as_mut().expect("the hifi layout has levels");
                levels.want(display_on && !reduced && heard != audio::Heard::Silent);
                let sample = levels.sample(now);
                let listening = levels.connected() && !levels.silent();
                let facts = hifi::Facts {
                    sample,
                    playing: heard == audio::Heard::Playing,
                    wrong,
                    reduced,
                };
                let label = self.music_tune.clone().unwrap_or_default();
                let rack = st.rack.as_mut().expect("the hifi layout has a rack");
                let (look, moving) = rack.step(&facts, &label, dt);
                if st.trace {
                    eprintln!(
                        "scene {t:.6} hifi {} {} {} {} {} {}",
                        st.late.as_micros(),
                        look.needles[0],
                        look.needles[1],
                        look.lamps[0],
                        look.hubs[0],
                        u8::from(sample.stereo)
                    );
                }
                busy = moving || listening || !sample.caught_up;
                levels.set_quiet(!busy);
                for (_, scene) in &mut st.screens {
                    if let Scene::Hifi(s) = scene {
                        changes.push(s.update(&look));
                    }
                }
            }
            Layout::Board => {
                if self.vintage.quote.is_none()
                    || self.vintage.quote_due.is_some_and(|due| now >= due)
                {
                    if let Some(q) = self.vintage_pick_quote() {
                        self.vintage.quote = Some(q);
                    }
                    self.vintage.quote_due =
                        (!self.vintage.quotes.is_empty()).then(|| now + BOARD_QUOTE);
                }
                let heard = self
                    .vintage
                    .audio
                    .as_ref()
                    .is_some_and(|a| a.other_heard() == audio::Heard::Playing);
                if let Some(m) = self.vintage.media.as_mut() {
                    m.set_active(heard && display_on);
                }
                if let Some(a) = self.vintage.audio.as_ref() {
                    a.set_enabled(display_on);
                }
                let rows = board::lines(&self.board_facts());
                let st = &mut self.vintage;
                let first = st.rows.is_empty();
                if rows != st.rows {
                    let changed = st.flaps.set(&rows, t, first || reduced);
                    st.rows = rows;
                    if changed && !first && !reduced && display_on {
                        play_flaps(st);
                    }
                }
                let (flaps, moving) = st.flaps.look(t);
                if st.trace {
                    let falling = flaps.iter().filter(|f| f.from != f.to).count();
                    eprintln!("scene {t:.6} board {falling}");
                }
                busy = moving;
                for (_, scene) in &mut st.screens {
                    if let Scene::Board(s) = scene {
                        changes.push(s.update(&flaps, wrong));
                    }
                }
            }
            _ => {
                let need = self.vintage.screens.iter().any(|(_, s)| match s {
                    Scene::Noir(n) => n.wants_quote(t),
                    _ => false,
                });
                if need {
                    if let Some(q) = self
                        .vintage_pick_quote()
                        .or_else(|| self.vintage.quote.clone())
                    {
                        for (_, scene) in &mut self.vintage.screens {
                            if let Scene::Noir(n) = scene {
                                n.set_quote(
                                    &q.lines,
                                    q.attribution.first().map(String::as_str),
                                    t,
                                    reduced,
                                );
                            }
                        }
                        self.vintage.quote = Some(q);
                    }
                }
                let facts = noir::Facts { wrong, reduced };
                if self.vintage.trace {
                    eprintln!("scene {t:.6} noir");
                }
                busy = !reduced || wrong;
                for (_, scene) in &mut self.vintage.screens {
                    if let Scene::Noir(n) = scene {
                        changes.push(n.update(t, &facts));
                    }
                }
            }
        }
        let was_wrong = std::mem::replace(&mut self.vintage.wrong, wrong);
        busy |= wrong || was_wrong;
        let computed = now.elapsed();
        let mut drawn = Vec::new();
        let st = &mut self.vintage;
        st.uploads.resize_with(st.screens.len(), paint::Upload::new);
        for upload in &mut st.uploads {
            upload.begin(&self.surface.c)?;
        }
        for ((((x, y), scene), rects), upload) in
            st.screens.iter().zip(changes).zip(&mut st.uploads)
        {
            let Some(img) = scene.picture() else {
                continue;
            };
            let rects = if full {
                vec![(0, 0, img.w, img.h)]
            } else {
                rects
            };
            drawn.extend(upload.put(&self.surface, *x, *y, img, &rects)?);
        }
        if self.vintage.trace {
            eprintln!(
                "cost {:.3} {:.3}",
                computed.as_secs_f64() * 1e3,
                now.elapsed().as_secs_f64() * 1e3
            );
        }
        // The next frame: on an even clock while something moves.
        let frame = match self.cfg.layout {
            Layout::Noir => {
                let pixels: i64 = self
                    .vintage
                    .screens
                    .iter()
                    .filter_map(|(_, s)| s.picture())
                    .map(|i| i64::from(i.w) * i64::from(i.h))
                    .sum();
                // The film's own rate; very large screens a little slower.
                crate::demo::frame_for(pixels / 2).max(Duration::from_secs_f32(1.0 / noir::FPS))
            }
            _ => FLAP_FRAME,
        };
        self.vintage.next = busy.then(|| {
            let due = self.vintage.next.unwrap_or(now);
            let due = due.max(now.checked_sub(frame).unwrap_or(now));
            due + frame
        });
        if !busy {
            self.vintage.last = None;
        }
        Ok(drawn)
    }

    pub(crate) fn vintage_tick(&mut self, display_on: bool) -> Result<()> {
        if !display_on || !is_vintage(self.cfg.layout) {
            return Ok(());
        }
        let now = Instant::now();
        let due = self.vintage_deadline().is_some_and(|due| now >= due);
        self.vintage.late = self
            .vintage
            .next
            .map_or(Duration::ZERO, |d| now.saturating_duration_since(d));
        let woke = std::mem::take(&mut self.vintage_woke);
        if !due && !woke {
            return Ok(());
        }
        for (x, y, w, h) in self.vintage_paint(false)? {
            self.surface.present_rect(
                paint::clamp16(x),
                paint::clamp16(y),
                w.clamp(0, i32::from(u16::MAX)) as u16,
                h.clamp(0, i32::from(u16::MAX)) as u16,
            )?;
        }
        Ok(())
    }

    /// When the next frame is due (`None` at rest or with the display off).
    pub(crate) fn vintage_due(&self, display_on: bool) -> Option<Instant> {
        if !display_on || !is_vintage(self.cfg.layout) {
            return None;
        }
        self.vintage_deadline()
    }

    /// The next frame, or the board's next quote or calendar look-up.
    fn vintage_deadline(&self) -> Option<Instant> {
        let st = &self.vintage;
        let board = self.cfg.layout == Layout::Board;
        [
            st.next,
            st.quote_due.filter(|_| board),
            st.agenda_due.filter(|_| board && st.agenda.is_none()),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The descriptors the loop waits on for these layouts.
    pub(crate) fn vintage_fds(&self) -> [Option<RawFd>; 2] {
        if !is_vintage(self.cfg.layout) {
            return [None, None];
        }
        [
            self.vintage.wake.as_ref().map(|(r, _)| r.as_raw_fd()),
            self.vintage.levels.as_ref().and_then(Levels::wake_fd),
        ]
    }

    /// One of [`Lock::vintage_fds`] was readable.
    pub(crate) fn vintage_wake(&mut self, which: [bool; 2]) {
        if which[0] {
            if let Some((r, _)) = self.vintage.wake.as_mut() {
                let mut buf = [0u8; 64];
                while matches!(std::io::Read::read(r, &mut buf), Ok(n) if n > 0) {}
            }
        }
        if which[1] {
            if let Some(l) = self.vintage.levels.as_mut() {
                l.woke();
            }
        }
        if which[0] || which[1] {
            self.vintage_woke = true;
        }
    }

    /// The display went off or on: the scenes' helpers follow it.
    pub(crate) fn vintage_display(&mut self, on: bool) {
        if let Some(a) = self.vintage.audio.as_ref() {
            a.set_enabled(on);
        }
        if !on {
            if let Some(l) = self.vintage.levels.as_mut() {
                l.want(false);
            }
            if let Some(m) = self.vintage.media.as_mut() {
                m.set_active(false);
            }
            self.vintage.next = None;
            self.vintage.last = None;
        } else {
            self.vintage_woke = true;
        }
    }
}

impl State {
    /// The audio detector of these layouts, for the pause music's start.
    pub(crate) fn audio(&self) -> Option<&audio::Audio> {
        self.audio.as_ref()
    }
}

/// The flap rattle, when it is on and not already playing.
fn play_flaps(st: &mut State) {
    let (Some(players), Some(file)) = (st.players.as_ref(), st.flap_file.as_ref()) else {
        return;
    };
    if let Some(child) = st.flap_player.as_mut() {
        if matches!(child.try_wait(), Ok(None)) {
            return;
        }
    }
    st.flap_player = sounds::play_once(players, file);
    if let (Some(child), Some(a)) = (st.flap_player.as_ref(), st.audio.as_ref()) {
        a.exclusions().set_extra(&[child.id()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needles_rest_without_levels() {
        // No NIRUAUVI: a sample is zero and caught up, so a rack at rest
        // does not ask for frames.
        let mut l = Levels::new();
        let s = l.sample(Instant::now());
        assert!(s.caught_up && s.rms == [0.0; 2] && !s.stereo);
        let mut rack = hifi::Rack::new(1);
        let (_, moving) = rack.step(
            &hifi::Facts {
                sample: s,
                ..hifi::Facts::default()
            },
            "",
            0.016,
        );
        assert!(!moving);
        assert_eq!(nirukit::retro::levels::deflection(0.0), 0.0);
    }

    #[test]
    fn the_rain_file_is_named_for_the_info_line() {
        assert!(RAIN_FILE.ends_with(".wav"));
        assert!(music::kind(std::path::Path::new(RAIN_FILE)).is_some());
    }
}
