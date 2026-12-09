//! Taking the pointer and keyboard grabs, even from a busy desktop.
//!
//! X gives an active grab to one client at a time. An application with an
//! open menu (Thunderbird, Firefox, any GTK menu) or a drag in progress
//! holds one, and the lock's own grab then fails with `AlreadyGrabbed`. A
//! lock that gives up there leaves the desktop open; that is what happened
//! to a detached NIRUREMOTE desktop with a Thunderbird menu open.
//!
//! So the lock keeps trying for [`PATIENCE`] with a growing pause, and
//! between tries it asks the holder to let go, in rising order of force:
//!
//! 1. release the mouse buttons that are down (XTest): a drag, or a menu
//!    opened by a press, ends with the release;
//! 2. press and release Escape (XTest): every toolkit closes its menus and
//!    cancels drags on Escape, and it goes to the grabbing client;
//! 3. unmap the open popups (override-redirect menus, dropdowns, tooltips,
//!    drag icons and the input-only windows toolkits grab on). X releases a
//!    grab whose window stops being viewable, whoever owns it. Docks, the
//!    bar and notifications are left alone.
//!
//! No client is ever killed. If the grab still cannot be taken the lock
//! fails, and says why; callers that must not leave a desktop open (the
//! NIRUREMOTE own desktop) check readiness and fail closed themselves.

use std::time::{Duration, Instant};
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::{
        xproto::{
            self, Atom, AtomEnum, ConnectionExt as _, EventMask, GrabMode, GrabStatus, KeyButMask,
            MapState, Window, WindowClass,
        },
        xtest::{self, ConnectionExt as _},
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

/// How long the lock keeps trying to take the grabs.
pub const PATIENCE: Duration = Duration::from_secs(5);
/// The first pause between tries; it doubles up to [`MAX_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_millis(20);
const MAX_PAUSE: Duration = Duration::from_millis(400);

/// Window types of transient popups that may be unmapped to end a grab.
const POPUP_TYPES: [&str; 6] = [
    "_NET_WM_WINDOW_TYPE_POPUP_MENU",
    "_NET_WM_WINDOW_TYPE_DROPDOWN_MENU",
    "_NET_WM_WINDOW_TYPE_MENU",
    "_NET_WM_WINDOW_TYPE_COMBO",
    "_NET_WM_WINDOW_TYPE_TOOLTIP",
    "_NET_WM_WINDOW_TYPE_DND",
];

/// Which grabs are held so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub pointer: bool,
    pub keyboard: bool,
}

impl Held {
    fn all(&self) -> bool {
        self.pointer && self.keyboard
    }
}

/// One escalation step, chosen by the number of failed tries so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    ReleaseButtons,
    Escape,
    UnmapPopups,
}

/// What to do after `failures` failed tries. Every try after the first
/// two unmaps popups again: a menu can open a submenu while we wait.
pub fn step_after(failures: u32) -> Step {
    match failures {
        0 | 1 => Step::ReleaseButtons,
        2 => Step::Escape,
        _ => Step::UnmapPopups,
    }
}

/// The pause after `failures` failed tries.
pub fn pause_after(failures: u32) -> Duration {
    let factor = 1u32 << failures.min(10);
    (FIRST_PAUSE * factor).min(MAX_PAUSE)
}

fn try_pointer(c: &RustConnection, root: Window) -> Result<GrabStatus, String> {
    let reply = c
        .grab_pointer(
            true,
            root,
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        )
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    Ok(reply.status)
}

fn try_keyboard(c: &RustConnection, root: Window) -> Result<GrabStatus, String> {
    let reply = c
        .grab_keyboard(
            false,
            root,
            x11rb::CURRENT_TIME,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    Ok(reply.status)
}

/// Take both grabs on `root`, breaking other clients' grabs as described
/// in the module documentation. `own` is the lock's window (never
/// unmapped). `trace` receives one line per step taken.
///
/// On failure the grabs that were taken are given back and the error names
/// the grab that could not be taken.
pub fn acquire(
    c: &RustConnection,
    root: Window,
    own: Window,
    patience: Duration,
    trace: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let deadline = Instant::now() + patience;
    let mut held = Held::default();
    let mut failures = 0u32;
    let mut last = (GrabStatus::SUCCESS, GrabStatus::SUCCESS);
    loop {
        if !held.pointer {
            let status = try_pointer(c, root)?;
            held.pointer = status == GrabStatus::SUCCESS;
            last.0 = status;
        }
        if !held.keyboard {
            let status = try_keyboard(c, root)?;
            held.keyboard = status == GrabStatus::SUCCESS;
            last.1 = status;
        }
        if held.all() {
            let _ = c.flush();
            if failures > 0 {
                trace(&format!("grabs taken after {failures} failed tries"));
            }
            return Ok(());
        }
        if Instant::now() >= deadline {
            if held.pointer {
                let _ = c.ungrab_pointer(x11rb::CURRENT_TIME);
            }
            if held.keyboard {
                let _ = c.ungrab_keyboard(x11rb::CURRENT_TIME);
            }
            let _ = c.flush();
            let what = if !held.pointer {
                format!("cannot grab pointer: {:?}", last.0)
            } else {
                format!("cannot grab keyboard: {:?}", last.1)
            };
            return Err(format!(
                "{what} (another program holds it; tried for {} s); lock was not established",
                patience.as_secs()
            ));
        }
        let step = step_after(failures);
        failures += 1;
        let done = match step {
            Step::ReleaseButtons => release_buttons(c, root),
            Step::Escape => press_escape(c, root),
            Step::UnmapPopups => unmap_popups(c, root, own).map(|n| {
                if n > 0 {
                    format!("unmapped {n} popup window(s) holding input")
                } else {
                    String::new()
                }
            }),
        };
        match done {
            Ok(text) if !text.is_empty() => trace(&text),
            Ok(_) => {}
            Err(e) => trace(&format!("{step:?}: {e}")),
        }
        let left = deadline.saturating_duration_since(Instant::now());
        std::thread::sleep(pause_after(failures).min(left));
    }
}

fn has_xtest(c: &RustConnection) -> bool {
    c.extension_information(xtest::X11_EXTENSION_NAME)
        .ok()
        .flatten()
        .is_some()
}

/// Release every mouse button that is down, through XTest.
fn release_buttons(c: &RustConnection, root: Window) -> Result<String, String> {
    let pointer = c
        .query_pointer(root)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let down: Vec<u8> = [
        (KeyButMask::BUTTON1, 1u8),
        (KeyButMask::BUTTON2, 2),
        (KeyButMask::BUTTON3, 3),
        (KeyButMask::BUTTON4, 4),
        (KeyButMask::BUTTON5, 5),
    ]
    .into_iter()
    .filter(|(mask, _)| pointer.mask.contains(*mask))
    .map(|(_, button)| button)
    .collect();
    if down.is_empty() || !has_xtest(c) {
        return Ok(String::new());
    }
    for button in &down {
        c.xtest_fake_input(xproto::BUTTON_RELEASE_EVENT, *button, 0, root, 0, 0, 0)
            .map_err(|e| e.to_string())?;
    }
    c.flush().map_err(|e| e.to_string())?;
    Ok(format!("released {} held mouse button(s)", down.len()))
}

/// The keycode of the Escape keysym, if the keymap has one.
fn escape_keycode(c: &RustConnection) -> Option<u8> {
    const ESCAPE: u32 = 0xff1b;
    let setup = c.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = c
        .get_keyboard_mapping(min, max - min + 1)
        .ok()?
        .reply()
        .ok()?;
    let per = map.keysyms_per_keycode as usize;
    if per == 0 {
        return None;
    }
    map.keysyms
        .chunks(per)
        .position(|syms| syms.first() == Some(&ESCAPE))
        .map(|index| min + index as u8)
}

/// Press and release Escape through XTest; it goes to the grabbing client.
fn press_escape(c: &RustConnection, root: Window) -> Result<String, String> {
    if !has_xtest(c) {
        return Ok(String::new());
    }
    let Some(code) = escape_keycode(c) else {
        return Ok(String::new());
    };
    for kind in [xproto::KEY_PRESS_EVENT, xproto::KEY_RELEASE_EVENT] {
        c.xtest_fake_input(kind, code, 0, root, 0, 0, 0)
            .map_err(|e| e.to_string())?;
    }
    c.sync().map_err(|e| e.to_string())?;
    Ok("pressed Escape to close menus".into())
}

fn atom(c: &RustConnection, name: &str) -> Result<Atom, String> {
    Ok(c.intern_atom(false, name.as_bytes())
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .atom)
}

/// Is `window` a transient popup by its window type (or an input-only
/// window, which toolkits use as an invisible grab target)?
pub fn is_popup(class: WindowClass, types: &[String]) -> bool {
    if class == WindowClass::INPUT_ONLY {
        return true;
    }
    types.iter().any(|t| POPUP_TYPES.contains(&t.as_str()))
}

/// Unmap the viewable override-redirect popups of other clients.
fn unmap_popups(c: &RustConnection, root: Window, own: Window) -> Result<usize, String> {
    let type_atom = atom(c, "_NET_WM_WINDOW_TYPE")?;
    let children = c
        .query_tree(root)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .children;
    let mut count = 0;
    for window in children {
        if window == own {
            continue;
        }
        let Ok(Ok(attributes)) = c.get_window_attributes(window).map(|r| r.reply()) else {
            continue;
        };
        if !attributes.override_redirect || attributes.map_state != MapState::VIEWABLE {
            continue;
        }
        let types: Vec<String> = c
            .get_property(false, window, type_atom, AtomEnum::ATOM, 0, 16)
            .ok()
            .and_then(|r| r.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect::<Vec<u32>>()))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|a| {
                c.get_atom_name(a)
                    .ok()
                    .and_then(|r| r.reply().ok())
                    .map(|r| String::from_utf8_lossy(&r.name).into_owned())
            })
            .collect();
        if is_popup(attributes.class, &types) {
            let _ = c.unmap_window(window);
            count += 1;
        }
    }
    c.sync().map_err(|e| e.to_string())?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escalation_rises_and_keeps_unmapping() {
        assert_eq!(step_after(0), Step::ReleaseButtons);
        assert_eq!(step_after(1), Step::ReleaseButtons);
        assert_eq!(step_after(2), Step::Escape);
        assert_eq!(step_after(3), Step::UnmapPopups);
        assert_eq!(step_after(9), Step::UnmapPopups);
    }

    #[test]
    fn pauses_grow_and_stay_short() {
        assert_eq!(pause_after(0), Duration::from_millis(20));
        assert_eq!(pause_after(1), Duration::from_millis(40));
        assert!(pause_after(3) > pause_after(2));
        assert_eq!(pause_after(30), MAX_PAUSE);
        // The tries fit the patience several times over.
        let total: Duration = (0..8).map(pause_after).sum();
        assert!(total <= PATIENCE, "{total:?}");
    }

    #[test]
    fn only_transient_popups_are_unmapped() {
        let t = |s: &str| vec![s.to_string()];
        assert!(is_popup(
            WindowClass::INPUT_OUTPUT,
            &t("_NET_WM_WINDOW_TYPE_POPUP_MENU")
        ));
        assert!(is_popup(
            WindowClass::INPUT_OUTPUT,
            &t("_NET_WM_WINDOW_TYPE_DROPDOWN_MENU")
        ));
        assert!(is_popup(WindowClass::INPUT_ONLY, &[]));
        assert!(!is_popup(
            WindowClass::INPUT_OUTPUT,
            &t("_NET_WM_WINDOW_TYPE_DOCK")
        ));
        assert!(!is_popup(
            WindowClass::INPUT_OUTPUT,
            &t("_NET_WM_WINDOW_TYPE_NOTIFICATION")
        ));
        assert!(!is_popup(WindowClass::INPUT_OUTPUT, &[]));
    }
}
