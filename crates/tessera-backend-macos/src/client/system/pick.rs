// SPDX-License-Identifier: GPL-3.0-or-later
//! The overlay of a pick by click: a transparent panel over every display that takes the click
//! the user aims at a window, so the click never reaches the app below it.
//!
//! Public AppKit only. The panel is a borderless non-activating `NSPanel` one notch above
//! every window; it is nearly clear (alpha 0.01), because a fully clear window passes the
//! pointer through. The alpha is a platform input-capture mechanism, not a look the core
//! chooses: the overlay stays provider-only. The hit-test under the click is the caller's: it runs after the panel left
//! the screen, so the Accessibility call sees the window the user aimed at.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSEventType, NSPanel, NSScreen, NSScreenSaverWindowLevel,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use objc2_foundation::{NSPoint, NSRect};

use tessera_backend::facets::{PickButton, PickInput, PickMachine, PickStep};

use crate::error::AxError;
use crate::hotkeys::virtual_key;
use tessera_core::actions::keys::NamedKey;

/// Where a pick ended: a click at a point of the global top-left space (the space of window
/// frames), or no click.
pub(super) type PickEnd = Option<(i32, i32)>;

type Finish = Box<dyn FnOnce(PickEnd)>;
type SharedFinish = Rc<RefCell<Option<Finish>>>;

struct PanelIvars {
    /// Taken by the first end on any panel, so the pick ends exactly once.
    finish: SharedFinish,
}

define_class!(
    // SAFETY: `NSPanel` is subclassed on the main thread; the only ivar is a `RefCell`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPickPanel"]
    #[ivars = PanelIvars]
    struct PickPanel;

    impl PickPanel {
        // A borderless panel refuses key status by default, and Escape needs it.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        // Window-level, so the first click on a panel that is not key still counts: AppKit's
        // first-mouse rule would otherwise spend it on making the panel key (the content view
        // refuses first mouse), and the user would click twice on every other display.
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            // Every button press and its release belong to the pick, so no orphan release
            // reaches the window below; only the primary click names a window.
            let input = match event.r#type() {
                NSEventType::LeftMouseDown => PickInput::ButtonDown(PickButton::Left),
                NSEventType::LeftMouseUp => PickInput::ButtonUp(PickButton::Left, self.at(event)),
                NSEventType::RightMouseDown | NSEventType::OtherMouseDown => {
                    PickInput::ButtonDown(PickButton::Other)
                }
                NSEventType::RightMouseUp | NSEventType::OtherMouseUp => {
                    PickInput::ButtonUp(PickButton::Other, self.at(event))
                }
                // SAFETY: `sendEvent:` is `NSWindow`'s own selector, sent to the superclass with an event.
                _ => return unsafe { msg_send![super(self), sendEvent: event] },
            };
            self.decide(input);
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if let Some(input) = key_input(event.keyCode()) {
                self.decide(input);
            }
        }
    }
);

/// The pick input a key code stands for: only Escape ends a pick from the keyboard.
fn key_input(code: u16) -> Option<PickInput> {
    (code == virtual_key(NamedKey::Escape)).then_some(PickInput::Escape)
}

impl PickPanel {
    /// The delivered event's point, not the live pointer: they differ for a click that is
    /// synthetic or handled after the pointer moved.
    fn at(&self, event: &NSEvent) -> (i32, i32) {
        let at = self.convertPointToScreen(event.locationInWindow());
        top_left(at, CGDisplayBounds(CGMainDisplayID()).size.height)
    }

    /// Runs one input through the shared pick machine and ends the pick as it says.
    fn decide(&self, input: PickInput) {
        let step = PICK.with(|pick| pick.borrow_mut().machine.step(input));
        self.act(step);
    }

    fn act(&self, step: PickStep) {
        match step {
            PickStep::Pass | PickStep::Swallow => {}
            PickStep::Clicked(point) => self.end(Some(point)),
            PickStep::Cancelled => self.end(None),
        }
    }

    /// Takes every panel off the screen, then reports how the pick ended.
    fn end(&self, how: PickEnd) {
        for panel in PICK.with(|pick| std::mem::take(&mut pick.borrow_mut().panels)) {
            panel.orderOut(None);
        }
        self.orderOut(None);
        if let Some(finish) = self.ivars().finish.borrow_mut().take() {
            finish(how);
        }
    }
}

/// The pick that runs on the main thread: its panels (one per display) and the decision
/// shared by every panel.
#[derive(Default)]
struct PickState {
    panels: Vec<Retained<PickPanel>>,
    machine: PickMachine,
}

thread_local! {
    /// AppKit objects live on the main thread only.
    static PICK: RefCell<PickState> = RefCell::new(PickState::default());
}

/// A screen point (AppKit counts from the bottom of the primary display) in the global
/// top-left space of window frames.
fn top_left(at: NSPoint, primary_height: f64) -> (i32, i32) {
    (at.x.round() as i32, (primary_height - at.y).round() as i32)
}

/// Shows the overlay over every display, one panel each, and calls `finish` once: with the
/// click, or with `None` for Escape, another button, or [`cancel`]; the pick ends on the
/// release.
///
/// `Err`, with `finish` never called, while a pick runs (it keeps its own `finish`), off the
/// main thread, where AppKit refuses to build a window, or without a screen.
pub(super) fn begin(finish: Box<dyn FnOnce(PickEnd)>) -> Result<(), AxError> {
    let mtm = MainThreadMarker::new().ok_or(AxError::Failure)?;
    if PICK.with(|pick| !pick.borrow().panels.is_empty()) {
        return Err(AxError::Failure);
    }
    // One overlay frame per screen: a window cannot span displays with separate Spaces, and
    // macOS relocates one that tries.
    let frames: Vec<NSRect> = NSScreen::screens(mtm).iter().map(|s| s.frame()).collect();
    if frames.is_empty() {
        return Err(AxError::Failure);
    }
    let finish: SharedFinish = Rc::new(RefCell::new(Some(finish)));
    let panels: Vec<Retained<PickPanel>> = frames
        .into_iter()
        .map(|frame| panel_over(mtm, frame, &finish))
        .collect();
    PICK.with(|pick| {
        *pick.borrow_mut() = PickState {
            panels: panels.clone(),
            machine: PickMachine::default(),
        }
    });
    for panel in &panels[1..] {
        panel.orderFront(None);
    }
    panels[0].makeKeyAndOrderFront(None);
    Ok(())
}

fn panel_over(mtm: MainThreadMarker, frame: NSRect, finish: &SharedFinish) -> Retained<PickPanel> {
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let this = PickPanel::alloc(mtm).set_ivars(PanelIvars {
        finish: Rc::clone(finish),
    });
    // SAFETY: `initWithContentRect:styleMask:backing:defer:` is `NSPanel`'s designated
    // initializer, sent to a freshly allocated subclass instance.
    let panel: Retained<PickPanel> = unsafe {
        msg_send![
            super(this),
            initWithContentRect: frame,
            styleMask: style,
            backing: NSBackingStoreType::Buffered,
            defer: Bool::NO
        ]
    };
    // SAFETY: the panel is owned by `Retained` and never closed, only ordered out; this keeps
    // AppKit from releasing it a second time if it were.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setLevel(NSScreenSaverWindowLevel);
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::colorWithWhite_alpha(0.0, 0.01)));
    panel.setHidesOnDeactivate(false);
    panel.setIgnoresMouseEvents(false);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel.setFrame_display(frame, true);
    panel
}

/// Ends the running pick on this thread without a window; nothing happens without one. With a
/// button of the pick still down it waits for the release, up to the grace of the machine.
pub(super) fn cancel() {
    let running = PICK.with(|pick| {
        let mut pick = pick.borrow_mut();
        let first = pick.panels.first().cloned()?;
        Some((first, pick.machine.cancel(Instant::now())))
    });
    if let Some((panel, step)) = running {
        panel.act(step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bottom_left_screen_point_flips_to_the_top_left_space() {
        let at = NSPoint::new(100.4, 200.0);
        assert_eq!(top_left(at, 900.0), (100, 700));
        assert_eq!(top_left(NSPoint::new(0.0, 900.0), 900.0), (0, 0));
    }

    #[test]
    fn a_negative_x_point_on_a_side_screen_keeps_its_sign() {
        // Primary height 1169; a point on the left screen, above the primary's bottom edge.
        assert_eq!(
            top_left(NSPoint::new(-3000.4, 1300.0), 1169.0),
            (-3000, -131)
        );
    }

    #[test]
    fn escape_cancels_a_pick_and_any_other_key_is_ignored() {
        let mut machine = PickMachine::default();
        let escape = key_input(0x35).expect("Escape is a pick input");
        assert_eq!(machine.step(escape), PickStep::Cancelled);
        assert_eq!(key_input(0x24), None);
    }
}
