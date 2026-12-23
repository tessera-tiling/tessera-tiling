// SPDX-License-Identifier: GPL-3.0-or-later
//! Screens, applications, focus and the window snapshot read through Accessibility.

use super::*;

/// Every screen as AppKit reports it (frame, visible frame, backing scale, localized name,
/// display number), flipped from AppKit's bottom-left origin to the top-left global space of
/// `CGDisplayBounds` and AX.
/// Empty off the main thread: `NSScreen` is `MainThreadOnly` in `objc2-app-kit`
/// (`screens` takes a `MainThreadMarker`). A hop to the main thread could deadlock
/// the caller that main is waiting on, so the caller is told instead (`displays`).
pub(super) fn screens(primary_height: f64) -> Vec<ScreenInfo> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let flip = |r: objc2_foundation::NSRect| {
        bottom_left_frame_to_top_left(
            r.origin.x,
            r.origin.y,
            r.size.width,
            r.size.height,
            primary_height,
        )
    };
    let number_key = NSString::from_str("NSScreenNumber");
    NSScreen::screens(mtm)
        .iter()
        .filter_map(|screen| {
            let full = flip(screen.frame())?;
            let visible = flip(screen.visibleFrame())?;
            let number = screen
                .deviceDescription()
                .objectForKey(&number_key)
                .and_then(|value| {
                    let value: &AnyObject = &value;
                    value
                        .downcast_ref::<NSNumber>()
                        .map(NSNumber::unsignedIntValue)
                });
            Some(ScreenInfo {
                number,
                full,
                visible,
                scale: rational_scale_from_factor(screen.backingScaleFactor()),
                name: screen.localizedName().to_string(),
            })
        })
        .collect()
}

unsafe extern "C" {
    /// ColorSync, public: a UUID that survives reboots, unlike the `CGDirectDisplayID`.
    /// Follows the Create rule; null when the display has none.
    fn CGDisplayCreateUUIDFromDisplayID(display: u32) -> *mut CFUUID;
}

/// The persistent UUID of a display as text (`CGDisplayCreateUUIDFromDisplayID`).
pub(super) fn display_uuid(id: u32) -> Option<String> {
    // SAFETY: plain value argument; the result is null or an owned CFUUID.
    let uuid = NonNull::new(unsafe { CGDisplayCreateUUIDFromDisplayID(id) })?;
    // SAFETY: Create rule, the pointer is an owned +1 reference.
    let uuid = unsafe { CFRetained::from_raw(uuid) };
    Some(CFUUID::new_string(None, Some(&uuid))?.to_string())
}

/// The full path of the executable `pid` runs (`proc_pidpath`); `None` when the process is gone
/// or its path cannot be read.
pub fn executable_path(pid: u32) -> Option<String> {
    // `PROC_PIDPATHINFO_MAXSIZE` in `<libproc.h>`: four times `MAXPATHLEN`.
    let mut buffer = [0u8; 4 * 1024];
    // SAFETY: `buffer` is writable for the size passed, and `proc_pidpath` writes at most that.
    let length = unsafe {
        libc::proc_pidpath(
            i32::try_from(pid).ok()?,
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
        )
    };
    let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
    Some(String::from_utf8_lossy(&buffer[..length]).into_owned())
}

/// The executable name and the localized name of an app, as a user writes them in a rule
/// (`Calculator`, `Calculadora`). Both are empty when the app is gone.
pub(super) fn app_names(app: &NSRunningApplication) -> (String, String) {
    let executable = app
        .executableURL()
        .and_then(|url| url.lastPathComponent())
        .map(|name| name.to_string())
        .unwrap_or_default();
    let name = app
        .localizedName()
        .map_or_else(|| executable.clone(), |name| name.to_string());
    (executable, name)
}

/// The identity a rule names an app by: the bundle id, else the executable name. `pid:<n>`
/// changes at every launch, so it is the last resort for an app with neither.
pub(super) fn stable_app_id(bundle_id: Option<String>, executable: &str, pid: u32) -> String {
    bundle_id.unwrap_or_else(|| {
        if executable.is_empty() {
            format!("pid:{pid}")
        } else {
            executable.to_owned()
        }
    })
}

/// Whether `el` is the focused window (`AXFocusedWindow`) of its app, frontmost or not.
/// `AXFocused` is per app, so a background app's key window reports it too; on macOS 27.3 a
/// window reads `AXFocused` as false even when it is the key window and refuses to set it, so
/// this is the per-app signal that holds there.
pub(super) fn is_app_focused_window(el: &AXUIElement, pid: u32) -> bool {
    // SAFETY: a valid pid; the call has no other preconditions.
    let app = unsafe { AXUIElement::new_application(pid as i32) };
    copy(&app, AxAttribute::Custom("AXFocusedWindow"))
        .ok()
        .and_then(|v| v.downcast::<AXUIElement>().ok())
        .is_some_and(|w| {
            let (a, b): (&CFType, &CFType) = (w.as_ref(), el.as_ref());
            a == b
        })
}

/// The one active window: the focused window of the frontmost app; this is the rule the
/// observer applies to `AXFocusedWindow`.
pub(super) fn is_active_window(el: &AXUIElement, pid: u32) -> bool {
    let front = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier());
    front.and_then(|p| u32::try_from(p).ok()) == Some(pid) && is_app_focused_window(el, pid)
}

/// Per-app focus of a window: its own `AXFocused`, or the app naming it its focused window.
pub(super) const fn in_app_focus(ax_focused: bool, app_focused_window: bool) -> bool {
    ax_focused || app_focused_window
}

/// `(focused, focused_in_app)` of a window, after the hidden-app rule.
pub(super) fn focus_flags(app_hidden: bool, raw: RawFocus) -> (bool, bool) {
    (
        holds_focus(app_hidden, raw.active),
        holds_focus(app_hidden, raw.in_app),
    )
}

/// What AX reports about a window's focus, before the hidden-app rule.
#[derive(Clone, Copy)]
pub(super) struct RawFocus {
    /// Active window of the frontmost application.
    pub(super) active: bool,
    /// Focused window within its own application (`AXFocused`).
    pub(super) in_app: bool,
}

pub(super) fn snapshot(entry: &Entry<Element>) -> Result<AxWindowSnapshot, AxError> {
    let el = &entry.element.0;
    // SAFETY: `CGPoint` matches `AXValueType::CGPoint`.
    let pos: CGPoint = unsafe { read_ax_value(el, AxAttribute::Position, AXValueType::CGPoint)? };
    // SAFETY: `CGSize` matches `AXValueType::CGSize`.
    let size: CGSize = unsafe { read_ax_value(el, AxAttribute::Size, AXValueType::CGSize)? };
    let frame = Rect::new(
        px(pos.x),
        px(pos.y),
        extent(size.width),
        extent(size.height),
    )
    .ok_or(AxError::NoValue)?;
    let settable_attributes: HashSet<AxAttribute> = WRITABLE
        .into_iter()
        .filter(|a| settable(el, &CFString::from_str(a.as_str())).unwrap_or(false))
        .collect();
    let size_settable = settable_attributes.contains(&AxAttribute::Size);
    let resizable = is_resizable(size_settable, !size_settable && zoom_button_enabled(el));
    let kind = window_kind(el).unwrap_or_default();
    let app_hidden = i32::try_from(entry.pid).is_ok_and(|pid| {
        // SAFETY: a valid pid; the call has no other preconditions.
        let app = unsafe { AXUIElement::new_application(pid) };
        read_bool(&app, AxAttribute::Custom("AXHidden"))
    });
    let (focused, focused_in_app) = focus_flags(
        app_hidden,
        RawFocus {
            active: is_active_window(el, entry.pid),
            in_app: in_app_focus(
                read_bool(el, AxAttribute::Focused),
                is_app_focused_window(el, entry.pid),
            ),
        },
    );
    let (executable, app_name) = i32::try_from(entry.pid)
        .ok()
        .and_then(NSRunningApplication::runningApplicationWithProcessIdentifier)
        .map_or_else(
            || (entry.app_id.clone(), entry.app_id.clone()),
            |app| app_names(&app),
        );
    Ok(AxWindowSnapshot {
        window_id: entry.id,
        pid: Some(entry.pid),
        app_id: entry.app_id.clone(),
        executable,
        app_name,
        title: read_string(el, AxAttribute::Title).unwrap_or_default(),
        frame,
        focused,
        focused_in_app,
        minimized: counts_as_minimized(read_bool(el, AxAttribute::Minimized), app_hidden),
        off_space: false,
        fullscreen: read_bool(el, AxAttribute::Fullscreen),
        kind,
        modal: read_bool(el, AxAttribute::Custom("AXModal")),
        resizable,
        movable: settable_attributes.contains(&AxAttribute::Position),
        settable_attributes,
    })
}

/// Standard windows and dialogs; palettes, drawers and sheets are not tiled.
///
/// Distinguishes managed windows, settled non-managed windows, and AX read errors.
pub(in crate::client) fn is_managed(el: &AXUIElement) -> bool {
    matches!(check_managed(el), AppWindowVerdict::AppWindow)
}

/// Returns `AppWindowVerdict::Unreadable` on an AX read error so the caller can
/// mark the pid as failed and replay its tracked windows.
pub(super) fn check_managed(el: &AXUIElement) -> AppWindowVerdict {
    let kind = copy(el, AxAttribute::Role).map(|value| {
        let role = value.downcast_ref::<CFString>().map(ToString::to_string);
        AxWindowKind::from_ax(
            role.as_deref(),
            read_string(el, AxAttribute::Subrole).as_deref(),
            read_string(el, AxAttribute::Custom("AXIdentifier")).as_deref(),
        )
        .map(AxWindowKind::window_kind)
    });
    is_app_window(kind)
}

pub(super) fn clickable_window(el: &AXUIElement) -> bool {
    clickable(
        read_string(el, AxAttribute::Role).as_deref(),
        read_string(el, AxAttribute::Subrole).as_deref(),
        read_string(el, AxAttribute::Custom("AXIdentifier")).as_deref(),
    )
}

// Check the native role before classification folds sheets into dialogs.
pub(super) fn clickable(
    role: Option<&str>,
    subrole: Option<&str>,
    identifier: Option<&str>,
) -> bool {
    if role != Some("AXWindow")
        || matches!(
            subrole,
            Some("AXSheet" | "AXDrawer" | "AXAttached" | "AXFloatingWindow")
        )
    {
        return false;
    }
    let kind = AxWindowKind::from_ax(role, subrole, identifier).map(AxWindowKind::window_kind);
    matches!(
        is_app_window(Ok::<_, ()>(kind)),
        AppWindowVerdict::AppWindow
    )
}

pub(super) fn window_kind(el: &AXUIElement) -> Option<AxWindowKind> {
    AxWindowKind::from_ax(
        read_string(el, AxAttribute::Role).as_deref(),
        read_string(el, AxAttribute::Subrole).as_deref(),
        read_string(el, AxAttribute::Custom("AXIdentifier")).as_deref(),
    )
}

/// The tracked window under the point `(x, y)` of the global top-left space: the public
/// hit-test (`AXUIElementCopyElementAtPosition`) climbed to its window, matched against the
/// registry. `None` for a point on no tracked window, which includes this process's own.
pub(super) fn window_at(
    registry: &Mutex<TrackedWindows<Element>>,
    x: i32,
    y: i32,
) -> Option<WindowId> {
    window_at_matching(registry, x, y, |_| true)
}

pub(super) fn window_at_matching(
    registry: &Mutex<TrackedWindows<Element>>,
    x: i32,
    y: i32,
    accept: impl FnOnce(&AXUIElement) -> bool,
) -> Option<WindowId> {
    // SAFETY: the system-wide element is a process-global token.
    let system = unsafe { AXUIElement::new_system_wide() };
    let mut out: *const AXUIElement = std::ptr::null();
    // SAFETY: `out` outlives the call; the point is in the space the API expects.
    check(unsafe { system.copy_element_at_position(x as f32, y as f32, NonNull::from(&mut out)) })
        .ok()?;
    // SAFETY: "Copy" rule: the callee returns +1 retain count.
    let hit = unsafe { CFRetained::from_raw(NonNull::new(out.cast_mut())?) };
    let mut pid: i32 = 0;
    // SAFETY: `pid` outlives the call.
    check(unsafe { hit.pid(NonNull::from(&mut pid)) }).ok()?;
    // The overlay is gone by now; a hit on this process is a window of Tessera, no rule target.
    if u32::try_from(pid).ok()? == std::process::id() {
        return None;
    }
    let window = if read_string(&hit, AxAttribute::Role).as_deref() == Some("AXWindow") {
        hit
    } else {
        copy(&hit, AxAttribute::Custom("AXWindow"))
            .ok()?
            .downcast::<AXUIElement>()
            .ok()?
    };
    // The filter may read AX attributes. Never hold the registry lock across IPC.
    if !accept(&window) {
        return None;
    }
    let target = Element(window);
    registry
        .lock()
        .ok()?
        .entries()
        .iter()
        .find(|entry| entry.element == target)
        .map(|entry| entry.id)
}

/// Whether the window an entry points at is gone for good: its element no
/// longer exists. A busy app answers `CannotComplete`, which keeps the entry,
/// and only `InvalidUiElement` drops it.
pub(super) fn is_gone(element: &Element) -> bool {
    matches!(
        copy(&element.0, AxAttribute::Role),
        Err(AxError::InvalidUiElement)
    )
}

#[cfg(test)]
mod tests {
    use super::{RawFocus, focus_flags, in_app_focus, stable_app_id};

    #[test]
    fn a_hidden_app_never_holds_the_focus() {
        let raw = |active, in_app| RawFocus { active, in_app };
        assert_eq!(focus_flags(true, raw(true, true)), (false, false));
        assert_eq!(focus_flags(false, raw(true, true)), (true, true));
        assert_eq!(focus_flags(false, raw(false, true)), (false, true));
    }

    #[test]
    fn a_window_the_app_names_its_focused_window_holds_per_app_focus_without_ax_focused() {
        // macOS 27.3 reads `AXFocused` as false on the key window itself.
        assert!(in_app_focus(false, true));
        assert!(in_app_focus(true, false));
        assert!(!in_app_focus(false, false));
        assert_eq!(
            focus_flags(
                false,
                RawFocus {
                    active: true,
                    in_app: in_app_focus(false, true),
                },
            ),
            (true, true)
        );
    }

    #[test]
    fn an_app_without_a_bundle_id_is_named_by_its_executable() {
        assert_eq!(
            stable_app_id(Some("com.apple.calculator".into()), "Calculator", 7),
            "com.apple.calculator"
        );
        assert_eq!(stable_app_id(None, "Calculator", 7), "Calculator");
        assert_eq!(stable_app_id(None, "", 7), "pid:7");
    }
}
