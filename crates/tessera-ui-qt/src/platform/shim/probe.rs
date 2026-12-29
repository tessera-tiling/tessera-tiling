// SPDX-License-Identifier: GPL-3.0-or-later
//! The test driver of the shim (`cpp/shim_probe.cpp`): reading, driving and rendering the QML
//! the provider loads. Built only with the `probe` feature, which the crate's tests turn on,
//! so the shipped plugin carries none of it.

use std::ffi::{CString, c_char, c_int, c_void};
use std::time::Duration;

use tessera_ui::color_scheme::SchemeChoice;

mod announcements;
pub use announcements::{Politeness, record_announcements, take_announcements};

use super::scheme::Appearance;
use super::{Root, c_string, copy_text, milliseconds, on_app_thread};

/// The scheme path advertised to the desktop theme.
pub fn scheme_path() -> std::path::PathBuf {
    on_app_thread();
    // SAFETY: the application exists and the buffer holds capacity bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_scheme_path(out, capacity) })
        .expect("scheme property")
        .into()
}

unsafe extern "C" {
    fn tessera_qt_scheme_on_desktop(
        code: c_int,
        fallback: Appearance,
        face: c_int,
        ink: c_int,
        high_contrast: c_int,
        out: *mut c_int,
    );
    fn tessera_qt_scheme_path(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_clipboard_text(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_translate_qt(
        context: *const c_char,
        text: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_translate_ki18n(
        domain: *const c_char,
        text: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_count_buttons(
        root: *mut c_void,
        name: *const c_char,
        text: *const c_char,
    ) -> c_int;
    fn tessera_qt_cut_items(root: *mut c_void, out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_unnamed_controls(root: *mut c_void, out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_tree_dump(root: *mut c_void, out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_scroll_to_end(root: *mut c_void) -> c_int;
    fn tessera_qt_scroll_to_item(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_grab_png(root: *mut c_void, path: *const c_char) -> c_int;
    fn tessera_qt_grab_stats(root: *mut c_void, out: *mut c_int) -> c_int;
    fn tessera_qt_notice_contrast(root: *mut c_void, name: *const c_char) -> f64;
    fn tessera_qt_item_pixel(
        root: *mut c_void,
        name: *const c_char,
        x: f64,
        y: f64,
        out: *mut c_int,
    ) -> c_int;
    fn tessera_qt_item_rgba(
        root: *mut c_void,
        name: *const c_char,
        width: c_int,
        height: c_int,
        out: *mut u8,
    ) -> c_int;
    fn tessera_qt_item_scale(root: *mut c_void, name: *const c_char) -> f64;
    fn tessera_qt_item_accessible_exposed(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_top_window(name: *const c_char) -> *mut c_void;
    fn tessera_qt_items_painting(root: *mut c_void, prefix: *const c_char, rgb: c_int) -> c_int;
    fn tessera_qt_accessible_expanded(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_accessible_selected(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_accessible_press(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_item_rect(root: *mut c_void, name: *const c_char, out: *mut f64) -> c_int;
    fn tessera_qt_accessible_role(root: *mut c_void, name: *const c_char) -> c_int;
    fn tessera_qt_set_bool(object: *mut c_void, name: *const c_char, value: c_int) -> c_int;
    fn tessera_qt_window_has_maximize_button(object: *mut c_void) -> c_int;
    fn tessera_qt_window_accepts_pointer(object: *mut c_void) -> c_int;
    fn tessera_qt_window_is_tool(object: *mut c_void) -> c_int;
    fn tessera_qt_window_accepts_keyboard(object: *mut c_void) -> c_int;
    fn tessera_qt_window_is_maximized(object: *mut c_void) -> c_int;
    fn tessera_qt_window_is_fullscreen(object: *mut c_void) -> c_int;
    fn tessera_qt_window_is_active(object: *mut c_void) -> c_int;
    fn tessera_qt_windows(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_key_trace(on: c_int, out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_key_shift_pair_for(root: *mut c_void) -> c_int;
    fn tessera_qt_type_of(
        root: *mut c_void,
        name: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_accessible_name(
        root: *mut c_void,
        name: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_accessible_names(
        root: *mut c_void,
        name: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_accessible_description(
        root: *mut c_void,
        name: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_emit(root: *mut c_void, name: *const c_char, method: *const c_char) -> c_int;
    fn tessera_qt_emit_int(
        root: *mut c_void,
        name: *const c_char,
        method: *const c_char,
        value: c_int,
    ) -> c_int;
    fn tessera_qt_activate(root: *mut c_void, name: *const c_char, index: c_int) -> c_int;
    fn tessera_qt_point_at(root: *mut c_void, object_name: *const c_char, down: c_int) -> c_int;
    fn tessera_qt_leave_pointer(root: *mut c_void) -> c_int;
    fn tessera_qt_tab_focus(root: *mut c_void, start: c_int, region: *mut c_int) -> usize;
    fn tessera_qt_key_release(root: *mut c_void, key: c_int, modifiers: c_int);
    fn tessera_qt_key(
        root: *mut c_void,
        name: *const c_char,
        key: c_int,
        modifiers: c_int,
        text: *const c_char,
    ) -> c_int;
    fn tessera_qt_type_key(
        root: *mut c_void,
        key: c_int,
        modifiers: c_int,
        text: *const c_char,
    ) -> c_int;
    fn tessera_qt_icon_resolves(name: *const c_char) -> c_int;
    fn tessera_qt_process_events(ms: c_int);
}

/// The text on the clipboard: what [`super::clipboard_set`] put there, from the application's
/// own clipboard. Empty when nothing was copied.
pub fn clipboard_text() -> String {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_clipboard_text(out, capacity) })
        .unwrap_or_default()
}

/// The top-level windows of the application, one line each: name, class, `shown`/`hidden`,
/// `active`, and `focus` on the focus window, which takes the keys `QtTest` sends.
pub fn windows() -> String {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_windows(out, capacity) }).unwrap_or_default()
}

/// Starts recording the key events the application delivers (see [`key_trace_take`]).
pub fn key_trace_start() {
    on_app_thread();
    // SAFETY: no text is copied when `on` is set.
    unsafe { tessera_qt_key_trace(1, std::ptr::null_mut(), 0) };
}

/// Stops the record [`key_trace_start`] began and returns it: one line per key press, release,
/// shortcut override or shortcut event, with its receiver.
pub fn key_trace_take() -> String {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_key_trace(0, out, capacity) }).unwrap_or_default()
}

/// Whether the running record holds the injected Shift press and later release, both
/// compositor-delivered to the window `root` shows in. The C++ side compares the `QWindow`
/// taken at event capture (`QWindow` itself or `QQuickItem::window`), never an object name.
/// Peeks without stopping the record.
pub fn key_shift_pair_for(root: Root) -> bool {
    on_app_thread();
    // SAFETY: `root.0` is a live root, as in `grab_png`, and this is the GUI thread.
    unsafe { tessera_qt_key_shift_pair_for(root.0) != 0 }
}

/// The top-level window of the application named `object_name`; `None` when there is none.
pub fn top_window(object_name: &str) -> Option<Root> {
    on_app_thread();
    let name = c_string(object_name);
    // SAFETY: the application exists on this thread; the string lives through the call.
    let window = unsafe { tessera_qt_top_window(name.as_ptr()) };
    (!window.is_null()).then_some(Root(window))
}

/// What Qt's own catalogs make of `text` in `context` now.
pub fn translate_qt(context: &str, text: &str) -> String {
    on_app_thread();
    let (context, text) = (c_string(context), c_string(text));
    // SAFETY: the strings live through the call, `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe {
        tessera_qt_translate_qt(context.as_ptr(), text.as_ptr(), out, capacity)
    })
    .unwrap_or_default()
}

/// What the KI18n catalog `domain` makes of `text` now.
pub fn translate_ki18n(domain: &str, text: &str) -> String {
    on_app_thread();
    let (domain, text) = (c_string(domain), c_string(text));
    // SAFETY: as in [`translate_qt`].
    copy_text(|out, capacity| unsafe {
        tessera_qt_translate_ki18n(domain.as_ptr(), text.as_ptr(), out, capacity)
    })
    .unwrap_or_default()
}

impl Root {
    pub fn set_bool(self, name: &str, value: bool) -> bool {
        let name = c_string(name);
        // SAFETY: the root outlives the engine's use of it; the string lives through the call.
        unsafe { tessera_qt_set_bool(self.0, name.as_ptr(), c_int::from(value)) != 0 }
    }

    /// Whether the title bar of the window offers a maximize button; `None` when the root is
    /// not a window.
    pub fn has_maximize_button(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_has_maximize_button)
    }

    /// Whether the window takes the pointer, or lets it through to what is behind; `None` when the
    /// root is not a window.
    pub fn accepts_pointer(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_accepts_pointer)
    }

    pub fn is_tool_window(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_is_tool)
    }

    pub fn accepts_keyboard(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_accepts_keyboard)
    }

    /// Whether the window is in the maximized state; `None` when the root is not a window.
    pub fn is_maximized(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_is_maximized)
    }

    /// Whether the window is in the fullscreen state; `None` when the root is not a window.
    pub fn is_fullscreen(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_is_fullscreen)
    }

    /// Whether the window holds the keyboard focus of the session; `None` when the root is not
    /// a shown window.
    pub fn is_active(self) -> Option<bool> {
        self.window_flag(tessera_qt_window_is_active)
    }

    /// Reads a named window predicate of the probe: `1` yes, `0` no, `-1` not a window.
    fn window_flag(self, read: unsafe extern "C" fn(*mut c_void) -> c_int) -> Option<bool> {
        on_app_thread();
        // SAFETY: `self.0` is a live root, as in `grab_png`, and `on_app_thread` just checked
        // that this is the GUI thread; `read` is one of the crate's own probe predicates.
        match unsafe { read(self.0) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// The QML type name of the child `object_name` (`FormSwitchDelegate`).
    pub fn type_of(self, object_name: &str) -> Option<String> {
        let name = c_string(object_name);
        copy_text(|out, capacity| {
            // SAFETY: `out` has `capacity` bytes.
            unsafe { tessera_qt_type_of(self.0, name.as_ptr(), out, capacity) }
        })
    }

    /// The accessible name (`Accessible.name`) of the child `object_name`, as a screen reader
    /// reads it.
    pub fn accessible_name(self, object_name: &str) -> Option<String> {
        let name = c_string(object_name);
        copy_text(|out, capacity| {
            // SAFETY: `out` has `capacity` bytes.
            unsafe { tessera_qt_accessible_name(self.0, name.as_ptr(), out, capacity) }
        })
    }

    /// The names in the visible accessibility subtree, one per line.
    pub fn accessible_names(self, object_name: &str) -> Option<String> {
        let name = c_string(object_name);
        copy_text(|out, capacity| {
            // SAFETY: `out` has `capacity` bytes.
            unsafe { tessera_qt_accessible_names(self.0, name.as_ptr(), out, capacity) }
        })
    }

    /// The accessible description (`Accessible.description`) of the child `object_name`, which a
    /// screen reader reads after the name.
    pub fn accessible_description(self, object_name: &str) -> Option<String> {
        let name = c_string(object_name);
        copy_text(|out, capacity| {
            // SAFETY: `out` has `capacity` bytes.
            unsafe { tessera_qt_accessible_description(self.0, name.as_ptr(), out, capacity) }
        })
    }

    /// Presses the child `object_name` as a screen reader does; `false` when it offers no press.
    pub fn accessible_press(self, object_name: &str) -> bool {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root and the string remain live throughout this call, on the GUI thread.
        unsafe { tessera_qt_accessible_press(self.0, name.as_ptr()) != 0 }
    }

    /// Selection reported by the accessible interface of a segment or sidebar row.
    pub fn accessible_selected(self, object_name: &str) -> Option<bool> {
        let name = c_string(object_name);
        // SAFETY: the root and the string remain live throughout this query.
        match unsafe { tessera_qt_accessible_selected(self.0, name.as_ptr()) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// Whether a reader hears the child `object_name` as open (`Some(true)`) or closed
    /// (`Some(false)`); `None` when the child is missing or not expandable.
    pub fn accessible_expanded(self, object_name: &str) -> Option<bool> {
        match self.accessible_expanded_code(object_name) {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    /// The raw answer behind [`Self::accessible_expanded`]: 0 closed, 1 open, -1 no such child,
    /// -2 the child has no accessible interface, -3 it is neither expandable nor checkable.
    pub fn accessible_expanded_code(self, object_name: &str) -> i32 {
        let name = c_string(object_name);
        // SAFETY: `self.0` is a live root, as in `grab_png`; the string lives through the call.
        unsafe { tessera_qt_accessible_expanded(self.0, name.as_ptr()) }
    }

    /// The `QAccessible::Role` a reader announces for the child `object_name`; `None` when
    /// the child is missing or has no accessible interface.
    pub fn accessible_role(self, object_name: &str) -> Option<i32> {
        let name = c_string(object_name);
        // SAFETY: `self.0` is a live root, as in `grab_png`; the string lives through the call.
        let role = unsafe { tessera_qt_accessible_role(self.0, name.as_ptr()) };
        (role >= 0).then_some(role)
    }

    /// `[x, y, width, height]` of the QQuick item `object_name` in its window, in logical pixels;
    /// `None` when the item is missing or not in a window.
    pub fn item_rect(self, object_name: &str) -> Option<[f64; 4]> {
        let name = c_string(object_name);
        let mut rect = [0.0; 4];
        // SAFETY: `self.0` is a live root; `rect` holds the four doubles the call writes.
        let found = unsafe { tessera_qt_item_rect(self.0, name.as_ptr(), rect.as_mut_ptr()) };
        (found != 0).then_some(rect)
    }

    /// Emits the signal (or calls the function) `method` of the child `object_name`.
    pub fn emit(self, object_name: &str, method: &str) -> bool {
        let (name, method) = (c_string(object_name), c_string(method));
        // SAFETY: the strings live through the call.
        unsafe { tessera_qt_emit(self.0, name.as_ptr(), method.as_ptr()) != 0 }
    }

    /// As [`Root::emit`] for a signal taking one integer: a combo box's `activated(index)`.
    pub fn emit_int(self, object_name: &str, method: &str, value: i32) -> bool {
        let (name, method) = (c_string(object_name), c_string(method));
        // SAFETY: the strings live through the call.
        unsafe { tessera_qt_emit_int(self.0, name.as_ptr(), method.as_ptr(), value) != 0 }
    }

    /// Emits `activated(index)` of the combo box `object_name`, as a reader choosing its entry.
    pub fn activate(self, object_name: &str, index: i32) -> bool {
        let name = c_string(object_name);
        // SAFETY: as `emit`.
        unsafe { tessera_qt_activate(self.0, name.as_ptr(), index) != 0 }
    }

    /// The active item identity and whether it belongs to the section list or page.
    /// Start a walk by placing keyboard focus on the list.
    #[must_use]
    pub fn tab_focus(self, start: bool) -> (usize, bool, bool) {
        let mut region = 0;
        // SAFETY: the live root is on the GUI thread and region is writable for the call.
        let item = unsafe { tessera_qt_tab_focus(self.0, i32::from(start), &mut region) };
        (item, region == 1, region == 2)
    }

    /// Delivers a press of `key` with `modifiers` (`Qt::Key`, `Qt::KeyboardModifiers`) to the
    /// child `object_name` (the root window itself for an empty name, which hands it to its
    /// focus item and moves the focus on when the item lets Tab pass); `text` is what the key types
    /// (empty for a key that types nothing); whether it was accepted.
    pub fn press_key(self, object_name: &str, key: i32, modifiers: i32, text: &str) -> bool {
        let (name, text) = (c_string(object_name), c_string(text));
        // SAFETY: the strings live through the call.
        unsafe { tessera_qt_key(self.0, name.as_ptr(), key, modifiers, text.as_ptr()) != 0 }
    }

    /// Delivers the release of `key` to the window, which hands it to its focus item.
    pub fn release_key(self, key: i32, modifiers: i32) {
        // SAFETY: as `emit`; the root is a live window.
        unsafe { tessera_qt_key_release(self.0, key, modifiers) }
    }
    /// Types a key into this window as the platform does: a shortcut that takes the press keeps it
    /// from the focus item, while [`Self::press_key`] gives one press to both. `false` when the
    /// window is not active.
    pub fn type_key(self, key: i32, modifiers: i32, text: &str) -> bool {
        let text = c_string(text);
        // SAFETY: the string lives through the synchronous delivery to the live root.
        unsafe { tessera_qt_type_key(self.0, key, modifiers, text.as_ptr()) != 0 }
    }

    /// Sends a complete left click to this window alone, at the centre of its named item.
    pub fn click_item(self, object_name: &str) -> bool {
        let name = c_string(object_name);
        // SAFETY: the item name lives through synchronous delivery to the live root.
        unsafe { tessera_qt_point_at(self.0, name.as_ptr(), 2) != 0 }
    }

    /// Puts the pointer over the middle of the child `object_name` and, with `down`, holds the left
    /// button there; `false` when the window does not hold the child.
    pub fn point_at(self, object_name: &str, down: bool) -> bool {
        let name = c_string(object_name);
        // SAFETY: as `emit`.
        unsafe { tessera_qt_point_at(self.0, name.as_ptr(), c_int::from(down)) != 0 }
    }

    /// Moves the pointer outside this window and sends a leave event so hover and tooltips end.
    pub fn leave_pointer(self) -> bool {
        // SAFETY: as `emit`.
        unsafe { tessera_qt_leave_pointer(self.0) != 0 }
    }

    /// How many buttons below `object_name` (the window itself for an empty name) are
    /// labelled exactly `text`.
    pub fn count_buttons(self, object_name: &str, text: &str) -> usize {
        let (name, text) = (c_string(object_name), c_string(text));
        // SAFETY: `self.0` is a live root as in `grab_png`; the strings live through the call.
        let count = unsafe { tessera_qt_count_buttons(self.0, name.as_ptr(), text.as_ptr()) };
        usize::try_from(count).unwrap_or(0)
    }

    /// The visible texts the window cuts and its visible views that scroll sideways, one line
    /// each (class, nearest object name, text); `None` when the root is no window.
    pub fn cut_items(self) -> Option<Vec<String>> {
        // SAFETY: `self.0` is live as in `count_buttons`; `out` has `capacity` bytes.
        copy_text(|out, capacity| unsafe { tessera_qt_cut_items(self.0, out, capacity) })
            .map(|text| text.lines().map(str::to_owned).collect())
    }

    /// The visible controls of the window without an accessible name, one line each; `None`
    /// when the root is no window.
    pub fn unnamed_controls(self) -> Option<Vec<String>> {
        // SAFETY: as `cut_items`.
        copy_text(|out, capacity| unsafe { tessera_qt_unnamed_controls(self.0, out, capacity) })
            .map(|text| text.lines().map(str::to_owned).collect())
    }

    /// Every visible item of the window, depth first, one tab-separated line each (depth, class,
    /// object name, x, y, width, height, text, icon name, flickable offset, font, foreground, fill,
    /// radius, icon loaded); radius is empty when the item paints square corners.
    /// The final field is `1` or `0` when Qt observes a state, and empty otherwise.
    /// `None` when the root is no window.
    pub fn tree_dump(self) -> Option<String> {
        // SAFETY: as `cut_items`.
        copy_text(|out, capacity| unsafe { tessera_qt_tree_dump(self.0, out, capacity) })
    }

    /// Scrolls every visible flickable of the window to its end; `false` when the root is no
    /// window.
    pub fn scroll_to_end(self) -> bool {
        // SAFETY: `self.0` is a live root, as in `grab_png`; this is the GUI thread.
        unsafe { tessera_qt_scroll_to_end(self.0) != 0 }
    }
    /// Scrolls the item's ancestor views until its centre is visible.
    pub fn scroll_to_item(self, object_name: &str) -> bool {
        let name = c_string(object_name);
        // SAFETY: the root and name are live for this call on the GUI thread.
        unsafe { tessera_qt_scroll_to_item(self.0, name.as_ptr()) != 0 }
    }

    /// Renders the window to a PNG file at `path`, as the reader would see it; `false` when
    /// the root is no window or the file cannot be written.
    pub fn grab_png(self, path: &std::path::Path) -> bool {
        let path: CString = c_string(&path.to_string_lossy());
        // SAFETY: `self.0` is a root `load` took from the engine, which is never freed and
        // whose roots the shim never destroys, so it is live for the whole process; this is
        // the GUI thread, the only one that touches Qt objects. `path` is a NUL-terminated
        // string that lives through the call, which copies it.
        unsafe { tessera_qt_grab_png(self.0, path.as_ptr()) != 0 }
    }

    /// What the window draws, counted from its rendered pixels: `None` when the root is no
    /// window. A blank or one-color window has one distinct color and no foreground, whatever
    /// size its file would be.
    pub fn grab_stats(self) -> Option<GrabStats> {
        let mut out = [0 as c_int; 4];
        // SAFETY: `self.0` is a live root, as in `grab_png`; `out` holds the four integers
        // the shim writes.
        let drawn = unsafe { tessera_qt_grab_stats(self.0, out.as_mut_ptr()) };
        (drawn != 0).then(|| GrabStats {
            width: u32::try_from(out[0]).unwrap_or(0),
            height: u32::try_from(out[1]).unwrap_or(0),
            distinct_colors: u32::try_from(out[2]).unwrap_or(0),
            foreground_pixels: u32::try_from(out[3]).unwrap_or(0),
        })
    }

    /// How many visible items of this window whose object name starts with `prefix` paint an
    /// opaque pixel of `rgb` where they lie in the rendered window; `None` when none is visible
    /// or the window does not render.
    pub fn items_painting(self, prefix: &str, [red, green, blue]: [u8; 3]) -> Option<usize> {
        on_app_thread();
        let prefix = c_string(prefix);
        let rgb = (c_int::from(red) << 16) | (c_int::from(green) << 8) | c_int::from(blue);
        // SAFETY: `self.0` is a live root, as in `grab_png`, and `on_app_thread` just checked
        // that this is the GUI thread; the string lives through the call.
        let painting = unsafe { tessera_qt_items_painting(self.0, prefix.as_ptr(), rgb) };
        usize::try_from(painting).ok()
    }

    /// Peak contrast of the inline message icon in the composited window, zero if missing.
    pub fn notice_contrast(self, object_name: &str) -> f64 {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root is live on the GUI thread and the name outlives the call.
        unsafe { tessera_qt_notice_contrast(self.0, name.as_ptr()) }
    }

    /// The pixel of the item `object_name` rendered alone, at (`x`, `y`) in the item's own
    /// coordinates, as premultiplied `[alpha, red, green, blue]`; `None` when the item is missing,
    /// empty, or the grab does not finish.
    pub fn item_pixel(self, object_name: &str, x: f64, y: f64) -> Option<[u8; 4]> {
        on_app_thread();
        let name = c_string(object_name);
        let mut out = [0 as c_int; 4];
        // SAFETY: `self.0` is a live root, as in `grab_png`, and `on_app_thread` just checked
        // that this is the GUI thread; `out` holds the four integers the shim writes and the
        // string lives through the call.
        let drawn = unsafe { tessera_qt_item_pixel(self.0, name.as_ptr(), x, y, out.as_mut_ptr()) };
        (drawn != 0).then(|| out.map(|channel| u8::try_from(channel).unwrap_or(u8::MAX)))
    }
    pub fn item_accessible_exposed(self, object_name: &str) -> Option<bool> {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root is live on the GUI thread and the name lives through the call.
        match unsafe { tessera_qt_item_accessible_exposed(self.0, name.as_ptr()) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    pub fn item_scale(self, object_name: &str) -> f64 {
        on_app_thread();
        let name = c_string(object_name);
        // SAFETY: the root is live on the GUI thread and the name lives through the call.
        unsafe { tessera_qt_item_scale(self.0, name.as_ptr()) }
    }

    pub fn item_rgba(self, object_name: &str, width: u32, height: u32) -> Option<Vec<u8>> {
        on_app_thread();
        let name = c_string(object_name);
        let mut out = vec![
            0;
            (width as usize)
                .checked_mul(height as usize)?
                .checked_mul(4)?
        ];
        // SAFETY: the root is live on the GUI thread and the output has width * height RGBA bytes.
        let drawn = unsafe {
            tessera_qt_item_rgba(
                self.0,
                name.as_ptr(),
                width.try_into().ok()?,
                height.try_into().ok()?,
                out.as_mut_ptr(),
            )
        };
        (drawn != 0).then_some(out)
    }
}

/// The counts [`Root::grab_stats`] reads from a rendered window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrabStats {
    pub width: u32,
    pub height: u32,
    /// Distinct pixel colors, counted up to 4096.
    pub distinct_colors: u32,
    /// Pixels that differ from the one in the top-left corner (the window background).
    pub foreground_pixels: u32,
}

/// Whether Qt resolves the icon `name` from an icon theme, the icons the application ships
/// included, without the unthemed fallback paths KDE's icon loader never searches.
pub fn icon_resolves(name: &str) -> bool {
    on_app_thread();
    let name = c_string(name);
    // SAFETY: the string lives through the call, which does not keep it.
    unsafe { tessera_qt_icon_resolves(name.as_ptr()) != 0 }
}

/// Runs the event loop for `duration`, so queued QML work finishes.
pub fn process_events(duration: Duration) {
    on_app_thread();
    // SAFETY: the application exists and this is its thread.
    unsafe { tessera_qt_process_events(milliseconds(duration)) }
}

/// The window face, the ink over it and the ink of a link (`0xRRGGBB`) of the appearance `choice` names on a desktop
/// that draws `face` and `ink` whatever appearance it is asked for.
pub fn scheme_on_desktop(
    choice: SchemeChoice,
    (face, ink): (i32, i32),
    high_contrast: bool,
) -> [i32; 3] {
    on_app_thread();
    let fallback = Appearance::of_the_core(choice == SchemeChoice::Dark);
    let mut out = [0; 3];
    // SAFETY: the application exists on this thread and `out` holds the three values written.
    unsafe {
        tessera_qt_scheme_on_desktop(
            c_int::from(choice.code()),
            fallback,
            face,
            ink,
            c_int::from(high_contrast),
            out.as_mut_ptr(),
        );
    }
    out
}
