// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI plugin ABI: a UI provider that lives in its own shared library and is loaded
//! while the application runs.
//!
//! A plugin (`libtessera_ui_plugin_<name>.so`) exports **one** C function,
//! [`ENTRY_SYMBOL`], which returns a [`PluginHeader`]. The loader (`tessera-app`,
//! `platform::ui_plugin`) opens the library, calls the function, validates the header and
//! hands the factories it carries to the existing [`UiRegistry`](crate::UiRegistry).
//!
//! # Why not a framework
//!
//! The boundary is Rust to Rust: the factories are `&'static dyn UiProviderFactory` and the
//! application handle holds `Rc<dyn Fn>` closures. That is only sound when binary and plugin
//! come from the same compiler, the same target and the same sources of `tessera-ui` and the
//! workspace crates it builds on, which holds when both come out of one workspace build.
//! The header turns that into a checked compatibility fact for the inputs it covers: the
//! compiler string and the version (`<crate version>+<source fingerprint>`, see `build.rs`)
//! are compared, so a plugin left over from another commit is refused even though the crate
//! version is the same. The fingerprint also covers the build profile and `RUSTFLAGS`, but
//! not the plugin crate's own code or the features of third-party crates; and it is an
//! accident detector, not an authenticity or integrity check; a plugin is trusted code.
//!
//! The check is a compatibility gate, not a pre-load gate: the loader has already mapped the
//! library (its initializers ran) and called the entry function by the time the header can
//! be read, and a refused library stays mapped (a loaded library is never unloaded).
//! Whether the file may be opened at all is decided before that, by the loader's location
//! checks. The
//! first three fields of the header are plain C data (`u32` and two NUL-terminated strings),
//! so a header from any other build can be read and refused **before** a single Rust-ABI field
//! is touched. `abi_stable` was rejected because it would require rewriting
//! `UiProviderFactory`, the runtime duty traits, `PreferencesModel` and every closure as
//! `#[repr(C)]` types for no gain over a same-build guarantee.
//!
//! # Invariants
//!
//! - No crate of the workspace sets a `#[global_allocator]` (`native_dependency_boundary.rs`
//!   proves it): a plugin and the binary each own an allocator, and nothing allocated by one is
//!   freed by the other except through the vtables of the factories, which free with their own.
//! - No panic crosses the boundary: [`entry`] runs under `catch_unwind`.
//! - The loaded library is never unloaded (the loader leaks it): the factories and every
//!   `&'static str` they hand out point into it.
//! - The plugin is its own copy of this crate, so it reads no process global of the binary's.
//!   The language reaches a provider through `UiSessionFacts::locale` when it opens, and after
//!   that through the optional [`LANGUAGE_SYMBOL`] the loader calls on every later switch.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, c_char};
use std::panic::catch_unwind;
use std::ptr;
use std::rc::Rc;
use std::sync::atomic::{AtomicPtr, Ordering};

use tessera_i18n::{CatalogBundle, CatalogError, Localizer};

use crate::ApplicationHandle;
use crate::extension::{IconBundle, IconRegistryError};
use crate::provider::{
    Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts, UiUnavailableReason,
};
use crate::redact::sanitize_chars;
use crate::{SectionDescriptor, SectionRegistryError};
mod validate;
pub use validate::{ValidatedPlugin, check_header};

/// The version of the header layout and of the contract behind it.
pub const ABI_VERSION: u32 = 5;

/// The one function a plugin exports (NUL-terminated, as `libloading` wants it).
pub const ENTRY_SYMBOL: &[u8] = crate::__plugin_entry_name!(__plugin_entry_symbol,);

/// The optional function a plugin exports to be told a runtime language switch
/// (NUL-terminated). A plugin without it keeps the language it opened with; the loader treats
/// its absence as a no-op, so adding it did not change [`ABI_VERSION`].
pub const LANGUAGE_SYMBOL: &[u8] = crate::__plugin_language_name!(__plugin_entry_symbol,);

/// The optional function a plugin exports to be told a runtime colour-scheme change: one `u8`
/// code (see [`crate::color_scheme::SchemeChoice::code`]). A plugin without it keeps the scheme it
/// opened with; the loader treats its absence as a no-op, so adding it did not change [`ABI_VERSION`].
pub const SCHEME_SYMBOL: &[u8] = crate::__plugin_scheme_name!(__plugin_entry_symbol,);

/// The optional function a plugin exports to be told a runtime accent change: one `u32` code (see
/// [`crate::accent::accent_code`]). A plugin without it keeps the accent it opened with; the loader
/// treats its absence as a no-op, so adding it did not change [`ABI_VERSION`].
pub const ACCENT_SYMBOL: &[u8] = crate::__plugin_accent_name!(__plugin_entry_symbol,);

/// The compiler and target this copy of the crate was built with: `release (commit) target`.
pub const RUSTC_VERSION: &str = env!("TESSERA_RUSTC_VERSION");

/// The `tessera-ui` version of this copy of the crate: `<crate version>+<fingerprint>`.
///
/// The crate version is the workspace's and does not change between commits, so the
/// fingerprint (`build.rs`: a hash of the sources whose types cross the boundary and of
/// `Cargo.lock`) is what tells two revisions apart.
pub const TESSERA_UI_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    "+",
    env!("TESSERA_UI_FINGERPRINT")
);

/// The signature of [`ENTRY_SYMBOL`].
pub type EntryFn = extern "C" fn() -> *const PluginHeader;

/// The signature of [`LANGUAGE_SYMBOL`]: the locale tag as UTF-8 bytes, pointer and length.
pub type SetLanguageFn = unsafe extern "C" fn(*const u8, usize);

/// The signature of [`SCHEME_SYMBOL`]: the scheme code, see [`crate::color_scheme::SchemeChoice::code`].
pub type SetSchemeFn = extern "C" fn(u8);

/// The signature of [`ACCENT_SYMBOL`]: the accent code, see [`crate::accent::accent_code`].
pub type SetAccentFn = extern "C" fn(u32);

const fn c_string(text: &'static str) -> &'static CStr {
    match CStr::from_bytes_with_nul(text.as_bytes()) {
        Ok(text) => text,
        Err(_) => panic!("the plugin version strings must be NUL-terminated"),
    }
}

static RUSTC_VERSION_C: &CStr = c_string(concat!(env!("TESSERA_RUSTC_VERSION"), "\0"));
static TESSERA_UI_VERSION_C: &CStr = c_string(concat!(
    env!("CARGO_PKG_VERSION"),
    "+",
    env!("TESSERA_UI_FINGERPRINT"),
    "\0"
));

/// What a plugin tells the binary about itself.
///
/// `#[repr(C)]`; **the first three fields never change** across [`ABI_VERSION`]s, so any
/// header can be validated. The remaining fields are Rust-ABI values (fat pointers) and are
/// read only after [`check_header`] accepted the first three.
#[repr(C)]
pub struct PluginHeader {
    /// Must equal [`ABI_VERSION`].
    pub abi_version: u32,
    /// NUL-terminated [`RUSTC_VERSION`] of the plugin's build.
    pub rustc_version: *const c_char,
    /// NUL-terminated [`TESSERA_UI_VERSION`] of the plugin's build.
    pub tessera_ui_version: *const c_char,
    /// The plugin's provider factories, `factories_len` of them.
    pub factories: *const &'static dyn UiProviderFactory,
    pub factories_len: usize,
    /// Registers the binary's contributed sections in the plugin's own copy of this crate,
    /// whose section registry the binary's registration does not reach.
    pub register_sections: RegisterSectionsFn,
    /// Registers the binary's contributed icons in the plugin's own copy of this crate.
    pub register_icons: RegisterIconsFn,
    /// Registers the binary's extension catalogs in the plugin's own copy of `tessera-i18n`,
    /// so the plugin's localizers resolve the extension's messages.
    pub register_bundles: RegisterBundlesFn,
}

/// The signature of [`PluginHeader::register_sections`]: [`crate::register_sections`] of the
/// plugin's copy of this crate.
pub type RegisterSectionsFn =
    fn(&'static [&'static SectionDescriptor]) -> Result<(), SectionRegistryError>;

/// The signature of [`PluginHeader::register_icons`]: [`crate::extension::register_icons`] of
/// the plugin's copy of this crate.
pub type RegisterIconsFn = fn(IconBundle) -> Result<(), IconRegistryError>;

/// The signature of [`PluginHeader::register_bundles`]: `tessera_i18n::register_bundles` of the
/// plugin's copy of that crate.
pub type RegisterBundlesFn = fn(Vec<CatalogBundle>) -> Result<(), CatalogError>;

/// The header of a plugin built from this copy of the crate, carrying `factories`.
pub fn header(factories: &'static [&'static dyn UiProviderFactory]) -> PluginHeader {
    PluginHeader {
        abi_version: ABI_VERSION,
        rustc_version: RUSTC_VERSION_C.as_ptr(),
        tessera_ui_version: TESSERA_UI_VERSION_C.as_ptr(),
        factories: factories.as_ptr(),
        factories_len: factories.len(),
        register_sections: crate::register_sections,
        register_icons: crate::extension::register_icons,
        register_bundles: tessera_i18n::register_bundles,
    }
}

/// Builds the header once, on the first call, and returns it for ever after.
///
/// What every exported entry function does (see [`export_ui_plugin!`](crate::export_ui_plugin)): `slot` is the
/// plugin's one static, `factories` builds the leaked factory slice. Null when building
/// the header panicked.
pub fn entry(
    slot: &AtomicPtr<PluginHeader>,
    factories: fn() -> &'static [&'static dyn UiProviderFactory],
) -> *const PluginHeader {
    catch_unwind(|| {
        let known = slot.load(Ordering::Acquire);
        if !known.is_null() {
            return known.cast_const();
        }
        let fresh = Box::into_raw(Box::new(header(factories())));
        match slot.compare_exchange(ptr::null_mut(), fresh, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => fresh.cast_const(),
            Err(winner) => {
                // SAFETY: `fresh` came from `Box::into_raw` above and was never shared.
                drop(unsafe { Box::from_raw(fresh) });
                winner.cast_const()
            }
        }
    })
    .unwrap_or(ptr::null())
}

type PluginLanguageListener = Rc<dyn Fn(&Localizer)>;

thread_local! {
    /// Listeners registered by the loaded plugin on the UI main thread.
    static LANGUAGE_LISTENERS: RefCell<Vec<PluginLanguageListener>> =
        const { RefCell::new(Vec::new()) };
}

/// Registers `listener` on the calling thread to run when the host forwards a
/// runtime language switch through [`LANGUAGE_SYMBOL`].
pub fn connect_language_changed(listener: impl Fn(&Localizer) + 'static) {
    LANGUAGE_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push(Rc::new(listener));
    });
}

fn notify_language(tag: &str) -> Localizer {
    let localizer = Localizer::with_locale(tag);
    // Cloned out first: a listener may register another listener.
    let listeners: Vec<PluginLanguageListener> =
        LANGUAGE_LISTENERS.with(|listeners| listeners.borrow().clone());
    for listener in listeners {
        listener(&localizer);
    }
    localizer
}

/// What every exported language function does (see [`export_ui_plugin!`](crate::export_ui_plugin)):
/// tells this copy of the crate's thread-local plugin listeners the [`Localizer`] for `tag`.
/// A null pointer, text that is not UTF-8 and a panic of a listener are swallowed: nothing
/// crosses the boundary.
///
/// # Safety
///
/// `tag` is null or points at `len` bytes that are readable for the call.
pub unsafe fn set_language(tag: *const u8, len: usize) {
    if tag.is_null() {
        return;
    }
    // SAFETY: the caller promises `len` readable bytes at `tag`.
    let bytes = unsafe { std::slice::from_raw_parts(tag, len) };
    let _ = catch_unwind(|| {
        if let Ok(tag) = std::str::from_utf8(bytes) {
            let _ = notify_language(tag);
        }
    });
}

type PluginSchemeListener = Rc<dyn Fn(crate::color_scheme::SchemeChoice)>;

thread_local! {
    /// Listeners registered by the loaded plugin on the UI main thread.
    static SCHEME_LISTENERS: RefCell<Vec<PluginSchemeListener>> =
        const { RefCell::new(Vec::new()) };
}

/// Registers `listener` on the calling thread to run when the host forwards a runtime
/// colour-scheme change through [`SCHEME_SYMBOL`].
pub fn connect_scheme_changed(listener: impl Fn(crate::color_scheme::SchemeChoice) + 'static) {
    SCHEME_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push(Rc::new(listener));
    });
}

/// Runs every colour-scheme listener registered on this thread with `choice`.
///
/// The host calls this after it saves a scheme change, so in-process listeners follow it
/// as the plugins do through [`SCHEME_SYMBOL`].
pub fn notify_scheme(choice: crate::color_scheme::SchemeChoice) {
    // Cloned out first: a listener may register another listener.
    let listeners: Vec<PluginSchemeListener> =
        SCHEME_LISTENERS.with(|listeners| listeners.borrow().clone());
    for listener in listeners {
        listener(choice);
    }
}

/// What every exported scheme function does (see [`export_ui_plugin!`](crate::export_ui_plugin)):
/// tells this copy of the crate's thread-local scheme listeners the choice `code` names.
/// An unknown code and a panic of a listener are swallowed: nothing crosses the boundary.
pub fn set_scheme(code: u8) {
    let _ = catch_unwind(|| {
        if let Some(choice) = crate::color_scheme::SchemeChoice::from_code(code) {
            notify_scheme(choice);
        }
    });
}

type PluginAccentListener = Rc<dyn Fn(Option<[u8; 3]>)>;

thread_local! {
    /// Accent listeners registered by the loaded plugin on the UI main thread.
    static ACCENT_LISTENERS: RefCell<Vec<PluginAccentListener>> =
        const { RefCell::new(Vec::new()) };
}

/// Registers `listener` on the calling thread to run when the host forwards a runtime accent
/// change through [`ACCENT_SYMBOL`]: `None` is the system accent.
pub fn connect_accent_changed(listener: impl Fn(Option<[u8; 3]>) + 'static) {
    ACCENT_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push(Rc::new(listener));
    });
}

/// Puts `accent` in force on this thread ([`crate::accent::user_accent`]) and runs every accent
/// listener with it. The host calls this after it saves an accent change.
pub fn notify_accent(accent: Option<[u8; 3]>) {
    crate::accent::set_user_accent(accent);
    refresh_accent();
}

/// Runs every accent listener with the user accent in force: the accent in force was resolved
/// again (a saved user accent, or a platform change through
/// [`crate::system_appearance`]), so every open surface realizes again.
pub(crate) fn refresh_accent() {
    let accent = crate::accent::user_accent();
    // Cloned out first: a listener may register another listener.
    let listeners: Vec<PluginAccentListener> =
        ACCENT_LISTENERS.with(|listeners| listeners.borrow().clone());
    for listener in listeners {
        listener(accent);
    }
}

/// What every exported accent function does (see [`export_ui_plugin!`](crate::export_ui_plugin)):
/// puts the accent `code` names in force in this copy of the toolkit. An unknown code and a panic
/// of a listener are swallowed: nothing crosses the boundary.
pub fn set_accent(code: u32) {
    let _ = catch_unwind(|| {
        if let Some(accent) = crate::accent::accent_from_code(code) {
            notify_accent(accent);
        }
    });
}

/// Calls `$callback!` (one of this crate's macros) with the name of the entry function as its
/// first token: the one place that name is spelled, so the exported function and
/// [`ENTRY_SYMBOL`] cannot drift apart.
#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_entry_name {
    ($callback:ident, $($args:tt)*) => {
        $crate::$callback! { tessera_ui_plugin, $($args)* }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_entry_symbol {
    ($name:ident,) => {
        concat!(stringify!($name), "\0").as_bytes()
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_language_name {
    ($callback:ident, $($args:tt)*) => {
        $crate::$callback! { tessera_ui_plugin_set_language, $($args)* }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_scheme_name {
    ($callback:ident, $($args:tt)*) => {
        $crate::$callback! { tessera_ui_plugin_set_scheme, $($args)* }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_accent_name {
    ($callback:ident, $($args:tt)*) => {
        $crate::$callback! { tessera_ui_plugin_set_accent, $($args)* }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_entry_fn {
    ($name:ident, $($factory:expr),+ $(,)?) => {
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn $name() -> *const $crate::plugin::PluginHeader {
            static HEADER: ::std::sync::atomic::AtomicPtr<$crate::plugin::PluginHeader> =
                ::std::sync::atomic::AtomicPtr::new(::std::ptr::null_mut());
            $crate::plugin::entry(&HEADER, || {
                ::std::boxed::Box::leak(::std::boxed::Box::new([
                    $(&$factory as &'static dyn $crate::UiProviderFactory),+
                ]))
            })
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_language_fn {
    ($name:ident,) => {
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(tag: *const u8, len: usize) {
            // SAFETY: the contract of `SetLanguageFn`, which the loader keeps.
            unsafe { $crate::plugin::set_language(tag, len) }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_scheme_fn {
    ($name:ident,) => {
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(code: u8) {
            $crate::plugin::set_scheme(code)
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __plugin_accent_fn {
    ($name:ident,) => {
        #[allow(unsafe_code)]
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(code: u32) {
            $crate::plugin::set_accent(code)
        }
    };
}

/// Exports the entry function of a UI plugin, carrying the listed provider factories, and
/// the language function ([`LANGUAGE_SYMBOL`]) through which the binary forwards a runtime
/// language switch to this copy of the toolkit.
///
/// Each argument is a constant expression of a type that implements
/// [`UiProviderFactory`]. The crate
/// that calls it is a `cdylib` and allows `unsafe_code` for the exported symbols only.
#[macro_export]
macro_rules! export_ui_plugin {
    ($($factory:expr),+ $(,)?) => {
        $crate::__plugin_entry_name! { __plugin_entry_fn, $($factory),+ }
        $crate::__plugin_language_name! { __plugin_language_fn, }
        $crate::__plugin_scheme_name! { __plugin_scheme_fn, }
        $crate::__plugin_accent_name! { __plugin_accent_fn, }
    };
}

/// The longest text of a plugin or loader that a refusal carries, in characters.
pub const REPORT_LIMIT: usize = 128;

/// `text` as a refusal may carry it: control characters, Bidi overrides, and line separators
/// become `?` and anything past [`REPORT_LIMIT`] characters is cut with an ellipsis. Refusals end up in
/// `--debug-info` reports that users paste, and the plugin controls what it reports.
#[must_use]
pub fn sanitize_report(text: &str) -> String {
    let head: String = text.chars().take(REPORT_LIMIT).collect();
    let mut clean = sanitize_chars(&head);
    if text.chars().nth(REPORT_LIMIT).is_some() {
        clean.push('…');
    }
    clean
}

pub use crate::redact::{redact_home, redact_home_in_text};

/// A provider whose plugin could not be loaded: it never serves and its probe says why, so
/// the selection reports the refusal in the user's language instead of hiding the provider.
/// A missing iced plugin is silent like the Qt one, except it is never wanted by
/// desktop: only `TESSERA_UI=iced` names it.
///
/// A missing Qt plugin is not an error where Qt was never wanted: a session that is not a Qt
/// desktop and did not ask for Qt (`TESSERA_UI=qt`) says the provider does not apply to that
/// desktop; on Plasma or LXQt, or when asked for by name, the absent file is reported with its
/// path. Any other provider's failure is reported as is. Either way the stand-in reports itself
/// not installed ([`UiProviderFactory::installed`]), so the selection never opens it.
pub struct UnloadedPlugin {
    id: UiProviderId,
    reason: UiUnavailableReason,
}

impl UnloadedPlugin {
    #[must_use]
    pub const fn new(id: UiProviderId, reason: UiUnavailableReason) -> Self {
        Self { id, reason }
    }

    /// The refusal for a session with `facts`, whose `forced` is the provider asked for.
    fn refusal(&self, facts: &UiSessionFacts<'_>) -> UiUnavailableReason {
        let optional_and_absent = (self.id == UiProviderId::QT || self.id == UiProviderId::ICED)
            && matches!(
                self.reason,
                UiUnavailableReason::PluginMissing { .. } | UiUnavailableReason::NotCompiled
            );
        let desktop = facts.desktop.unwrap_or_default();
        let named = facts
            .forced
            .is_some_and(|name| name.eq_ignore_ascii_case(self.id.as_str()));
        let wanted = if self.id == UiProviderId::ICED {
            named
        } else {
            crate::is_qt_desktop(desktop) || named
        };
        if optional_and_absent && !wanted {
            return UiUnavailableReason::NotTheDesktopToolkit {
                desktop: desktop.to_owned(),
            };
        }
        self.reason.clone()
    }
}

impl UiProviderFactory for UnloadedPlugin {
    fn installed(&self) -> bool {
        false
    }
    fn id(&self) -> UiProviderId {
        self.id
    }
    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux, Platform::MacOs, Platform::Windows]
    }
    fn priority(&self) -> u8 {
        0
    }
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        UiProbe::Unavailable {
            reason: self.refusal(facts),
        }
    }
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        Err(self.refusal(facts))
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::*;
    use crate::provider::{Platform, UiProviderId, UiSessionFacts};

    #[test]
    fn unavailable_qt_refusal_respects_requested_and_configured_style() {
        let missing = UiUnavailableReason::PluginMissing {
            path: "/usr/lib/tessera/libtessera_ui_plugin_qt.so".to_owned(),
        };
        let stand_in = UnloadedPlugin::new(UiProviderId::QT, missing.clone());
        let gnome = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("GNOME"))
            .with_display(Some(":97"));
        // Off a Qt desktop with no request or config, reports NotTheDesktopToolkit:
        assert_eq!(
            stand_in.refusal(&gnome),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: "GNOME".to_owned(),
            }
        );
        // When requested by name, reports PluginMissing:
        assert_eq!(stand_in.refusal(&gnome.with_forced(Some("qt"))), missing);
        // On a Qt desktop, reports PluginMissing:
        let plasma = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("KDE"))
            .with_display(Some(":97"));
        assert_eq!(stand_in.refusal(&plasma), missing);
        // Another provider's missing plugin is always reported as is:
        let gtk = UnloadedPlugin::new(UiProviderId::GTK, missing.clone());
        assert_eq!(gtk.refusal(&gnome), missing);
    }
    #[test]
    fn unavailable_iced_refusal_is_silent_unless_named() {
        let missing = UiUnavailableReason::PluginMissing {
            path: "/usr/lib/tessera/libtessera_ui_plugin_iced.so".to_owned(),
        };
        let stand_in = UnloadedPlugin::new(UiProviderId::ICED, missing.clone());
        let gnome = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("GNOME"))
            .with_display(Some(":97"));
        assert_eq!(
            stand_in.refusal(&gnome),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: "GNOME".to_owned(),
            }
        );
        let plasma = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("KDE"))
            .with_display(Some(":97"));
        assert_eq!(
            stand_in.refusal(&plasma),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: "KDE".to_owned(),
            }
        );
        assert_eq!(stand_in.refusal(&gnome.with_forced(Some("iced"))), missing);
    }

    #[test]
    fn not_compiled_iced_refusal_is_silent_unless_named() {
        let stand_in = UnloadedPlugin::new(UiProviderId::ICED, UiUnavailableReason::NotCompiled);
        let macos = UiSessionFacts::new(Platform::MacOs);
        assert_eq!(
            stand_in.refusal(&macos),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: String::new(),
            }
        );
        assert_eq!(
            stand_in.refusal(&macos.with_forced(Some("iced"))),
            UiUnavailableReason::NotCompiled
        );
    }
}

#[cfg(test)]
mod report_tests {
    use super::{REPORT_LIMIT, sanitize_report};

    #[test]
    fn report_is_limited_to_the_declared_length_plus_ellipsis() {
        let text = "x".repeat(REPORT_LIMIT + 1);
        let mut expected = "x".repeat(REPORT_LIMIT);
        expected.push('…');

        assert_eq!(sanitize_report(&text), expected);
    }
}

#[cfg(test)]
mod redact_home_tests {
    use super::*;
    use std::path::{MAIN_SEPARATOR, Path};

    #[test]
    fn path_and_text_redaction_use_the_host_separator() {
        let home = std::env::temp_dir().join("ana");
        let rest = Path::new("AppData").join("x.yml");
        let path = home.join(&rest);
        let expected = format!("~{MAIN_SEPARATOR}{}", rest.display());
        assert_eq!(redact_home(&path, Some(&home)), expected);
        assert_eq!(
            redact_home_in_text(&path.display().to_string(), Some(&home)),
            expected
        );
    }
}
#[cfg(test)]
mod language_tests {
    use super::*;

    #[test]
    fn plugin_listeners_receive_normalized_localizers_per_thread() {
        let heard: Rc<RefCell<Vec<&'static str>>> = Rc::default();
        {
            let heard = Rc::clone(&heard);
            connect_language_changed(move |localizer| {
                heard.borrow_mut().push(localizer.locale());
            });
        }

        let portuguese = notify_language("pt_BR.UTF-8");
        let english = notify_language("xx");
        assert_eq!(portuguese.locale(), "pt-BR");
        assert_eq!(english.locale(), "en");
        assert_ne!(
            portuguese.text("ui-preferences-title"),
            english.text("ui-preferences-title")
        );

        // SAFETY: null pointer and single-byte non-UTF-8 buffer match `set_language`'s contract.
        unsafe {
            set_language(ptr::null(), 4);
            set_language([0xff_u8].as_ptr(), 1);
            set_language(b"pt".as_ptr(), 2);
        }

        assert_eq!(*heard.borrow(), ["pt-BR", "en", "pt-BR"]);
    }
}

#[cfg(test)]
mod scheme_tests {
    use super::*;
    use crate::color_scheme::SchemeChoice;

    #[test]
    fn plugin_listeners_follow_each_published_scheme() {
        let heard: Rc<RefCell<Vec<SchemeChoice>>> = Rc::default();
        {
            let heard = Rc::clone(&heard);
            connect_scheme_changed(move |choice| heard.borrow_mut().push(choice));
        }

        notify_scheme(SchemeChoice::Dark);
        set_scheme(SchemeChoice::Light.code());
        set_scheme(9);

        assert_eq!(*heard.borrow(), [SchemeChoice::Dark, SchemeChoice::Light]);
    }
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn listeners_and_the_painted_accent_follow_each_published_accent() {
        let heard: Rc<RefCell<Vec<Option<[u8; 3]>>>> = Rc::default();
        {
            let heard = Rc::clone(&heard);
            connect_accent_changed(move |accent| heard.borrow_mut().push(accent));
        }
        notify_accent(Some([1, 2, 3]));
        assert_eq!(crate::accent::user_accent(), Some([1, 2, 3]));
        set_accent(crate::accent::accent_code(None));
        set_accent(0xdead_beef);
        assert_eq!(crate::accent::user_accent(), None);
        assert_eq!(*heard.borrow(), [Some([1, 2, 3]), None]);
    }
}
