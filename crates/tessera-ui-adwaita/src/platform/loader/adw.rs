// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Adw` wrapper: a libadwaita opened by `dlopen`, and the typed calls through it.

mod dialogs;
mod style;
mod toasts;

pub use dialogs::ResponseAppearance;

use std::ffi::c_uint;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gtk4::glib;
use gtk4::glib::translate::{ToGlibPtr, from_glib};
use gtk4::prelude::*;
use libloading::Library;

use super::privilege::verify;
use super::{
    AdwLibrary, LibraryTarget, LoadError, ProcessTrust, TrustError, Verified, VersionError,
    plan_library, system_library_dirs,
};
use crate::error::NativeError;

/// A function of libadwaita that puts a child into a parent, declared
/// `void f (Parent *parent, GtkWidget *child)`.
///
/// The closed set of such calls the widgets make, so each declared signature is
/// checked here once.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AddFunction {
    /// `adw_preferences_page_add (AdwPreferencesPage *, AdwPreferencesGroup *)`.
    PreferencesPageAdd,
    /// `adw_preferences_group_add (AdwPreferencesGroup *, GtkWidget *)`.
    PreferencesGroupAdd,
    /// `adw_action_row_add_suffix (AdwActionRow *, GtkWidget *)`.
    ActionRowAddSuffix,
    /// `adw_action_row_add_prefix (AdwActionRow *, GtkWidget *)`.
    ActionRowAddPrefix,
    /// `adw_entry_row_add_suffix (AdwEntryRow *, GtkWidget *)`.
    EntryRowAddSuffix,
}
impl AddFunction {
    /// The parent's type getter, the child's when the function constrains it,
    /// and the exported symbol.
    pub(super) fn names(self) -> (&'static str, Option<&'static str>, &'static str) {
        match self {
            Self::PreferencesPageAdd => (
                "adw_preferences_page_get_type",
                Some("adw_preferences_group_get_type"),
                "adw_preferences_page_add",
            ),
            Self::PreferencesGroupAdd => (
                "adw_preferences_group_get_type",
                None,
                "adw_preferences_group_add",
            ),
            Self::ActionRowAddSuffix => {
                ("adw_action_row_get_type", None, "adw_action_row_add_suffix")
            }
            Self::ActionRowAddPrefix => {
                ("adw_action_row_get_type", None, "adw_action_row_add_prefix")
            }
            Self::EntryRowAddSuffix => ("adw_entry_row_get_type", None, "adw_entry_row_add_suffix"),
        }
    }
}

pub(super) fn assert_gtk_main_thread() {
    assert!(
        gtk4::is_initialized_main_thread(),
        "Adw::add requires GTK's initialization thread"
    );
}

pub(super) fn assert_widget_type(
    widget: &impl IsA<gtk4::Widget>,
    expected: glib::Type,
    role: &str,
) {
    assert!(
        widget.as_ref().type_().is_a(expected),
        "Adw::add requires {role} to be a {}",
        expected.name()
    );
}

/// The library already loaded under `key`, if any.
fn find_loaded(loaded: &[(String, Arc<Library>)], key: &str) -> Option<Arc<Library>> {
    loaded
        .iter()
        .find(|(known, _)| known == key)
        .map(|(_, library)| Arc::clone(library))
}

/// Maps the verified file through its descriptor; `shown` is the path reports name.
fn load_verified(verified: Verified, shown: &Path) -> Result<Library, LoadError> {
    let through_descriptor = format!("/proc/self/fd/{}", verified.file.as_raw_fd());
    let shown = shown.display().to_string();
    // SAFETY: `verified` passed `verify`: the descriptor is the inode that was judged,
    // and it is mapped through /proc/self/fd, not by a path that could be swapped in
    // after the check.
    let library =
        unsafe { Library::new(&through_descriptor) }.map_err(|error| LoadError::Dlopen {
            path: shown.clone(),
            message: error.to_string().replace(&through_descriptor, &shown),
        })?;
    // Kept open for the life of the mapping, as `verify` documents.
    std::mem::forget(verified.file);
    Ok(library)
}

/// A libadwaita opened by `dlopen`, and the functions the provider calls by
/// name.
///
/// Pattern: Adapter, §4 — the library's exported functions behind
/// [`AdwLibrary`] and the typed calls of the provider.
#[derive(Clone, Debug)]
pub struct Adw {
    library: Arc<Library>,
}

impl Adw {
    /// Opens the library at `path` (a path or a soname), judged with `trust`, the privilege
    /// of the process that the composition root read.
    ///
    /// # Errors
    ///
    /// Why the library is refused, or the dynamic loader cannot open it.
    pub fn open(path: &str, trust: &ProcessTrust<'_>) -> Result<Self, LoadError> {
        Self::open_checked(path, trust, &system_library_dirs())
    }

    /// [`Self::open`] with the system directories given, so a test can stand in for an
    /// elevated process without being one.
    ///
    /// # Errors
    ///
    /// [`LoadError::NotInSystemDirs`] when an elevated process finds no candidate of
    /// the default soname; [`LoadError::Trust`] when a location is refused or a file
    /// cannot be opened; [`LoadError::Dlopen`] when the dynamic loader refuses a file.
    pub fn open_checked(
        path: &str,
        trust: &ProcessTrust<'_>,
        system_dirs: &[PathBuf],
    ) -> Result<Self, LoadError> {
        // Libraries are cached per resolved file and never unloaded: GObject types
        // cannot be unregistered, so a second `dlopen` of the same file would leak
        // one `Library` per call instead of reusing the first.
        static LOADED: Mutex<Vec<(String, Arc<Library>)>> = Mutex::new(Vec::new());
        let mut loaded = LOADED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (key, library) = match plan_library(path, trust.elevated, system_dirs) {
            LibraryTarget::Soname => {
                if let Some(known) = find_loaded(&loaded, path) {
                    return Ok(Self { library: known });
                }
                // SAFETY: `DEFAULT_LIBRARY` is the standard system library without path;
                // the process is not elevated, so `dlopen` searching its usual
                // directories under the caller's own environment crosses no boundary.
                let library = unsafe { Library::new(path) }.map_err(|error| LoadError::Dlopen {
                    path: path.to_owned(),
                    message: error.to_string(),
                })?;
                (path.to_owned(), library)
            }
            LibraryTarget::File(file) => {
                let verified = verify(&file, trust.user, trust.home)?;
                let key = verified.resolved.display().to_string();
                if let Some(known) = find_loaded(&loaded, &key) {
                    return Ok(Self { library: known });
                }
                (key, load_verified(verified, &file)?)
            }
            LibraryTarget::SystemDirs(candidates) => {
                let mut first_error = None;
                let mut found = None;
                for candidate in &candidates {
                    let verified = match verify(candidate, trust.user, trust.home) {
                        Ok(verified) => verified,
                        // Nothing installed under this directory: the next one may hold it.
                        Err(TrustError::Missing { .. }) => continue,
                        Err(error) => {
                            first_error.get_or_insert(LoadError::from(error));
                            continue;
                        }
                    };
                    let key = verified.resolved.display().to_string();
                    if let Some(known) = find_loaded(&loaded, &key) {
                        return Ok(Self { library: known });
                    }
                    match load_verified(verified, candidate) {
                        Ok(library) => {
                            found = Some((key, library));
                            break;
                        }
                        Err(error) => {
                            first_error.get_or_insert(error);
                        }
                    }
                }
                match found {
                    Some(found) => found,
                    None => {
                        return Err(first_error.unwrap_or_else(|| LoadError::NotInSystemDirs {
                            soname: path.to_owned(),
                        }));
                    }
                }
            }
        };
        let library = Arc::new(library);
        loaded.push((key, Arc::clone(&library)));
        Ok(Self { library })
    }

    /// Calls an exported version function, declared `guint name (void)`.
    fn call_uint(&self, name: &'static [u8]) -> Result<u32, VersionError> {
        // SAFETY: callers pass only the three version functions declared
        // `guint adw_get_*_version (void)` in `adw-version.h`.
        unsafe {
            let function = self
                .library
                .get::<unsafe extern "C" fn() -> c_uint>(name)
                .map_err(|error| VersionError(error.to_string()))?;
            Ok(function())
        }
    }

    /// Calls `adw_init`, which loads the Adwaita stylesheet for the display
    /// and registers every libadwaita type, and registers the `GSignalGroup` type
    /// that libadwaita's templates (`AdwEntryRow`) name but nothing registers.
    ///
    /// # Errors
    ///
    /// GTK is not initialized on this thread, or the library lacks the
    /// function.
    pub fn init(&self) -> Result<(), NativeError> {
        if !gtk4::is_initialized_main_thread() {
            return Err(NativeError::GtkNotInitialized);
        }
        // `AdwEntryRow`'s template declares a `GSignalGroup`, a GObject type registered on
        // first use. GTK's builder resolves a type that is not registered yet only through
        // the symbols of the main program; when this code runs in a `dlopen`ed plugin the
        // main program has no GObject, the lookup fails and the template refuses to build
        // (a NULL widget, then a segmentation fault). Registering the type here makes the
        // builder find it by name.
        let _ = glib::SignalGroup::static_type();
        // SAFETY: `adw_init` is `void adw_init (void)` in `adw-main.h`.
        // GTK main-thread initialization is checked above.
        unsafe {
            let function = self
                .library
                .get::<unsafe extern "C" fn()>(b"adw_init")
                .map_err(|_| NativeError::MissingSymbol("adw_init"))?;
            function();
        }
        Ok(())
    }

    /// Puts `child` into `parent` with `function`.
    ///
    /// # Panics
    ///
    /// The library lacks the function or a required type getter; either
    /// widget has the wrong dynamic type; or GTK is not initialized here.
    pub fn add(
        &self,
        function: AddFunction,
        parent: &impl IsA<gtk4::Widget>,
        child: &impl IsA<gtk4::Widget>,
    ) {
        assert_gtk_main_thread();
        let (parent_getter, child_getter, symbol) = function.names();
        let parent_type = self
            .type_from_getter(parent_getter)
            .unwrap_or_else(|| panic!("libadwaita lacks {parent_getter}"));
        assert_widget_type(parent, parent_type, "parent");
        if let Some(getter) = child_getter {
            let child_type = self
                .type_from_getter(getter)
                .unwrap_or_else(|| panic!("libadwaita lacks {getter}"));
            assert_widget_type(child, child_type, "child");
        }
        let parent: *mut gtk4::ffi::GtkWidget = parent.as_ref().to_glib_none().0;
        let child: *mut gtk4::ffi::GtkWidget = child.as_ref().to_glib_none().0;
        // SAFETY: every `AddFunction` is `void f (Parent *, Child *)` in the
        // libadwaita headers. The child is a `GtkWidget *` except for the page
        // (`adw_preferences_page_add`), where it is an `AdwPreferencesGroup *`.
        // Thin object pointers share the C ABI whatever their pointee type, so
        // calling through `fn(*mut GtkWidget, *mut GtkWidget)` is sound provided
        // the instances have the types C expects: GTK's initialization thread
        // and the parent's and (when `child_getter` is `Some`) the child's
        // dynamic GType are checked above. A new variant whose second parameter
        // is not a `GtkWidget *` MUST keep or add its child GType check.
        // `symbol` is the exact exported name, and the borrowed widgets stay
        // alive through the call.
        unsafe {
            let call = self
                .library
                .get::<unsafe extern "C" fn(*mut gtk4::ffi::GtkWidget, *mut gtk4::ffi::GtkWidget)>(
                    symbol.as_bytes(),
                )
                .unwrap_or_else(|error| panic!("{symbol}: {error}"));
            call(parent, child);
        }
    }
}

impl AdwLibrary for Adw {
    fn version(&self) -> Result<(u32, u32, u32), VersionError> {
        Ok((
            self.call_uint(b"adw_get_major_version")?,
            self.call_uint(b"adw_get_minor_version")?,
            self.call_uint(b"adw_get_micro_version")?,
        ))
    }

    fn type_from_getter(&self, getter: &str) -> Option<glib::Type> {
        if !crate::platform::requirements::ADW_CONTRACT
            .types
            .iter()
            .any(|item| item.getter == getter)
        {
            return None;
        }
        // SAFETY: only the exact get_type symbols in the checked contract are
        // callable here; libadwaita declares each as `GType f (void)`.
        let type_: glib::Type = unsafe {
            let function = self
                .library
                .get::<unsafe extern "C" fn() -> glib::ffi::GType>(getter.as_bytes())
                .ok()?;
            from_glib(function())
        };
        type_.is_valid().then_some(type_)
    }

    fn has_symbol(&self, name: &str) -> bool {
        // SAFETY: the symbol is only looked up, never read or called.
        unsafe {
            self.library
                .get::<*const std::ffi::c_void>(name.as_bytes())
                .is_ok()
        }
    }
}
