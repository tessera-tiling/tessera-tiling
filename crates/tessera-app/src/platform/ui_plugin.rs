// SPDX-License-Identifier: GPL-3.0-or-later
//! Loading UI providers at run time from plugin libraries.
//!
//! The ABI itself (header, check, exported entry) is `tessera_ui::plugin`; this module is the
//! one place that opens a library: [`load`] finds `libtessera_ui_plugin_<name>.so` in
//! [`plugin_dir`], calls its entry function, validates the header and hands the factories to
//! the registry. It is the only module of this crate with `unsafe` code.
//!
//! Every library is leaked: GObject types cannot be unregistered, and the factories and the
//! `&'static str`s they hand out point into the library, so it must outlive the process.
//!
//! # Trust
//!
//! A plugin is native code that runs with the user's rights the moment it is mapped (its
//! initializers run before the header can be read), so *where* it is read from is decided
//! first:
//!
//! - `TESSERA_UI_PLUGIN_DIR` is a developer and test override. A process that crossed a
//!   privilege boundary ([`Privilege::is_elevated`]: `AT_SECURE`, a saved id that differs
//!   from the effective one, a saved id the kernel did not report, or a `sudo`/`doas`/`pkexec`
//!   session) ignores it, like the dynamic loader ignores `LD_PRELOAD` there.
//! - The file and every directory it is reached through (the one holding the link and the one
//!   holding the target) must not be writable by group or others, and must belong to root or
//!   to the user running Tessera ([`judge`]); the file must be a regular file. Symlinks are
//!   followed on purpose (packages ship `lib.so -> lib.so.1`) and the *resolved* file and
//!   directory are what is judged.
//! - The file is opened once, judged through that descriptor (`fstat`), and the loader is
//!   handed `/proc/self/fd/<n>`, so the inode that was checked is the inode that is mapped:
//!   renaming another file over the path afterwards changes nothing. Residual, stated plainly:
//!   a writer of the file or of its directory is excluded by the checks above, not by the
//!   descriptor; ancestors above those directories are not judged (a sticky `/tmp` is fine, a
//!   writable `$HOME` is the user's own); and without `/proc` the load fails closed. The
//!   descriptor stays open for the life of the mapping (glibc names the mapping
//!   `/proc/self/fd/<n>` and answers a later `dlopen` of the same name with it, so the number
//!   must not be reused), and a `$ORIGIN` in a plugin's `RUNPATH` would expand to that name:
//!   plugins must not use one (the real plugin has none).

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs::File;
use std::mem::ManuallyDrop;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use libloading::Library;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::plugin::{
    ACCENT_SYMBOL, ENTRY_SYMBOL, EntryFn, LANGUAGE_SYMBOL, SCHEME_SYMBOL, SetAccentFn,
    SetLanguageFn, SetSchemeFn, UnloadedPlugin, ValidatedPlugin, sanitize_report,
};
use tessera_ui::{UiProviderFactory, UiProviderId, UiRegistry, UiUnavailableReason};

/// The environment variable that points the loader at a plugin directory: a developer and
/// test override, ignored when the process runs with elevated privileges.
pub const PLUGIN_DIR_VARIABLE: &str = "TESSERA_UI_PLUGIN_DIR";

/// The directory packages install the plugins to when neither the environment nor the build
/// says otherwise.
const DEFAULT_PLUGIN_DIR: &str = "/usr/lib/tessera";

/// The plugins a build may load: `gtk` carries the `gtk` and `adwaita`
/// factories, `qt` the `qt` one, `iced` the `iced` one.
pub const PLUGINS: &[UiProviderId] = &[UiProviderId::GTK, UiProviderId::QT, UiProviderId::ICED];

pub use super::trust::Privilege;

/// Where plugins are looked for: `TESSERA_UI_PLUGIN_DIR` (unless the process is elevated),
/// else the directory fixed when this binary was built, else `/usr/lib/tessera`.
pub fn plugin_dir() -> PathBuf {
    plugin_dir_from(
        std::env::var_os(PLUGIN_DIR_VARIABLE),
        option_env!("TESSERA_UI_PLUGIN_DIR"),
        &super::privilege(),
    )
}

/// [`plugin_dir`] with its sources given; an empty or relative value is unset (a relative
/// path would be opened from whatever directory the session started in, before any header
/// check), and the environment is unset for an elevated `privilege`.
pub fn plugin_dir_from(
    environment: Option<OsString>,
    build: Option<&str>,
    privilege: &Privilege,
) -> PathBuf {
    let absolute = |path: &PathBuf| path.is_absolute();
    let environment = environment.filter(|_| !privilege.is_elevated());
    environment
        .map(PathBuf::from)
        .filter(absolute)
        .or_else(|| build.map(PathBuf::from).filter(absolute))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_PLUGIN_DIR))
}

/// The library file of the plugin `name` inside `dir`.
pub fn plugin_path(name: &str, dir: &Path) -> PathBuf {
    dir.join(format!("libtessera_ui_plugin_{name}.so"))
}

pub use super::trust::{FileFacts, FileKind, Verified, judge};

/// `path` as a loader refusal shows it: the home directory collapsed to `~`.
pub fn shown(path: &Path) -> String {
    super::trust::report_path(path, super::home_for_reports().as_deref())
}

/// Resolves `path` (symlinks followed), opens the file once and refuses it, or a directory it
/// is reached through, that `user` cannot trust ([`judge`]). Nothing is mapped.
///
/// # Errors
///
/// [`UiUnavailableReason::PluginMissing`] when nothing is there (a dangling link included),
/// [`UiUnavailableReason::PluginUnsafeLocation`] naming the offending object,
/// [`UiUnavailableReason::PluginCannotLoad`] when the file system refuses to open it.
pub fn verify(path: &Path, user: u32) -> Result<Verified, UiUnavailableReason> {
    super::trust::verify(path, user, super::home_for_reports().as_deref()).map_err(trust_failure)
}

fn trust_failure(error: super::trust::TrustError) -> UiUnavailableReason {
    use super::trust::TrustError;
    match error {
        TrustError::Missing { path, .. } => UiUnavailableReason::PluginMissing { path },
        TrustError::Unsafe { path, fault } => {
            UiUnavailableReason::PluginUnsafeLocation { path, fault }
        }
        TrustError::CannotOpen { path, error } => {
            UiUnavailableReason::PluginCannotLoad { path, error }
        }
    }
}

/// A plugin this process loaded, for `tessera --debug-info`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedPlugin {
    pub path: PathBuf,
    /// The provider names the plugin carries, in the order it lists them.
    pub providers: Vec<UiProviderId>,
}

struct Entry {
    path: PathBuf,
    plugin: ValidatedPlugin,
    /// The plugin's language function; `None` for a plugin that does not export one, which
    /// keeps the language it opened with.
    set_language: Option<SetLanguageFn>,
    /// The plugin's colour-scheme function; `None` for a plugin that does not export one.
    set_scheme: Option<SetSchemeFn>,
    /// The plugin's accent function; `None` for a plugin that does not export one.
    set_accent: Option<SetAccentFn>,
}

thread_local! {
    // Per thread, like the language listeners the loader registers: both belong to the
    // GTK main thread. A second thread that loads the same file only bumps the loader's
    // reference count of the one mapping.
    static LOADED: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Owns the mapping and its verified descriptor for the same process lifetime.
struct MappedLibrary {
    library: Library,
    _file: File,
}

/// Loads the plugin `name` from `dir`, or returns the factories of the copy already loaded
/// from the same file.
///
/// The plugin is told the language it opens with by `UiSessionFacts::locale`, and every later
/// switch by [`broadcast_language`] when it exports [`LANGUAGE_SYMBOL`].
///
/// # Errors
///
/// [`UiUnavailableReason::PluginMissing`] when the file does not exist,
/// [`UiUnavailableReason::PluginUnsafeLocation`] when the file or its directory is not
/// trusted ([`verify`]: nothing was opened as code),
/// [`UiUnavailableReason::PluginCannotLoad`] when the loader or the entry symbol refuses
/// it, [`UiUnavailableReason::PluginMismatch`] when its header is from another build.
pub fn load(
    name: &str,
    dir: &Path,
) -> Result<&'static [&'static dyn UiProviderFactory], UiUnavailableReason> {
    let path = plugin_path(name, dir);
    if let Some(known) = LOADED.with(|loaded| {
        loaded
            .borrow()
            .iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.plugin)
    }) {
        return Ok(known.factories());
    }
    let shown = shown(&path);
    let verified = verify(&path, super::privilege().euid)?;

    // The loader gets the descriptor the checks were made on, not the path they were made
    // for: `dlopen` takes a path only, and `/proc/self/fd/<n>` names that very inode.
    let through_descriptor = format!("/proc/self/fd/{}", verified.file.as_raw_fd());
    let cannot_load = |error: String| {
        let home = crate::platform::dirs().ok().map(|dirs| dirs.home.as_path());
        let error_without_fd = error.replace(&through_descriptor, &shown);
        let error_redacted = tessera_ui::plugin::redact_home_in_text(&error_without_fd, home);
        UiUnavailableReason::PluginCannotLoad {
            path: shown.clone(),
            error: sanitize_report(&error_redacted),
        }
    };

    // SAFETY: the file is the plugin the packages install in the directory the user (or the
    // build) names, and it passed `verify`: only root or the user can write it or its
    // directory. Its initializers may run arbitrary native code, exactly like any other
    // library the process links. The library is leaked below and never unloaded.
    let library = unsafe { Library::new(&through_descriptor) }
        .map_err(|error| cannot_load(error.to_string()))?;
    // The dynamic loader names the mapping `/proc/self/fd/<n>` and matches later `dlopen`s
    // by that name before it looks at inodes: closing the descriptor would let the next file
    // that gets the same number be answered with this library. The mapping is never
    // unloaded, so its descriptor is never closed.
    let mapped = ManuallyDrop::new(MappedLibrary {
        library,
        _file: verified.file,
    });
    // SAFETY: `EntryFn` is the signature `export_ui_plugin!` gives the symbol; a library
    // that exports the name with another signature is a plugin of another ABI, which the
    // header check cannot reach: the symbol name carries the ABI version for that.
    let entry: EntryFn = *unsafe { mapped.library.get::<EntryFn>(ENTRY_SYMBOL) }
        .map_err(|error| cannot_load(error.to_string()))?;
    // SAFETY: the pointer comes from the entry function of a library that is never unloaded;
    // `validate` reads the C-stable fields first and refuses anything it cannot trust.
    let plugin = unsafe { ValidatedPlugin::validate(entry(), &shown) }?;
    // The plugin's windows read its own copies of the section, icon and catalog registries, so
    // it learns the contributed sections, icons and messages before any of its factories opens.
    // `AlreadyRegistered` is a load of this mapping on another thread, which filled them.
    match plugin.register_sections(tessera_ui::registered_sections()) {
        Ok(()) | Err(tessera_ui::SectionRegistryError::AlreadyRegistered) => {}
        Err(error) => return Err(cannot_load(error.to_string())),
    }
    let (Ok(()) | Err(tessera_ui::extension::IconRegistryError::AlreadyRegistered)) =
        plugin.register_icons(tessera_ui::extension::registered_icons());
    match plugin.register_bundles(tessera_i18n::registered_bundles().to_vec()) {
        Ok(()) | Err(tessera_i18n::CatalogError::AlreadyRegistered) => {}
        Err(error) => return Err(cannot_load(format!("{error:?}"))),
    }
    let set_language = language_function(&mapped.library);
    let set_scheme = scheme_function(&mapped.library);
    let set_accent = accent_function(&mapped.library);
    if let Some(set_accent) = set_accent {
        // A plugin opens with the accent already in force.
        set_accent(tessera_ui::accent::accent_code(
            tessera_ui::accent::user_accent(),
        ));
    }

    LOADED.with(|loaded| {
        loaded.borrow_mut().push(Entry {
            path,
            plugin,
            set_language,
            set_scheme,
            set_accent,
        });
    });
    Ok(plugin.factories())
}

/// The language function `library` exports, if it exports one.
fn language_function(library: &Library) -> Option<SetLanguageFn> {
    // SAFETY: `SetLanguageFn` is the signature `export_ui_plugin!` gives the symbol, under the
    // same ABI-version name rule as `EntryFn`. The library is never unloaded, so the pointer
    // outlives the process. A plugin that has no such symbol keeps its opening language.
    unsafe { library.get::<SetLanguageFn>(LANGUAGE_SYMBOL) }
        .ok()
        .map(|symbol| *symbol)
}

/// The colour-scheme function `library` exports, if it exports one.
fn scheme_function(library: &Library) -> Option<SetSchemeFn> {
    // SAFETY: `SetSchemeFn` is the signature `export_ui_plugin!` gives the symbol, under the
    // same ABI-version name rule as `EntryFn`. The library is never unloaded. A plugin without
    // the symbol keeps the scheme it opened with.
    unsafe { library.get::<SetSchemeFn>(SCHEME_SYMBOL) }
        .ok()
        .map(|symbol| *symbol)
}

/// The accent function `library` exports, if it exports one.
fn accent_function(library: &Library) -> Option<SetAccentFn> {
    // SAFETY: `SetAccentFn` is the signature `export_ui_plugin!` gives the symbol, under the
    // same ABI-version name rule as `EntryFn`. The library is never unloaded. A plugin without
    // the symbol keeps the accent it opened with.
    unsafe { library.get::<SetAccentFn>(ACCENT_SYMBOL) }
        .ok()
        .map(|symbol| *symbol)
}

/// Tells every plugin this thread loaded the accent now in force (`None`: the system accent).
///
/// The same thread rule as [`broadcast_language`]. A plugin without an accent function is skipped.
pub fn broadcast_accent(accent: Option<[u8; 3]>) {
    let functions: Vec<SetAccentFn> = LOADED.with(|loaded| {
        loaded
            .borrow()
            .iter()
            .filter_map(|entry| entry.set_accent)
            .collect()
    });
    for set_accent in functions {
        set_accent(tessera_ui::accent::accent_code(accent));
    }
}

/// Tells every plugin this thread loaded that the language in force is now `tag`.
///
/// Runs on the thread that loaded them: their language listeners (the Qt window rebuild) are
/// thread-local to it. A plugin without a language function is skipped.
pub fn broadcast_language(tag: &str) {
    // Collected first: a plugin's listener runs arbitrary code while the list is not borrowed.
    let functions: Vec<SetLanguageFn> = LOADED.with(|loaded| {
        loaded
            .borrow()
            .iter()
            .filter_map(|entry| entry.set_language)
            .collect()
    });
    for set_language in functions {
        // SAFETY: `set_language` is a plugin's exported language function, which reads
        // `tag.len()` bytes at `tag.as_ptr()` for the duration of the call only.
        unsafe { set_language(tag.as_ptr(), tag.len()) };
    }
}

/// Tells every plugin this thread loaded that the colour scheme is now `choice`.
///
/// The same thread rule as [`broadcast_language`]. A plugin without a scheme function is skipped.
pub fn broadcast_scheme(choice: SchemeChoice) {
    let functions: Vec<SetSchemeFn> = LOADED.with(|loaded| {
        loaded
            .borrow()
            .iter()
            .filter_map(|entry| entry.set_scheme)
            .collect()
    });
    for set_scheme in functions {
        set_scheme(choice.code());
    }
}

/// The plugins this thread loaded, with the provider names each carries.
pub fn loaded() -> Vec<LoadedPlugin> {
    LOADED.with(|loaded| {
        loaded
            .borrow()
            .iter()
            .map(|entry| LoadedPlugin {
                path: entry.path.clone(),
                providers: entry
                    .plugin
                    .factories()
                    .iter()
                    .map(|factory| factory.id())
                    .collect(),
            })
            .collect()
    })
}

thread_local! {
    static REFUSED: RefCell<Vec<(UiProviderId, &'static UnloadedPlugin)>> =
        const { RefCell::new(Vec::new()) };
}

/// The stand-in that reports why `name`'s plugin did not load, created once per name.
fn refused(name: UiProviderId, reason: UiUnavailableReason) -> &'static UnloadedPlugin {
    REFUSED.with(|refused| {
        let mut refused = refused.borrow_mut();
        if let Some((_, known)) = refused.iter().find(|(id, _)| *id == name) {
            return *known;
        }
        // Leaked once per name: the registry holds `'static` factories.
        let stand_in: &'static UnloadedPlugin =
            Box::leak(Box::new(UnloadedPlugin::new(name, reason)));
        refused.push((name, stand_in));
        stand_in
    })
}

/// Registers what the plugins of [`PLUGINS`] provide.
///
/// A plugin whose name the registry already holds (the provider is compiled in) is not
/// opened: a second copy of the toolkit in the process would register its GObject types
/// twice. A plugin that cannot be loaded registers a stand-in that reports why.
pub fn register_plugins(registry: UiRegistry, dir: &Path) -> UiRegistry {
    PLUGINS.iter().fold(registry, |registry, &name| {
        if registry.ids().contains(&name) {
            return registry;
        }
        match load(name.as_str(), dir) {
            Ok(factories) => factories
                .iter()
                .fold(registry, |registry, factory| registry.register(*factory)),
            Err(reason) => registry.register(refused(name, reason)),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use tessera_ui::plugin::header;

    thread_local! {
        static TOLD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// A plugin's language function that records what it is told.
    unsafe extern "C" fn record(tag: *const u8, len: usize) {
        // SAFETY: `broadcast_language` passes the bytes of a live `&str`.
        let tag = unsafe { std::slice::from_raw_parts(tag, len) };
        let tag = String::from_utf8(tag.to_vec()).expect("a locale tag is UTF-8");
        TOLD.with(|told| told.borrow_mut().push(tag));
    }

    /// A plugin of this build with no providers, stored as the loader stores a loaded one.
    fn stored(file: &str, set_language: Option<SetLanguageFn>) {
        // Leaked like the loader's own headers: a `ValidatedPlugin` holds a `'static` one.
        let header: &'static _ = Box::leak(Box::new(header(&[])));
        // SAFETY: the header comes from this build's own `header`.
        let plugin = unsafe { ValidatedPlugin::validate(header, "in-process") }
            .unwrap_or_else(|_| panic!("a header of this build validates"));
        LOADED.with(|loaded| {
            loaded.borrow_mut().push(Entry {
                path: PathBuf::from(file),
                plugin,
                set_language,
                set_scheme: None,
                set_accent: None,
            });
        });
    }

    #[test]
    fn a_library_without_the_language_symbol_has_no_language_function() {
        let this: Library = libloading::os::unix::Library::this().into();
        assert!(language_function(&this).is_none());
    }

    #[test]
    fn ui_plugin_broadcast_reaches_the_plugins_that_export_the_function() {
        stored("without.so", None);
        stored("with.so", Some(record));
        stored("another.so", Some(record));

        broadcast_language("pt-BR");
        broadcast_language("en");

        assert_eq!(
            TOLD.with(|told| told.borrow().clone()),
            ["pt-BR", "pt-BR", "en", "en"],
            "each plugin with the function is told every switch; the one without is skipped"
        );
        assert_eq!(loaded().len(), 3, "the plugin without it stays loaded");
    }
}
