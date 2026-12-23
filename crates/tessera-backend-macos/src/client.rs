// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility client abstraction and test mock seam.

use std::collections::HashSet;
use std::mem::DropGuard;
use std::sync::Arc;

use tessera_backend::WindowId;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::OutputId;
#[cfg(target_os = "macos")]
use tessera_core::geometry::RationalScale;
use tessera_core::geometry::{Rect, Rotation};

use crate::error::{AxError, DisplayReadError};
use crate::hotkeys::{HotkeyError, HotkeyRegistration, HotkeySink, KeyboardLayout, SystemHotkey};

mod model;
pub use model::*;

/// Ends a click pick: called exactly once per [`AxClient::begin_pick`], with the window the
/// click landed on, or `None` when the pick ended without one (Escape, a click on no managed
/// window, [`AxClient::cancel_pick`]).
pub type PickSink = Arc<dyn Fn(Option<WindowId>) + Send + Sync>;

#[cfg(target_os = "macos")]
mod hotkey;
#[cfg(target_os = "macos")]
mod keyboard;
#[cfg(target_os = "macos")]
mod notification;
#[cfg(target_os = "macos")]
mod system;
#[cfg(target_os = "macos")]
pub use system::{AX_APP_READ_POLICY, SystemAxClient, accessibility_trusted, executable_path};

/// One screen as AppKit reports it, flipped to the top-left global space.
#[cfg(target_os = "macos")]
#[derive(Clone, Debug)]
pub(crate) struct ScreenInfo {
    /// `NSScreenNumber`: the `CGDirectDisplayID` of the screen.
    pub number: Option<u32>,
    pub full: Rect,
    pub visible: Rect,
    pub scale: Result<tessera_core::geometry::RationalScale, DisplayReadError>,
    #[cfg(target_os = "macos")]
    pub name: String,
}

/// The screen of display `id`: the one whose `NSScreenNumber` is `id`, or, for a screen that
/// reports no number, the one whose full area is `full`.
#[cfg(target_os = "macos")]
pub(crate) fn screen_info_of(id: u32, full: Rect, screens: &[ScreenInfo]) -> Option<&ScreenInfo> {
    screens.iter().find(|s| s.number == Some(id)).or_else(|| {
        screens
            .iter()
            .find(|s| s.number.is_none() && s.full == full)
    })
}

/// The displays that are not a secondary of a mirror set. Each pair is a display and the
/// display it mirrors (`CGDisplayMirrorsDisplay`, 0 when none): a software-mirrored display
/// has the bounds of its primary and is no output of its own.
#[cfg(target_os = "macos")]
pub(crate) fn without_mirrors(displays: &[(u32, u32)]) -> Vec<u32> {
    displays
        .iter()
        .filter(|(_, mirrors)| *mirrors == 0)
        .map(|(id, _)| *id)
        .collect()
}

/// The identity of a display: its UUID when available, otherwise its stable display name.
/// A missing UUID and name is reported rather than replaced with a per-boot display handle.
pub fn output_id_of(uuid: Option<&str>, name: Option<&str>) -> Result<OutputId, DisplayReadError> {
    if let Some(uuid) = uuid {
        return Ok(OutputId::from_stable_key(uuid));
    }
    name.filter(|name| !name.is_empty())
        .map(OutputId::from_stable_key)
        .ok_or(DisplayReadError::IdentityUnknown)
}

/// `CGDisplayRotation` degrees as an orthogonal [`Rotation`].
#[cfg(target_os = "macos")]
pub(crate) fn rotation_of(degrees: f64) -> Result<Rotation, DisplayReadError> {
    match degrees {
        0.0 => Ok(Rotation::Normal),
        90.0 => Ok(Rotation::Rotate90),
        180.0 => Ok(Rotation::Rotate180),
        270.0 => Ok(Rotation::Rotate270),
        d => Err(DisplayReadError::MalformedRotation(d)),
    }
}

#[cfg(all(test, target_os = "macos"))]
mod usable_area_tests {
    use super::*;
    use tessera_core::geometry::RationalScale;

    fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
        Rect::new(x, y, w, h).expect("rect")
    }

    fn screen(number: Option<u32>, full: Rect, visible: Rect) -> ScreenInfo {
        ScreenInfo {
            number,
            full,
            visible,
            scale: Ok(RationalScale::ONE),
            #[cfg(target_os = "macos")]
            name: format!("screen {number:?}"),
        }
    }

    #[test]
    fn the_screen_is_found_by_its_display_number_not_by_its_frame() {
        let full = rect(0, 0, 1920, 1080);
        let screens = [
            screen(Some(7), full, rect(0, 25, 1920, 1000)),
            screen(Some(9), full, rect(0, 0, 1920, 1080)),
        ];
        assert_eq!(
            screen_info_of(9, full, &screens).map(|s| s.visible),
            Some(rect(0, 0, 1920, 1080))
        );
    }

    #[test]
    fn a_screen_without_a_number_is_matched_by_its_full_area() {
        let full = rect(0, 0, 1920, 1080);
        let usable = rect(0, 25, 1920, 1000);
        let other = screen(None, rect(1920, 0, 800, 600), rect(1920, 0, 800, 580));
        let screens = [other, screen(None, full, usable)];
        assert_eq!(
            screen_info_of(3, full, &screens).map(|s| s.visible),
            Some(usable)
        );
    }

    #[test]
    fn a_malformed_scale_is_kept_per_screen_and_does_not_hide_other_screens() {
        let bad = rect(0, 0, 1920, 1080);
        let good = rect(1920, 0, 800, 600);
        let mut broken = screen(Some(1), bad, bad);
        broken.scale = Err(DisplayReadError::MalformedScale(f64::NAN));
        let screens = [broken, screen(Some(2), good, good)];
        assert!(matches!(
            screen_info_of(1, bad, &screens).map(|s| s.scale),
            Some(Err(DisplayReadError::MalformedScale(_)))
        ));
        assert_eq!(
            screen_info_of(2, good, &screens).map(|s| s.scale),
            Some(Ok(RationalScale::ONE))
        );
    }

    #[test]
    fn a_display_the_platform_did_not_list_has_no_usable_area() {
        assert!(screen_info_of(1, rect(0, 0, 1920, 1080), &[]).is_none());
    }

    #[test]
    fn a_mirrored_display_is_no_output_of_its_own() {
        // 2 mirrors 1: same bounds, one output.
        assert_eq!(without_mirrors(&[(1, 0), (2, 1), (3, 0)]), vec![1, 3]);
    }

    #[test]
    fn rotation_is_read_from_the_angle_and_an_odd_angle_is_an_error() {
        assert_eq!(rotation_of(0.0), Ok(Rotation::Normal));
        assert_eq!(rotation_of(90.0), Ok(Rotation::Rotate90));
        assert_eq!(rotation_of(180.0), Ok(Rotation::Rotate180));
        assert_eq!(rotation_of(270.0), Ok(Rotation::Rotate270));
        assert!(matches!(
            rotation_of(45.0),
            Err(DisplayReadError::MalformedRotation(_))
        ));
        assert!(rotation_of(f64::NAN).is_err());
    }
}

/// Receives notifications on the producer's thread; must not block.
pub type AxSink = Arc<dyn Fn(AxNotification) + Send + Sync>;

/// Keeps an observation alive; dropping it stops every producer.
pub type AxObservation = Box<dyn Send + Sync>;

/// Carbon `paramErr`: the status of a hotkey operation the client cannot perform.
const PARAM_ERR: i32 = -50;

/// Hardware/system client interface for macOS Accessibility.
///
/// Designed as a clean seam so all tests and contract verifications compile
/// and run reliably on both Linux (CI and local development) and macOS.
pub trait AxClient: Send + Sync {
    /// Whether this process has TCC Accessibility permission (`AXIsProcessTrusted`).
    fn is_process_trusted(&self) -> bool;

    /// Resolves a bundle id to the localized name of its running application.
    fn application_name(&self, _bundle_id: &str) -> Option<String> {
        None
    }

    /// Resolves a running process to its executable path.
    fn executable_path(&self, _pid: u32) -> Option<String> {
        None
    }
    /// Enumerates active displays.
    fn displays(&self) -> Result<Vec<AxDisplaySnapshot>, DisplayReadError>;

    /// Enumerates managed top-level windows.
    fn windows(&self) -> Result<Vec<AxWindowSnapshot>, AxError>;

    /// Whether the last [`Self::windows`] failed to list every app other than Tessera. An
    /// empty inventory then means nothing could be read, not that nothing is open; a partial
    /// failure is `false`.
    fn foreign_windows_unreadable(&self) -> bool {
        false
    }

    /// Windows whose latest read failed, so [`Self::windows`] reported their last known state
    /// in place of a read. The consumer must not judge what it cannot read.
    fn stale_windows(&self) -> HashSet<WindowId> {
        HashSet::new()
    }

    /// Every window the client knows and has not found gone, listed by the last
    /// [`Self::windows`] or not. `None` when it keeps no such record.
    fn tracked_windows(&self) -> Option<Vec<WindowId>> {
        None
    }

    /// Reads one window snapshot by ID.
    fn window(&self, id: WindowId) -> Result<AxWindowSnapshot, AxError>;

    /// Pre-checks if an attribute is settable (`AXUIElementIsAttributeSettable`).
    fn is_attribute_settable(&self, id: WindowId, attr: AxAttribute) -> Result<bool, AxError>;

    /// Mutates the window position (`AXUIElementSetAttributeValue(..., kAXPositionAttribute, ...)`).
    fn set_position(&self, id: WindowId, x: i32, y: i32) -> Result<(), AxError>;

    /// Mutates the window size (`AXUIElementSetAttributeValue(..., kAXSizeAttribute, ...)`).
    fn set_size(&self, id: WindowId, width: u32, height: u32) -> Result<(), AxError>;

    /// Requests window activation / focus.
    fn set_focused(&self, id: WindowId) -> Result<(), AxError>;

    /// Whether the window's owner app reports `AXFrontmost`. Unlike `NSWorkspace` (the
    /// inventory's `focused`) it answers at once after a successful activation request, and
    /// stays false when the app refuses it. A focus request counts only when this is true.
    fn app_frontmost(&self, id: WindowId) -> Result<bool, AxError>;

    /// Reads the window's own minimized flag for restore confirmation.
    fn is_minimized(&self, id: WindowId) -> Result<bool, AxError> {
        self.window(id).map(|window| window.minimized)
    }

    /// Minimizes or unminimizes a window.
    fn set_minimized(&self, id: WindowId, minimized: bool) -> Result<(), AxError>;

    /// Enters or exits native fullscreen by writing `AXFullScreen`.
    ///
    /// macOS creates the fullscreen Space on the display showing the window,
    /// never the main display: callers keep the window where it is instead of
    /// moving it first. Per-display routing is therefore inherent, not an argument.
    fn set_fullscreen(&self, _id: WindowId, _fullscreen: bool) -> Result<(), AxError> {
        Err(AxError::AttributeUnsupported)
    }
    /// Reads the `AXEnhancedUserInterface` boolean attribute from the window's
    /// owner application element. Returns `Ok(false)` if the attribute is
    /// unsupported, not present, or the window/application has no such setting.
    fn enhanced_user_interface(&self, _id: WindowId) -> Result<bool, AxError> {
        Ok(false)
    }

    /// Sets the `AXEnhancedUserInterface` boolean attribute on the window's
    /// owner application element.
    fn set_enhanced_user_interface(&self, _id: WindowId, _enabled: bool) -> Result<(), AxError> {
        Err(AxError::AttributeUnsupported)
    }

    /// Writes a window frame with AXEnhancedUserInterface temporarily disabled
    /// and the Mozilla bug 1664992 size -> position -> size sequence.
    ///
    /// Real window managers (Rectangle `AccessibilityElement.setFrame`, GlazeWM,
    /// LinearMouse) disable `AXEnhancedUserInterface` on the app element around
    /// frame mutations so VoiceOver/Chromium/Firefox do not animate or drop the
    /// second write. The second size write corrects sizes clamped while the
    /// window still spanned the old display geometry.
    ///
    /// The original enhanced UI setting is restored when the sequence ends,
    /// including on an error or a panic; a failed restore is logged at `warn`.
    ///
    /// On failure the error comes with the operation whose write raised it:
    /// `WindowResize` for either size write, `WindowMove` for the position write.
    fn write_frame(&self, id: WindowId, frame: Rect) -> Result<(), (AxError, BackendOperation)> {
        let _restore = disable_enhanced_user_interface(self, id);

        let w = frame.width();
        let h = frame.height();
        let x = frame.x();
        let y = frame.y();

        self.set_size(id, w, h)
            .map_err(|e| (e, BackendOperation::WindowResize))?;
        self.set_position(id, x, y)
            .map_err(|e| (e, BackendOperation::WindowMove))?;
        self.set_size(id, w, h)
            .map_err(|e| (e, BackendOperation::WindowResize))
    }

    /// Moves a window without writing its size, for a window whose `AXSize` is
    /// not settable (a fixed-size window). Same `AXEnhancedUserInterface`
    /// handling as [`AxClient::write_frame`].
    fn write_origin(&self, id: WindowId, x: i32, y: i32) -> Result<(), AxError> {
        let _restore = disable_enhanced_user_interface(self, id);
        self.set_position(id, x, y)
    }

    /// Whether [`AxClient::observe`] can deliver notifications on this client.
    ///
    /// Capability honesty hangs on this: `OutputObserve` is advertised only when
    /// a producer behind it exists.
    fn supports_observation(&self) -> bool {
        false
    }

    /// Starts event production into `sink` until the returned handle is dropped.
    ///
    /// `None` when the client cannot observe (or observation could not start);
    /// the session then falls back to diffing snapshots on every `events` call.
    fn observe(&self, _sink: AxSink) -> Option<AxObservation> {
        None
    }

    /// Whether the left mouse button is down right now (a drag may be in progress).
    fn left_button_down(&self) -> bool;

    /// Whether any mouse button is down right now.
    fn any_button_down(&self) -> bool;

    /// The pointer in the same global top-left space as window frames.
    fn pointer_location(&self) -> Option<(i32, i32)> {
        None
    }

    /// Whether [`AxClient::pointer_location`] can answer. Reading the pointer needs no grant.
    fn supports_pointer(&self) -> bool {
        false
    }

    /// The on-screen windows of every app, front to back, in the space of window frames
    /// (`CGWindowListCopyWindowInfo`; no Screen Recording grant for geometry). `None`
    /// when the client cannot list them: pointer hover then reports nothing.
    fn screen_windows(&self) -> Option<Vec<ScreenWindow>> {
        None
    }

    /// Whether [`AxClient::register_hotkey`] can register chords on this client.
    ///
    /// Capability honesty hangs on this: the hotkey operations are advertised only when a
    /// registrar exists. Carbon hotkeys need no TCC grant, so this is independent of trust.
    fn supports_hotkeys(&self) -> bool {
        false
    }

    /// Registers a global chord (`kVK_*` code + Carbon modifier mask) and calls `sink` on every
    /// press until the returned handle is dropped.
    fn register_hotkey(
        &self,
        _key_code: u32,
        _modifiers: u32,
        _sink: HotkeySink,
    ) -> Result<HotkeyRegistration, HotkeyError> {
        Err(HotkeyError::Failed(PARAM_ERR))
    }

    /// The chords the operating system reserves for its own shortcuts (`CopySymbolicHotKeys`,
    /// enabled entries). `None` when the client cannot read them, so no conflict is known.
    fn system_hotkeys(&self) -> Option<Vec<SystemHotkey>> {
        None
    }

    /// What the active keyboard layout types (`TISCopyCurrentKeyboardLayoutInputSource` and
    /// `UCKeyTranslate`). `None` when the client cannot read it: chords then use the ANSI
    /// codes of [`crate::hotkeys::key_for_name`].
    fn keyboard_layout(&self) -> Option<KeyboardLayout> {
        None
    }

    /// Calls `sink` whenever the selected keyboard input source changes, until the returned
    /// handle is dropped. `None` when the client has no such notification.
    fn watch_keyboard_layout(&self, _sink: HotkeySink) -> Option<AxObservation> {
        None
    }

    /// Moves the pointer to a point in the same global top-left space as window frames.
    /// `Err` when the platform refuses or the client cannot warp.
    fn warp_pointer(&self, _x: i32, _y: i32) -> Result<(), AxError> {
        Err(AxError::ActionUnsupported)
    }

    /// Whether [`AxClient::begin_pick`] can run: an overlay to take the click and the public
    /// hit-test (`AXUIElementCopyElementAtPosition`, which needs the Accessibility grant).
    fn supports_pick(&self) -> bool {
        false
    }

    /// Whether Stage Manager is on. It keeps the windows of other stages off screen, and no
    /// code reads what `AXWindows` then lists per stage: the answer only feeds a diagnostic.
    fn stage_manager_enabled(&self) -> bool {
        false
    }

    /// Whether the system's drag-to-tile organizer (macOS 15+: edge drag, Option-drag, top
    /// edge) is on: after a drop it resizes the window itself, as a late write the session
    /// must let finish before it reports the drop.
    fn native_drag_tiling_enabled(&self) -> bool {
        false
    }

    /// Starts a pick by click and calls `sink` once when it ends. While one runs this changes
    /// nothing. `Err` when the pick cannot start (not trusted, off the main thread).
    fn begin_pick(&self, _sink: PickSink) -> Result<(), AxError> {
        Err(AxError::ActionUnsupported)
    }

    /// Ends the running pick, which calls its sink with `None`; nothing happens without one.
    fn cancel_pick(&self) {}
}

/// Turns `AXEnhancedUserInterface` off when it is on and returns the guard that turns it back on
/// when dropped, so a frame write restores it on an early error return and while a panic
/// unwinds. `None` when the write did not turn the setting off, so there is nothing to restore.
fn disable_enhanced_user_interface<C: AxClient + ?Sized>(
    client: &C,
    window: WindowId,
) -> Option<impl Drop> {
    let was_enhanced = client.enhanced_user_interface(window).unwrap_or(false);
    let turned_off = was_enhanced && client.set_enhanced_user_interface(window, false).is_ok();
    turned_off.then(|| {
        DropGuard::new((), move |()| {
            // Only log: a panic here while unwinding would abort the process.
            if let Err(error) = client.set_enhanced_user_interface(window, true)
                && error != AxError::AttributeUnsupported
            {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::MACOS_SLUG,
                    &format_args!(
                        "failed to restore AXEnhancedUserInterface window={:?} error={}",
                        window, error
                    ),
                );
            }
        })
    })
}

/// Converts a `backingScaleFactor` into an exact [`RationalScale`], exact on the 1/120 or 1/1000 grid; off-grid factors are refused, never rounded.
///
/// macOS reports integer scales (1.0 or 2.0 on Retina) or fractional values in scaled display
/// modes (e.g. 1.25, 1.5). A factor that is not a positive finite number is an error too: a
/// default scale is never substituted.
#[cfg(target_os = "macos")]
pub(crate) fn rational_scale_from_factor(factor: f64) -> Result<RationalScale, DisplayReadError> {
    RationalScale::from_factor(factor).ok_or(DisplayReadError::MalformedScale(factor))
}

#[cfg(all(test, target_os = "macos"))]
mod scale_tests {
    use super::{DisplayReadError, rational_scale_from_factor};

    #[test]
    fn a_non_finite_or_non_positive_backing_scale_fails_closed_instead_of_becoming_one() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
            assert!(
                matches!(
                    rational_scale_from_factor(bad),
                    Err(DisplayReadError::MalformedScale(_))
                ),
                "backingScaleFactor {bad} must be rejected"
            );
        }
    }

    #[test]
    fn fractional_backing_scales_are_accepted() {
        assert!(rational_scale_from_factor(1.25).is_ok());
        assert!(rational_scale_from_factor(2.0).is_ok());
    }
}

#[cfg(test)]
mod cg_geometry_tests {
    use super::AxWindowKind;

    #[test]
    fn only_standard_windows_dialogs_and_floating_windows_are_managed() {
        for managed in ["AXStandardWindow", "AXDialog", "AXFloatingWindow"] {
            assert!(AxWindowKind::from_subrole(managed).is_some(), "{managed}");
        }
        assert_eq!(
            AxWindowKind::from_subrole("AXFloatingWindow"),
            Some(AxWindowKind::Floating)
        );
        for subrole in ["AXSheet", "AXDrawer"] {
            assert_eq!(
                AxWindowKind::from_subrole(subrole),
                Some(AxWindowKind::Dialog)
            );
        }
        // A subrole the table does not name is no window kind: the core judges it not an app window.
        for unknown in ["", "AXSystemDialog", "AXUnknown"] {
            assert!(AxWindowKind::from_subrole(unknown).is_none(), "{unknown}");
        }
    }
}
