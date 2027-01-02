// SPDX-License-Identifier: GPL-3.0-or-later
//! Click-to-pick on X11 with the Preferences window open.
//!
//! * The pointer is grabbed actively on the root with the crosshair cursor, so
//!   the click reaches Tessera instead of the window under it, and Xfwm4's
//!   click-to-focus, a passive button grab on the client (xfwm4-4.20.0
//!   `src/focus.c:701-720`), does not run.
//! * Escape is grabbed passively on the root (`XGrabKey`, no modifiers, and
//!   with every NumLock/CapsLock/ScrollLock variant, as the shortcut grabs
//!   are), so it reaches the pick and not the focused window. Every other key
//!   goes to the focused window: unlike an active keyboard grab, a passive
//!   one is held only while Escape is down, so a main loop that stalls
//!   mid-pick leaves the keyboard usable. The pointer grab cannot be passive;
//!   X does not time it out, and it is released when the process ends.
//! * The pick ends on the release of the pressed button, so the release does
//!   not reach the window below either.
//! * The click names the root child the button was pressed over (the `child`
//!   of the press event, not of the release): Xfwm4 creates each
//!   frame as a child of the root and reparents the client into it
//!   (`src/client.c:1914-1916`, `src/client.c:1928`). `_NET_CLIENT_LIST` lists
//!   the clients themselves (`src/netwm.c:983-987`), so the pick is the client
//!   whose top-level ancestor is the clicked window.
//!
//! The grabs live on the session's own connection, a client separate from the
//! GTK one. GTK keeps an implicit grab while a button is held inside the
//! Preferences, so a pick must start on the button release, which is when a
//! GTK `clicked` fires.

use std::time::Instant;
use tessera_backend::timing::PICK_TIMEOUT;

use tessera_backend::facets::{self as shared, PickButton, PickInput, PickMachine};
use tessera_backend::{BackendError, WindowId, WindowType};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ConnectionExt as _, Cursor, EventMask, Font, GrabMode, GrabStatus, Keycode, ModMask, Window,
};
use x11rb::rust_connection::RustConnection;

use super::{EventDrain, Xfwm4Session};
use crate::error::protocol_error;
use crate::xfwm4::ewmh::{self, Atoms};
use crate::xfwm4::keyboard::lock_variants_with_caps;
use tessera_backend::{BackendEvent, PickerFacet};

/// `XC_crosshair` in `X11/cursorfont.h`; its mask is the next glyph.
const XC_CROSSHAIR: u16 = 34;
/// `XK_Escape` in `X11/keysymdef.h`.
const XK_ESCAPE: u32 = 0xff1b;

/// What one input event did to a running pick.
///
/// Pattern: none; a closed set of steps the session matches exhaustively.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PickStep {
    /// The event belonged to the pick, which goes on.
    Continue,
    /// The pressed button was released; `top_level` is the root child it was
    /// pressed over (`NONE` over the bare root).
    Clicked(Window),
    /// Escape, another button or the end of a cancel ended the pick.
    Cancelled,
}

/// The input side of one running pick: the decode of X events into the shared
/// [`PickMachine`], which button went down over which window, and when the
/// pick gives up.
#[derive(Debug)]
pub(crate) struct PickListener {
    escape: Vec<Keycode>,
    deadline: Instant,
    machine: PickMachine,
    /// The root child the primary button was pressed over.
    pressed_over: Window,
}

impl PickListener {
    pub(crate) fn new(escape: Vec<Keycode>, deadline: Instant) -> Self {
        Self {
            escape,
            deadline,
            machine: PickMachine::default(),
            pressed_over: x11rb::NONE,
        }
    }

    /// What `event` does to the pick, or `None` when it is not pick input.
    pub(crate) fn step(&mut self, event: &Event) -> Option<PickStep> {
        let input = match event {
            // The wheel is grabbed with the buttons, and is no input of the pick.
            Event::ButtonPress(press) | Event::ButtonRelease(press) if wheel(press.detail) => {
                return Some(PickStep::Continue);
            }
            Event::ButtonPress(press) => {
                let button = button(press.detail);
                if button == PickButton::Left {
                    self.pressed_over = press.child;
                }
                PickInput::ButtonDown(button)
            }
            Event::ButtonRelease(release) => PickInput::ButtonUp(
                button(release.detail),
                (i32::from(release.root_x), i32::from(release.root_y)),
            ),
            Event::KeyPress(key) if self.escape.contains(&key.detail) => PickInput::Escape,
            // The release of the Escape that ended the pick is not a shortcut.
            Event::KeyRelease(key) if self.escape.contains(&key.detail) => {
                return Some(PickStep::Continue);
            }
            // Any other key is not grabbed by the pick; it is a shortcut of
            // Tessera's own, and its decoder sees it.
            _ => return None,
        };
        let step = self.machine.step(input);
        Some(self.decide(step))
    }

    /// The app asks the pick to end: it waits for a pressed button's release.
    pub(crate) fn cancel(&mut self, now: Instant) -> PickStep {
        let step = self.machine.cancel(now);
        self.decide(step)
    }

    fn decide(&self, step: shared::PickStep) -> PickStep {
        match step {
            shared::PickStep::Pass | shared::PickStep::Swallow => PickStep::Continue,
            shared::PickStep::Clicked(_) => PickStep::Clicked(self.pressed_over),
            shared::PickStep::Cancelled => PickStep::Cancelled,
        }
    }

    pub(crate) fn expired(&self, now: Instant) -> bool {
        now >= self.deadline()
    }

    /// When the pick ends without a click or Escape: the deadline, or the end of the grace of a
    /// cancel that waits for a release.
    pub(crate) fn deadline(&self) -> Instant {
        self.machine.cancel_deadline().unwrap_or(self.deadline)
    }
}

/// Buttons 4 to 7 are the scroll wheel.
fn wheel(detail: u8) -> bool {
    (4..=7).contains(&detail)
}

fn button(detail: u8) -> PickButton {
    if detail == 1 {
        PickButton::Left
    } else {
        PickButton::Other
    }
}

/// A running pick: the grabs it holds and its input.
///
/// Pattern: none; a resource that owns the grabs, released by [`Self::end`]
/// and never by a drop, because the connection lives in the session. The
/// `PickerFacet for Xfwm4Session` starts
/// and ends one of these.
#[derive(Debug)]
pub struct ActivePick {
    cursor: Cursor,
    /// The passive grabs of Escape: keycode and modifier mask.
    escape_grabs: Vec<(Keycode, u16)>,
    pub(crate) input: PickListener,
}

impl ActivePick {
    /// A pick that holds no grab and ends at `deadline`, for the adapter's
    /// deadline tests.
    #[cfg(test)]
    pub(crate) fn armed_for_test(deadline: Instant) -> Self {
        Self {
            cursor: x11rb::NONE,
            escape_grabs: Vec::new(),
            input: PickListener::new(Vec::new(), deadline),
        }
    }

    /// Grabs the pointer, with the crosshair cursor, and Escape.
    ///
    /// A grab the server refuses (another client holds it) releases what was
    /// taken and is an error: no pick runs.
    pub fn begin(
        connection: &RustConnection,
        root: Window,
        now: Instant,
    ) -> Result<Self, BackendError> {
        let mapping = crate::hotkeys::keyboard_mapping(connection)?;
        let escape = escape_keycodes(connection, &mapping);
        let locks = crate::hotkeys::lock_modifier_masks(connection, &mapping)?;
        let cursor = crosshair(connection)?;
        let pointer = connection
            .grab_pointer(
                false,
                root,
                EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
                x11rb::NONE,
                cursor,
                x11rb::CURRENT_TIME,
            )
            .map_err(protocol_error(
                tessera_backend::BackendOperation::WindowPick,
            ))
            .and_then(|cookie| {
                cookie.reply().map_err(protocol_error(
                    tessera_backend::BackendOperation::WindowPick,
                ))
            })
            .map(|reply| reply.status);
        // The cursor goes back whether the server refused the grab or
        // answered with an error.
        let refused = match pointer {
            Ok(GrabStatus::SUCCESS) => None,
            Ok(status) => Some(BackendError::protocol(
                tessera_backend::BackendOperation::WindowPick,
                format!("{status:?}"),
            )),
            Err(error) => Some(error),
        };
        if let Some(error) = refused {
            let _ = connection.free_cursor(cursor);
            let _ = connection.flush();
            return Err(error);
        }
        let mut pick = Self {
            cursor,
            escape_grabs: Vec::new(),
            input: PickListener::new(escape.clone(), now + PICK_TIMEOUT),
        };
        let (capslock, numlock, scrolllock) = locks;
        for &keycode in &escape {
            for modifiers in lock_variants_with_caps(0, capslock, numlock, scrolllock) {
                let granted = connection
                    .grab_key(
                        false,
                        root,
                        ModMask::from(modifiers),
                        keycode,
                        GrabMode::ASYNC,
                        GrabMode::ASYNC,
                    )
                    .map_err(protocol_error(
                        tessera_backend::BackendOperation::GlobalHotkeyRegister,
                    ))
                    .and_then(|cookie| {
                        // A grab another client holds is a `BadAccess`
                        // error, which only the check reports.
                        cookie.check().map_err(protocol_error(
                            tessera_backend::BackendOperation::GlobalHotkeyRegister,
                        ))
                    });
                if let Err(error) = granted {
                    pick.end(connection, root);
                    return Err(error);
                }
                pick.escape_grabs.push((keycode, modifiers));
            }
        }
        Ok(pick)
    }

    /// Releases the pointer, the passive grabs of Escape and the cursor.
    pub(crate) fn end(self, connection: &RustConnection, root: Window) {
        for (keycode, modifiers) in self.escape_grabs {
            let _ = connection.ungrab_key(keycode, root, ModMask::from(modifiers));
        }
        let _ = connection.ungrab_pointer(x11rb::CURRENT_TIME);
        let _ = connection.free_cursor(self.cursor);
        let _ = connection.flush();
    }
}

/// The managed client inside `top_level`, the root child a click named.
///
/// `None` for a click on the bare root, on a window with no client in
/// `_NET_CLIENT_LIST`, on the desktop or a panel (the effective window type is
/// not [`tessera_backend::WindowType::is_pickable`]), or on a window that vanished.
pub(crate) fn resolve(
    connection: &RustConnection,
    root: Window,
    atoms: &Atoms,
    clients: &[WindowId],
    top_level: Window,
) -> Option<WindowId> {
    if top_level == x11rb::NONE {
        return None;
    }
    let client = clients.iter().copied().find(|client| {
        u32::try_from(client.raw())
            .ok()
            .and_then(|raw| top_level_of(connection, root, raw))
            == Some(top_level)
    })?;
    let raw = u32::try_from(client.raw()).ok()?;
    let types = ewmh::read_window_types(connection, raw, atoms).ok()?;
    WindowType::effective(&types)
        .is_pickable()
        .then_some(client)
}

/// The ancestor of `window` that is a child of the root, or `None` once the
/// window is gone.
fn top_level_of(connection: &RustConnection, root: Window, window: Window) -> Option<Window> {
    let mut current = window;
    loop {
        let parent = connection.query_tree(current).ok()?.reply().ok()?.parent;
        if parent == root {
            return Some(current);
        }
        if parent == x11rb::NONE {
            return None;
        }
        current = parent;
    }
}

/// The crosshair glyph of the server's `cursor` font.
fn crosshair(connection: &RustConnection) -> Result<Cursor, BackendError> {
    // Both ids come first: a failure after `open_font` would leak the font.
    let font: Font = connection.generate_id().map_err(protocol_error(
        tessera_backend::BackendOperation::WindowPick,
    ))?;
    let cursor: Cursor = connection.generate_id().map_err(protocol_error(
        tessera_backend::BackendOperation::WindowPick,
    ))?;
    connection
        .open_font(font, b"cursor")
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowPick,
        ))?;
    let [foreground, background] = tessera_backend::inspection::PICK_CROSSHAIR_COLORS;
    let created = connection.create_glyph_cursor(
        cursor,
        font,
        font,
        XC_CROSSHAIR,
        XC_CROSSHAIR + 1,
        foreground[0],
        foreground[1],
        foreground[2],
        background[0],
        background[1],
        background[2],
    );
    let _ = connection.close_font(font);
    created.map_err(protocol_error(
        tessera_backend::BackendOperation::WindowPick,
    ))?;
    Ok(cursor)
}

/// Every keycode `mapping` maps to Escape.
fn escape_keycodes(
    connection: &RustConnection,
    mapping: &x11rb::protocol::xproto::GetKeyboardMappingReply,
) -> Vec<Keycode> {
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    mapping
        .keysyms
        .chunks(usize::from(mapping.keysyms_per_keycode.max(1)))
        .zip(first..=last)
        .filter(|(keysyms, _)| keysyms.contains(&XK_ESCAPE))
        .map(|(_, keycode)| keycode)
        .collect()
}

impl Xfwm4Session {
    /// Hands the input of a running pick to it; `true` when the event was
    /// pick input, which no other decoder then sees.
    pub(crate) fn route_pick_event(
        &self,
        event: &x11rb::protocol::Event,
        drain: &mut EventDrain,
    ) -> bool {
        let step = match self.inner.borrow_mut().pick.as_mut() {
            Some(pick) => pick.input.step(event),
            None => return false,
        };
        match step {
            None => false,
            Some(PickStep::Continue) => true,
            Some(PickStep::Clicked(top_level)) => {
                // A client list that cannot be read picks nothing.
                let clients = ewmh::read_client_list(&self.connection, self.root, &self.atoms)
                    .unwrap_or_default();
                let window = resolve(
                    &self.connection,
                    self.root,
                    &self.atoms,
                    &clients,
                    top_level,
                );
                self.end_pick(&mut drain.events, window);
                true
            }
            Some(PickStep::Cancelled) => {
                self.end_pick(&mut drain.events, None);
                true
            }
        }
    }

    /// Ends a pick whose deadline passed, as a cancelled one. A button still
    /// down gives the pick a grace to see its release first.
    pub(crate) fn expire_pick(&self, drain: &mut EventDrain) {
        if self.cancel_running_pick(Instant::now()) {
            self.end_pick(&mut drain.events, None);
        }
    }

    /// Whether the running pick, if any, is past its deadline and ends now.
    fn cancel_running_pick(&self, now: Instant) -> bool {
        match self.inner.borrow_mut().pick.as_mut() {
            Some(pick) if pick.input.expired(now) => pick.input.cancel(now) == PickStep::Cancelled,
            _ => false,
        }
    }

    /// Releases the grabs of the running pick and reports how it ended.
    fn end_pick(&self, events: &mut Vec<BackendEvent>, window: Option<WindowId>) {
        let Some(pick) = self.inner.borrow_mut().pick.take() else {
            return;
        };
        pick.end(&self.connection, self.root);
        events.push(match window {
            Some(window) => BackendEvent::WindowPicked { window },
            None => BackendEvent::PickCancelled,
        });
    }
}

impl PickerFacet for Xfwm4Session {
    fn begin_pick(&self) -> Result<(), BackendError> {
        if self.inner.borrow().pick.is_some() {
            return Ok(());
        }
        let pick = ActivePick::begin(&self.connection, self.root, Instant::now())?;
        self.inner.borrow_mut().pick = Some(pick);
        Ok(())
    }

    /// The cancellation is reported with the next drain, like Escape.
    fn cancel_pick(&self) -> Result<(), BackendError> {
        let now = Instant::now();
        let ends = match self.inner.borrow_mut().pick.as_mut() {
            Some(pick) => pick.input.cancel(now) == PickStep::Cancelled,
            None => false,
        };
        if ends {
            let mut cancelled = Vec::new();
            self.end_pick(&mut cancelled, None);
            self.inner.borrow_mut().keep_events(cancelled);
            // A readiness-driven caller waits on the session's descriptor: the queued
            // cancellation is its pending work, and no X traffic announces it.
            self.shortcut_worker.announce();
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use x11rb::protocol::xproto::{ButtonPressEvent, KeyPressEvent};

    use super::*;

    const ESCAPE: Keycode = 9;
    const FRAME: Window = 0x40_1415;

    fn input() -> PickListener {
        PickListener::new(vec![ESCAPE], Instant::now() + PICK_TIMEOUT)
    }

    fn button(detail: u8, child: Window) -> ButtonPressEvent {
        ButtonPressEvent {
            detail,
            child,
            ..ButtonPressEvent::default()
        }
    }

    fn key(detail: Keycode) -> KeyPressEvent {
        KeyPressEvent {
            detail,
            ..KeyPressEvent::default()
        }
    }

    #[test]
    fn the_click_ends_on_the_release_of_the_pressed_button() {
        let mut input = input();
        assert_eq!(
            input.step(&Event::ButtonPress(button(1, FRAME))),
            Some(PickStep::Continue)
        );
        // Another button let go meanwhile does not end the pick.
        assert_eq!(
            input.step(&Event::ButtonRelease(button(3, 0))),
            Some(PickStep::Continue)
        );
        // The release names the press's window, where the click started.
        assert_eq!(
            input.step(&Event::ButtonRelease(button(1, FRAME + 1))),
            Some(PickStep::Clicked(FRAME))
        );
    }

    #[test]
    fn another_button_gives_up_on_its_release_and_the_wheel_is_no_input() {
        let mut input = input();
        for wheel in 4..=7 {
            assert_eq!(
                input.step(&Event::ButtonPress(button(wheel, FRAME))),
                Some(PickStep::Continue)
            );
        }
        assert_eq!(
            input.step(&Event::ButtonPress(button(3, FRAME))),
            Some(PickStep::Continue)
        );
        assert_eq!(
            input.step(&Event::ButtonRelease(button(3, 0))),
            Some(PickStep::Cancelled)
        );
    }

    #[test]
    fn a_cancel_with_a_button_down_waits_for_the_release_then_for_the_grace() {
        let mut input = input();
        let start = Instant::now();
        input.step(&Event::ButtonPress(button(1, FRAME)));
        assert_eq!(input.cancel(start), PickStep::Continue);
        assert_eq!(input.deadline(), start + shared::CANCEL_GRACE);
        assert_eq!(
            input.cancel(start + shared::CANCEL_GRACE),
            PickStep::Cancelled
        );
        let mut input = self::input();
        input.step(&Event::ButtonPress(button(1, FRAME)));
        input.cancel(start);
        assert_eq!(
            input.step(&Event::ButtonRelease(button(1, 0))),
            Some(PickStep::Cancelled),
            "the release ends it and never clicks"
        );
    }

    #[test]
    fn a_release_without_a_press_is_not_a_click() {
        // The release of the click that started the pick in the Preferences
        // may still arrive; it must not pick the window below.
        let mut input = input();
        assert_eq!(
            input.step(&Event::ButtonRelease(button(1, FRAME))),
            Some(PickStep::Continue)
        );
    }

    #[test]
    fn escape_cancels_and_other_keys_are_not_pick_input() {
        let mut input = input();
        // Only Escape is grabbed; any other key is a shortcut of Tessera's own
        // and goes on to its decoder.
        assert_eq!(input.step(&Event::KeyPress(key(38))), None);
        assert_eq!(input.step(&Event::KeyRelease(key(38))), None);
        assert_eq!(
            input.step(&Event::KeyPress(key(ESCAPE))),
            Some(PickStep::Cancelled)
        );
        // The release of the Escape that ended the pick is consumed too.
        assert_eq!(
            input.step(&Event::KeyRelease(key(ESCAPE))),
            Some(PickStep::Continue)
        );
        assert_eq!(input.step(&Event::Unknown(Vec::new())), None);
    }

    #[test]
    fn the_pick_expires_at_its_deadline() {
        let start = Instant::now();
        let input = PickListener::new(vec![ESCAPE], start + PICK_TIMEOUT);
        assert!(!input.expired(start + PICK_TIMEOUT - Duration::from_millis(1)));
        assert!(input.expired(start + PICK_TIMEOUT));
    }
}
