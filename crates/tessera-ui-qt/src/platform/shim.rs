// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe Rust over `cpp/shim.cpp`: the application object, the shared QML engine, timers,
//! descriptor watches and the clipboard. The C functions take plain C data, so this is the
//! only place that holds `unsafe`; every function of it runs on the thread that created the
//! application (the main thread of the process).
//!
//! The calls that read, drive and render the loaded QML are a test driver, not part of the
//! provider: they live in `probe`, built only with the `probe` feature the tests turn on.

#![allow(unsafe_code)]

use std::ffi::{CString, c_char, c_int, c_void};
use std::os::fd::{AsRawFd, OwnedFd};
use std::time::Duration;

#[cfg(feature = "probe")]
mod probe;
#[cfg(feature = "probe")]
pub use probe::*;
mod input_area;
pub use input_area::composited;
mod scheme;
pub use scheme::apply_scheme;
pub(crate) use scheme::refresh_scheme;

type Tick = unsafe extern "C" fn(*mut c_void) -> c_int;
type Release = unsafe extern "C" fn(*mut c_void);

/// A shim call that failed. `Display` of `WatchRefused` and `EngineNotRunning` is the catalog
/// id with no translation; the words come from [`ShimError::text`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ShimError {
    /// Qt refused to watch the descriptor.
    #[error("error-ui-qt-watch-refused")]
    WatchRefused,
    /// The shared engine is not running: the load reached the shim before `app_new` built it.
    /// The id is `tessera_i18n::UI_QT_QML_ENGINE_NOT_RUNNING`, which the C++ side reports.
    #[error("error-ui-qt-qml-engine-not-running")]
    EngineNotRunning,
    /// Qt could not load a QML file. The text is what Qt reported (a missing module, a syntax
    /// error): Qt's own words, which no catalog translates.
    #[error("{0}")]
    Load(String),
}

impl ShimError {
    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &tessera_i18n::Localizer) -> String {
        match self {
            Self::WatchRefused | Self::EngineNotRunning => localizer.text(self.to_string()),
            Self::Load(errors) => errors.clone(),
        }
    }
}

unsafe extern "C" {
    fn tessera_qt_swap_put(
        key: *const c_char,
        rgba: *const u8,
        width: c_int,
        height: c_int,
        length: c_int,
    ) -> c_int;
    fn tessera_qt_swap_clear(prefix: *const c_char);
    fn tessera_qt_app_new(
        args: *const *const c_char,
        count: c_int,
        desktop_file: *const c_char,
        fallback_icon: *const c_char,
    ) -> c_int;
    fn tessera_qt_highlight() -> c_int;
    fn tessera_qt_set_highlight(value: c_int);
    fn tessera_qt_paint_accent(highlight: c_int, text: c_int);
    fn tessera_qt_watch_palette(tick: Tick, release: Release, context: *mut c_void) -> c_int;
    fn tessera_qt_restore_native_accent();
    fn tessera_qt_native_highlight() -> c_int;
    fn tessera_qt_window_background() -> c_int;
    fn tessera_qt_set_window_background(value: c_int);
    fn tessera_qt_window_text() -> c_int;
    fn tessera_qt_set_window_text(value: c_int);
    fn tessera_qt_exec() -> c_int;
    fn tessera_qt_quit();
    fn tessera_qt_set_language(tag: *const c_char);
    fn tessera_qt_add_icon_root(root: *const c_char);
    fn tessera_qt_every(ms: c_int, tick: Tick, release: Release, context: *mut c_void);
    fn tessera_qt_once(ms: c_int, tick: Tick, release: Release, context: *mut c_void);
    fn tessera_qt_watch(fd: c_int, tick: Tick, release: Release, context: *mut c_void) -> c_int;
    fn tessera_qt_clipboard_set(text: *const c_char);
    fn tessera_qt_clipboard_owned() -> c_int;
    fn tessera_qt_load(url: *const c_char) -> *mut c_void;
    fn tessera_qt_load_with_int_properties(
        url: *const c_char,
        count: c_int,
        names: *const *const c_char,
        values: *const c_int,
    ) -> *mut c_void;
    fn tessera_qt_load_error(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_invoke_text(
        object: *mut c_void,
        method: *const c_char,
        text: *const c_char,
        number: c_int,
    ) -> c_int;
    fn tessera_qt_invoke(object: *mut c_void, method: *const c_char) -> c_int;
    fn tessera_qt_window_id(object: *mut c_void) -> u64;
    fn tessera_qt_text_of(
        root: *mut c_void,
        name: *const c_char,
        property: *const c_char,
        out: *mut c_char,
        capacity: c_int,
    ) -> c_int;
    fn tessera_qt_set_text(
        root: *mut c_void,
        name: *const c_char,
        property: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn tessera_qt_has_layer_shell(root: *mut c_void) -> c_int;
    fn tessera_qt_desktop_file_name(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_platform_name(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_window_icon_name(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_window_icon_is_null() -> c_int;
    fn tessera_qt_runtime_version(out: *mut c_char, capacity: c_int) -> c_int;
    fn tessera_qt_flush_deferred_deletes();
    fn tessera_qt_choose_folder(
        title: *const c_char,
        initial: *const u8,
        initial_length: c_int,
        poll_ms: c_int,
        done: FolderDone,
        context: *mut c_void,
    );
}

/// Copies a prepared RGBA frame into Qt's native image cache.
pub(crate) fn put_swap_frame(key: &str, frame: &tessera_ui::thumbnail::Thumbnail) -> bool {
    let (Ok(key), Ok(width), Ok(height), Ok(length)) = (
        CString::new(key),
        c_int::try_from(frame.width),
        c_int::try_from(frame.height),
        c_int::try_from(frame.rgba.len()),
    ) else {
        return false;
    };
    if width > c_int::MAX / 4 {
        return false;
    }
    // SAFETY: Qt copies the live pixel buffer and key before returning; their lengths are checked above.
    unsafe { tessera_qt_swap_put(key.as_ptr(), frame.rgba.as_ptr(), width, height, length) != 0 }
}

pub(crate) fn clear_swap_frames(prefix: &str) {
    if let Ok(prefix) = CString::new(prefix) {
        // SAFETY: Qt reads the NUL-terminated prefix only during this call.
        unsafe { tessera_qt_swap_clear(prefix.as_ptr()) }
    }
}

/// A callback the C++ side owns until its timer or watch is gone.
type Boxed = Box<dyn FnMut() -> bool>;

unsafe extern "C" fn tick(context: *mut c_void) -> c_int {
    // SAFETY: `context` is the `Box<Boxed>` leaked by `install`, alive until `release`.
    let callback = unsafe { &mut *context.cast::<Boxed>() };
    c_int::from(callback())
}

unsafe extern "C" fn release(context: *mut c_void) {
    // SAFETY: the one call that frees what `install` leaked.
    drop(unsafe { Box::from_raw(context.cast::<Boxed>()) });
}

/// Leaks `callback` for the C++ side; `release` frees it.
fn install(callback: Boxed) -> *mut c_void {
    Box::into_raw(Box::new(callback)).cast()
}

fn milliseconds(interval: Duration) -> c_int {
    c_int::try_from(interval.as_millis()).unwrap_or(c_int::MAX)
}

/// A string for C; text with an interior NUL (never the paths and names used here) is cut.
fn c_string(text: &str) -> CString {
    CString::new(text.split('\0').next().unwrap_or_default()).unwrap_or_default()
}

thread_local! {
    /// Set by a successful [`app_new`]: the thread that owns the Qt application.
    static APP_THREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Every wrapper below that reaches Qt calls this first: the C++ side assumes the
/// application exists and this is its thread, so a call without it must not cross the FFI.
fn on_app_thread() {
    assert!(
        APP_THREAD.get(),
        "the Qt shim is used before `app_new` succeeded or off the application's thread"
    );
}

/// Creates the application object and the shared engine; `false` when Qt cannot start
/// (no display). The window icon falls back to the application icon the core names.
pub fn app_new(args: &[String], desktop_file_name: &str) -> bool {
    let owned: Vec<CString> = args.iter().map(|argument| c_string(argument)).collect();
    let pointers: Vec<*const c_char> = owned.iter().map(|argument| argument.as_ptr()).collect();
    let desktop = c_string(desktop_file_name);
    let fallback = c_string(tessera_ui::preferences::navigation::APPLICATION_ICON);
    let count = c_int::try_from(pointers.len()).unwrap_or(0);
    // SAFETY: the pointers and the strings behind them live through the call, which copies
    // them.
    let created = unsafe {
        tessera_qt_app_new(
            pointers.as_ptr(),
            count,
            desktop.as_ptr(),
            fallback.as_ptr(),
        ) != 0
    };
    if created {
        APP_THREAD.set(true);
        if let Some(root) = tessera_ui_platform_freedesktop::icon_dir::registered_icon_dir() {
            let root = c_string(&root.to_string_lossy());
            // SAFETY: the application exists on this thread; the string lives through the
            // call, which copies it.
            unsafe { tessera_qt_add_icon_root(root.as_ptr()) };
        }
    }
    created
}

/// Deletes every object still waiting on `deleteLater`. The application is leaked, so a delete
/// left pending at exit would run in Qt Core's static destructors, after Qt Gui is gone (a
/// SIGSEGV at exit).
pub fn flush_deferred_deletes() {
    on_app_thread();
    // SAFETY: the application exists and this is its thread.
    unsafe { tessera_qt_flush_deferred_deletes() };
}

/// The accent colour of the platform theme in force, as red, green and blue.
pub fn highlight() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_highlight() }.to_be_bytes();
    (red, green, blue)
}

/// The window face the platform theme publishes, as red, green and blue.
pub fn window_background() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_window_background() }.to_be_bytes();
    (red, green, blue)
}

/// Publishes `(red, green, blue)` as the window face of the application palette, as the
/// platform theme does when it switches schemes.
pub fn set_window_background((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_set_window_background(value) }
}

/// The ink the platform theme publishes over the window face, as red, green and blue.
pub fn window_text() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_window_text() }.to_be_bytes();
    (red, green, blue)
}

/// Publishes `(red, green, blue)` as the ink over the window face of the application palette,
/// as the platform theme does when it switches schemes.
pub fn set_window_text((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_set_window_text(value) }
}

/// Publishes `(red, green, blue)` as the accent of the application palette, as the platform
/// theme does when the user picks another.
pub fn set_highlight((red, green, blue): (u8, u8, u8)) {
    on_app_thread();
    let value = c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue);
    // SAFETY: the application exists on this thread; the call reads one integer.
    unsafe { tessera_qt_set_highlight(value) }
}

/// Paints `highlight` and the ink over it, `text`, as the accent of the application palette, over
/// the platform's: the platform accent ([`native_highlight`]) stays the one it published, and
/// [`watch_palette`] does not hear this change.
pub fn paint_accent((red, green, blue): (u8, u8, u8), text: (u8, u8, u8)) {
    on_app_thread();
    let rgb = |(red, green, blue): (u8, u8, u8)| {
        c_int::from(red) << 16 | c_int::from(green) << 8 | c_int::from(blue)
    };
    // SAFETY: as `set_highlight`.
    unsafe { tessera_qt_paint_accent(rgb((red, green, blue)), rgb(text)) }
}

/// Puts the accent of the platform theme (and the ink over it) back in the application palette.
pub fn restore_native_accent() {
    on_app_thread();
    // SAFETY: the application exists on this thread; the call takes no arguments.
    unsafe { tessera_qt_restore_native_accent() }
}

/// The accent the platform publishes now, as red, green and blue, whatever the application paints
/// over it ([`paint_accent`]).
pub fn native_highlight() -> (u8, u8, u8) {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    let [_, red, green, blue] = unsafe { tessera_qt_native_highlight() }.to_be_bytes();
    (red, green, blue)
}

/// Calls `changed`, once the loop turns, each time the platform publishes another accent: the
/// application palette changing under the application, or a theme change. Replaces the watch
/// installed before; whether Qt watches.
pub fn watch_palette(mut changed: Box<dyn FnMut()>) -> bool {
    on_app_thread();
    let callback: Boxed = Box::new(move || {
        changed();
        true
    });
    // SAFETY: the context is freed by `release` when the watch is replaced, or at once when the
    // call refuses.
    unsafe { tessera_qt_watch_palette(tick, release, install(callback)) != 0 }
}

/// Runs the event loop until [`quit`]; the loop's exit code.
pub fn exec() -> i32 {
    on_app_thread();
    // SAFETY: the application exists (`app_new`), and this is its thread.
    unsafe { tessera_qt_exec() }
}

pub fn quit() {
    on_app_thread();
    // SAFETY: as `exec`.
    unsafe { tessera_qt_quit() }
}

/// Puts the Kirigami catalog of `tag` in force and retranslates the shared engine's QML.
pub fn set_language(tag: &str) {
    on_app_thread();
    let tag = c_string(tag);
    // SAFETY: the application exists on this thread; the string lives through the call, which
    // copies it.
    unsafe { tessera_qt_set_language(tag.as_ptr()) };
}

/// Calls `callback` every `interval` until it returns `false`.
pub fn every(interval: Duration, callback: Boxed) {
    on_app_thread();
    // SAFETY: the context is freed by `release` when the timer is.
    unsafe { tessera_qt_every(milliseconds(interval), tick, release, install(callback)) }
}

/// Calls `callback` once after `delay`.
pub fn once(delay: Duration, callback: Box<dyn FnOnce()>) {
    on_app_thread();
    let mut callback = Some(callback);
    let once: Boxed = Box::new(move || {
        if let Some(callback) = callback.take() {
            callback();
        }
        false
    });
    // SAFETY: as `every`.
    unsafe { tessera_qt_once(milliseconds(delay), tick, release, install(once)) }
}

/// Whether this process still owns the clipboard.
pub fn clipboard_owned() -> bool {
    on_app_thread();
    // SAFETY: the application exists and this is its thread.
    unsafe { tessera_qt_clipboard_owned() != 0 }
}

/// Calls `callback` whenever `fd` is readable until it returns `false`; the watch owns `fd`.
pub fn watch(fd: OwnedFd, mut callback: Boxed) -> Result<(), tessera_ui::UiRuntimeError> {
    on_app_thread();
    let raw = fd.as_raw_fd();
    // The descriptor lives exactly as long as the watch: the closure owns it.
    let owning: Boxed = Box::new(move || {
        let _keep = &fd;
        callback()
    });
    let context = install(owning);
    // SAFETY: as `every`; on refusal the context is freed here, as nothing took it.
    if unsafe { tessera_qt_watch(raw, tick, release, context) } == 0 {
        // SAFETY: C++ refused the watch and never kept the context.
        unsafe { release(context) };
        return Err(tessera_ui::UiRuntimeError::catalog(
            tessera_i18n::ids::ERROR_UI_QT_WATCH_REFUSED,
        ));
    }
    Ok(())
}

pub fn clipboard_set(text: &str) {
    on_app_thread();
    let text = c_string(text);
    // SAFETY: the string lives through the call, which copies it.
    unsafe { tessera_qt_clipboard_set(text.as_ptr()) }
}

/// The C callback of [`choose_folder`]: `code` 1 selects, 0 cancels, anything else failed.
type FolderDone = unsafe extern "C" fn(*mut c_void, c_int, *const u8, c_int);

unsafe extern "C" fn folder_chosen(
    context: *mut c_void,
    code: c_int,
    path: *const u8,
    length: c_int,
) {
    // SAFETY: `context` is the `Box` leaked below, and this is its one call. `path` is valid for
    // `length` bytes until this returns.
    let done = unsafe { Box::from_raw(context.cast::<Box<dyn FnOnce(i32, Vec<u8>)>>()) };
    let bytes = if path.is_null() || length <= 0 {
        Vec::new()
    } else {
        // SAFETY: `path` is non-null and valid for `length` bytes until this returns.
        unsafe { std::slice::from_raw_parts(path, usize::try_from(length).unwrap_or(0)) }.to_vec()
    };
    done(code, bytes);
}

/// Opens the owner-bound directory dialog. `false` when this is not the application thread:
/// `done` is not called, and the caller reports the failure.
pub fn choose_folder(
    title: &str,
    initial: Option<&std::path::Path>,
    done: Box<dyn FnOnce(i32, Vec<u8>)>,
) -> bool {
    if !APP_THREAD.get() {
        return false;
    }
    let title = c_string(title);
    let initial_bytes = initial.map_or_else(Vec::new, |path| {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    });
    let initial_ptr = if initial_bytes.is_empty() {
        std::ptr::null()
    } else {
        initial_bytes.as_ptr()
    };
    let length = c_int::try_from(initial_bytes.len()).unwrap_or(0);
    let context = Box::into_raw(Box::new(done)).cast();
    // SAFETY: the title and the initial bytes live through the call, which copies them. `done`
    // runs once, on this thread, and frees `context`.
    unsafe {
        tessera_qt_choose_folder(
            title.as_ptr(),
            initial_ptr,
            length,
            tessera_ui::preferences::window_controller::FOLDER_DIALOG_POLL_MS,
            folder_chosen,
            context,
        );
    }
    true
}

/// Loads the QML file at `url` with the int properties `properties` set before it is
/// created: the object has them from its first layout. The error is the text Qt reported.
pub fn load_with(url: &str, properties: &[(&str, i32)]) -> Result<Root, ShimError> {
    on_app_thread();
    let url = c_string(url);
    let owned: Vec<CString> = properties.iter().map(|(name, _)| c_string(name)).collect();
    let names: Vec<*const c_char> = owned.iter().map(|name| name.as_ptr()).collect();
    let values: Vec<c_int> = properties.iter().map(|(_, value)| *value).collect();
    let count = c_int::try_from(names.len()).unwrap_or(0);
    // SAFETY: the pointers and the strings behind them live through the call, which copies
    // them.
    let root = unsafe {
        tessera_qt_load_with_int_properties(url.as_ptr(), count, names.as_ptr(), values.as_ptr())
    };
    if !root.is_null() {
        return Ok(Root(root));
    }
    // SAFETY: `out` has `capacity` bytes.
    let errors = copy_text(|out, capacity| unsafe { tessera_qt_load_error(out, capacity) });
    let errors = errors.unwrap_or_default();
    // The shim reports the catalog id when the engine is absent: that one is ours to translate,
    // unlike the Qt words a failed component reports.
    if errors == tessera_i18n::UI_QT_QML_ENGINE_NOT_RUNNING {
        return Err(ShimError::EngineNotRunning);
    }
    Err(ShimError::Load(errors))
}

/// A QML root object the shared engine loaded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Root(*mut c_void);

/// Loads the QML file at `url` (`qrc:/...`) into the shared engine; `None` when it fails.
pub fn load(url: &str) -> Option<Root> {
    on_app_thread();
    let url = c_string(url);
    // SAFETY: the string lives through the call.
    let root = unsafe { tessera_qt_load(url.as_ptr()) };
    (!root.is_null()).then_some(Root(root))
}

impl Root {
    /// Calls the QML function `method(text, number)` of the root.
    pub fn invoke_text(self, method: &str, text: &str, number: i32) -> bool {
        let (method, text) = (c_string(method), c_string(text));
        // SAFETY: the root outlives the engine's use of it; the strings live through the call.
        unsafe { tessera_qt_invoke_text(self.0, method.as_ptr(), text.as_ptr(), number) != 0 }
    }

    /// Calls the argument-less QML function `method` of the root.
    pub fn invoke(self, method: &str) -> bool {
        let method = c_string(method);
        // SAFETY: as `invoke_text`.
        unsafe { tessera_qt_invoke(self.0, method.as_ptr()) != 0 }
    }

    /// The platform window id of the root, `0` while it has none.
    pub fn window_id(self) -> u64 {
        // SAFETY: as `invoke_text`.
        unsafe { tessera_qt_window_id(self.0) }
    }

    /// The property `property` of the child `object_name`, as text of any length (a preview's
    /// data URI is longer than any fixed buffer).
    pub fn text_of(self, object_name: &str, property: &str) -> Option<String> {
        let (name, property) = (c_string(object_name), c_string(property));
        // SAFETY: `self.0` is a root `load` took from the engine, which is never freed and
        // whose roots the shim never destroys, so it is live for the whole process; this is
        // the GUI thread. The strings are NUL-terminated and live through the call, `out` has
        // `capacity` bytes.
        copy_text(|out, capacity| unsafe {
            tessera_qt_text_of(self.0, name.as_ptr(), property.as_ptr(), out, capacity)
        })
    }

    /// Sets the property `property` of the child `object_name` (the root itself when it is
    /// named so) from `value`; Qt converts the text to the property's type.
    pub fn set_text(self, object_name: &str, property: &str, value: &str) -> bool {
        let (name, property, value) = (c_string(object_name), c_string(property), c_string(value));
        // SAFETY: the strings live through the call.
        unsafe {
            tessera_qt_set_text(self.0, name.as_ptr(), property.as_ptr(), value.as_ptr()) != 0
        }
    }

    /// Whether the root carries a layer-shell surface.
    pub fn has_layer_shell(self) -> bool {
        // SAFETY: as `invoke_text`.
        unsafe { tessera_qt_has_layer_shell(self.0) != 0 }
    }
}

/// The name of the Qt platform plugin in use.
pub fn platform_name() -> Option<String> {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_platform_name(out, capacity) })
}

/// The desktop entry id advertised to the compositor.
pub fn desktop_file_name() -> Option<String> {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_desktop_file_name(out, capacity) })
}

/// The theme name of the application's window icon.
pub fn window_icon_name() -> Option<String> {
    on_app_thread();
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_window_icon_name(out, capacity) })
}

/// Whether the application's window icon can be resolved to an image.
pub fn window_icon_is_null() -> bool {
    on_app_thread();
    // SAFETY: the application exists on this thread.
    unsafe { tessera_qt_window_icon_is_null() != 0 }
}

/// The version of the Qt library in use (`6.8.1`); needs no application.
pub fn runtime_version() -> Option<String> {
    // SAFETY: `out` has `capacity` bytes.
    copy_text(|out, capacity| unsafe { tessera_qt_runtime_version(out, capacity) })
}

/// Runs `fill`, a shim text call, until its buffer holds the whole text: the call returns the
/// text's length (or -1 when there is none) and copies it only when it fits, so a text of any
/// length, such as a `data:` URL, comes whole and only a missing one is `None`.
fn copy_text(fill: impl Fn(*mut c_char, c_int) -> c_int) -> Option<String> {
    let mut buffer = vec![0 as c_char; 256];
    loop {
        let capacity = c_int::try_from(buffer.len()).unwrap_or(c_int::MAX);
        let length = usize::try_from(fill(buffer.as_mut_ptr(), capacity)).ok()?;
        if length < buffer.len() {
            // SAFETY: the shim wrote the text and its NUL inside the buffer.
            let text = unsafe { std::ffi::CStr::from_ptr(buffer.as_ptr()) };
            return Some(text.to_string_lossy().into_owned());
        }
        buffer = vec![0 as c_char; length + 1];
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[should_panic(expected = "before `app_new` succeeded")]
    fn exec_without_an_application_does_not_reach_qt() {
        super::exec();
    }

    /// `Display` is the id with no translation, so it carries no locale across the provider
    /// boundary; the words come from `text(&Localizer)`.
    #[test]
    fn display_is_the_untranslated_message_id() {
        assert_eq!(
            super::ShimError::WatchRefused.to_string(),
            "error-ui-qt-watch-refused"
        );
        assert_eq!(
            super::ShimError::EngineNotRunning.to_string(),
            tessera_i18n::UI_QT_QML_ENGINE_NOT_RUNNING
        );
    }
}
