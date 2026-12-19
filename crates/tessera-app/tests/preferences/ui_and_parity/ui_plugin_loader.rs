// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI plugin loader (`platform::ui_plugin`).
//!
//! The checks that need the real plugin (they build `libtessera_ui_plugin_gtk.so` with a nested
//! `cargo build`) live in `smoke_xfwm4/ui_plugin_loader_live.rs`; this file keeps the pure ones.

#![allow(unused_imports)]

use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;
use tessera_app::platform::UiEnvironment;
use tessera_app::platform::ui_plugin::{
    FileFacts, FileKind, PLUGINS, Privilege, judge, load, loaded, plugin_dir_from, plugin_path,
    register_plugins, verify,
};
use tessera_ui::plugin::redact_home;
use tessera_ui::provider::UiProviderFactory;
use tessera_ui::trust::ProcessTrust;
use tessera_ui::{
    LocationFault, Platform, UiError, UiProbe, UiProviderId, UiRegistry, UiSessionFacts,
    UiUnavailableReason,
};
use tessera_ui_adwaita::AdwProvider;
use tessera_ui_adwaita::platform::loader::{AdwLibrary, LibraryLoader, LoadError};

/// A process that runs as the user that started it, without a privilege boundary.
const PLAIN: Privilege = Privilege {
    at_secure: false,
    uid: 1000,
    euid: 1000,
    suid: 1000,
    gid: 1000,
    egid: 1000,
    sgid: 1000,
    sudo: false,
};

fn mode(path: &Path, bits: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).expect("chmod");
}

/// A directory only its owner can write to, as a package or a careful user leaves it.
fn trusted_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    mode(dir.path(), 0o755);
    dir
}

/// Writes `bytes` as the plugin `gtk` of `dir`, readable by everyone and writable by its
/// owner only, whatever the umask of the machine running the tests.
fn install(dir: &Path, bytes: &[u8]) -> PathBuf {
    let path = plugin_path("gtk", dir);
    std::fs::write(&path, bytes).expect("write");
    mode(&path, 0o755);
    path
}

fn current_user() -> u32 {
    tessera_app::platform::privilege().euid
}

/// The home directory the loader collapses to `~` in a refusal.
fn process_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// A path as the loader shows it in a refusal (`home` collapsed to `~`).
fn report_text(path: &Path, home: Option<&Path>) -> String {
    redact_home(path, home)
}

#[test]
fn the_plugin_directory_prefers_the_environment_then_the_build_then_the_packages() {
    let env = |value: &str| Some(OsString::from(value));
    assert_eq!(
        plugin_dir_from(env("/x"), Some("/b"), &PLAIN),
        PathBuf::from("/x")
    );
    assert_eq!(
        plugin_dir_from(None, Some("/b"), &PLAIN),
        PathBuf::from("/b")
    );
    assert_eq!(
        plugin_dir_from(env(""), Some(""), &PLAIN),
        PathBuf::from("/usr/lib/tessera")
    );
    assert_eq!(
        plugin_dir_from(None, None, &PLAIN),
        PathBuf::from("/usr/lib/tessera")
    );
}

#[test]
fn a_relative_plugin_directory_is_ignored() {
    let env = |value: &str| Some(OsString::from(value));
    // A relative path would dlopen from whatever directory the session started in.
    assert_eq!(
        plugin_dir_from(env("plugins"), Some("/b"), &PLAIN),
        PathBuf::from("/b")
    );
    assert_eq!(
        plugin_dir_from(env("./plugins"), None, &PLAIN),
        PathBuf::from("/usr/lib/tessera")
    );
    assert_eq!(
        plugin_dir_from(None, Some("relative/dir"), &PLAIN),
        PathBuf::from("/usr/lib/tessera")
    );
    assert_eq!(
        plugin_dir_from(env("/x"), Some("rel"), &PLAIN),
        PathBuf::from("/x")
    );
}

/// The environment variable is a developer and test override: a process that crossed a
/// privilege boundary (setuid, file capabilities, `AT_SECURE`) never lets its caller's
/// environment choose the directory it loads code from.
#[test]
fn the_environment_override_is_ignored_across_a_privilege_boundary() {
    let env = Some(OsString::from("/home/mallory/plugins"));
    let secure = Privilege {
        at_secure: true,
        ..PLAIN
    };
    let setuid = Privilege { euid: 0, ..PLAIN };
    let setgid = Privilege { egid: 0, ..PLAIN };
    let saved_suid = Privilege { suid: 0, ..PLAIN };
    let saved_sgid = Privilege { sgid: 0, ..PLAIN };
    let sudo = Privilege {
        sudo: true,
        ..PLAIN
    };
    for privilege in [secure, setuid, setgid, saved_suid, saved_sgid, sudo] {
        assert!(privilege.is_elevated(), "{privilege:?}");
        assert_eq!(
            plugin_dir_from(env.clone(), Some("/b"), &privilege),
            PathBuf::from("/b"),
            "{privilege:?}"
        );
        assert_eq!(
            plugin_dir_from(env.clone(), None, &privilege),
            PathBuf::from("/usr/lib/tessera"),
            "{privilege:?}"
        );
    }
    assert!(!PLAIN.is_elevated());
}

/// The libadwaita loader judges a library with the privilege the composition root read once
/// and handed to the plugin in the session facts; it has no privilege probe of its own.
#[test]
fn the_adwaita_loader_uses_the_shared_privilege_probe() {
    /// The trust each load was given, owned.
    static SEEN: Mutex<Vec<(bool, u32, Option<PathBuf>)>> = Mutex::new(Vec::new());
    /// A loader that records the trust it is given and loads nothing.
    struct Recording;
    impl LibraryLoader for Recording {
        fn load(
            &self,
            path: &str,
            trust: &ProcessTrust<'_>,
        ) -> Result<Box<dyn AdwLibrary>, LoadError> {
            SEEN.lock().expect("lock").push((
                trust.elevated,
                trust.user,
                trust.home.map(Path::to_path_buf),
            ));
            Err(LoadError::Dlopen {
                path: path.to_owned(),
                message: "recorded".to_owned(),
            })
        }
    }
    static ADWAITA: AdwProvider = AdwProvider::with_loader(&Recording);
    let display = |name: &str| (name == "DISPLAY").then(|| ":76".to_owned());

    // Without the root's value the facts fail closed.
    assert_eq!(
        UiEnvironment::read(display).facts(Platform::Linux).trust,
        ProcessTrust::FAIL_CLOSED
    );
    assert_eq!(
        UiSessionFacts::new(Platform::Linux).trust,
        ProcessTrust::FAIL_CLOSED
    );

    let sudo = Privilege {
        sudo: true,
        ..PLAIN
    };
    let home = PathBuf::from("/home/alice");
    let environment = UiEnvironment::read(display).with_privilege(&sudo, Some(home.clone()));
    let facts = environment.facts(Platform::Linux);
    let expected = ProcessTrust {
        elevated: true,
        user: PLAIN.euid,
        home: Some(&home),
    };
    assert_eq!(facts.trust, expected);

    assert!(matches!(ADWAITA.probe(&facts), UiProbe::Unavailable { .. }));
    assert_eq!(
        *SEEN.lock().expect("lock"),
        [(true, PLAIN.euid, Some(home.clone()))]
    );
}

/// The override tests below are only meaningful when this process is not elevated, so a
/// `sudo` or setuid-root run fails here instead of passing the rest for the wrong reason.
#[test]
fn this_test_process_is_not_elevated() {
    let privilege = tessera_app::platform::privilege();
    assert!(
        !privilege.is_elevated(),
        "this test process is elevated ({privilege:?}); run the suite as an ordinary user"
    );
    assert_eq!(privilege.euid, privilege.uid);
    assert_eq!(privilege.egid, privilege.gid);
}

fn facts(kind: FileKind, bits: u32, owner: u32) -> FileFacts {
    FileFacts {
        kind,
        mode: bits,
        owner,
    }
}

#[test]
fn a_file_only_its_owner_or_root_can_write_is_trusted() {
    for (bits, owner) in [(0o755, 1000), (0o644, 0), (0o555, 1000), (0o100_755, 0)] {
        assert_eq!(
            judge(
                &facts(FileKind::Regular, bits, owner),
                FileKind::Regular,
                1000
            ),
            Ok(()),
            "{bits:o} owned by {owner}"
        );
    }
    assert_eq!(
        judge(
            &facts(FileKind::Directory, 0o755, 0),
            FileKind::Directory,
            1000
        ),
        Ok(())
    );
}

#[test]
fn group_or_world_writable_is_refused_even_when_sticky() {
    for bits in [0o775, 0o757, 0o666, 0o1777, 0o620] {
        assert_eq!(
            judge(
                &facts(FileKind::Directory, bits, 1000),
                FileKind::Directory,
                1000
            ),
            Err(LocationFault::WritableByOthers),
            "{bits:o}"
        );
    }
}

/// Simulated owners: `chown` needs root, so the owner is a fact handed to `judge`.
#[test]
fn a_file_owned_by_another_user_is_refused() {
    assert_eq!(
        judge(
            &facts(FileKind::Regular, 0o755, 4242),
            FileKind::Regular,
            1000
        ),
        Err(LocationFault::ForeignOwner)
    );
    // Root owns what packages install; the current user owns what they build.
    assert_eq!(
        judge(&facts(FileKind::Regular, 0o755, 0), FileKind::Regular, 1000),
        Ok(())
    );
    assert_eq!(
        judge(
            &facts(FileKind::Regular, 0o755, 1000),
            FileKind::Regular,
            1000
        ),
        Ok(())
    );
}

#[test]
fn a_directory_where_a_file_belongs_is_refused() {
    assert_eq!(
        judge(
            &facts(FileKind::Directory, 0o755, 1000),
            FileKind::Regular,
            1000
        ),
        Err(LocationFault::WrongKind)
    );
    assert_eq!(
        judge(
            &facts(FileKind::Other, 0o755, 1000),
            FileKind::Regular,
            1000
        ),
        Err(LocationFault::WrongKind)
    );
}

fn unsafe_location(result: Result<impl Sized, UiUnavailableReason>) -> (String, LocationFault) {
    match result {
        Err(UiUnavailableReason::PluginUnsafeLocation { path, fault }) => (path, fault),
        Err(other) => panic!("expected an unsafe location, got {other:?}"),
        Ok(_) => panic!("expected an unsafe location, the path was trusted"),
    }
}

#[test]
fn a_world_writable_plugin_directory_is_refused_before_anything_is_opened() {
    let dir = trusted_dir();
    install(dir.path(), b"not an ELF object");
    mode(dir.path(), 0o777);
    let (path, fault) = unsafe_location(load("gtk", dir.path()));
    assert_eq!(fault, LocationFault::WritableByOthers);
    assert_eq!(path, report_text(dir.path(), process_home().as_deref()));
}

#[test]
fn a_world_writable_plugin_file_is_refused() {
    let dir = trusted_dir();
    let file = install(dir.path(), b"not an ELF object");
    mode(&file, 0o666);
    let (path, fault) = unsafe_location(load("gtk", dir.path()));
    assert_eq!(fault, LocationFault::WritableByOthers);
    assert!(path.ends_with("libtessera_ui_plugin_gtk.so"), "{path}");
}

#[test]
fn a_group_writable_plugin_file_is_refused() {
    let dir = trusted_dir();
    let file = install(dir.path(), b"not an ELF object");
    mode(&file, 0o775);
    assert_eq!(
        unsafe_location(load("gtk", dir.path())).1,
        LocationFault::WritableByOthers
    );
}

/// A plugin that is not ours, as far as a test can say without `chown`: the check is told
/// the user is somebody else.
#[test]
fn a_file_of_another_owner_is_refused_when_the_user_is_somebody_else() {
    assert_ne!(
        current_user(),
        0,
        "needs a non-root user: root owns everything the check accepts, so no owner is foreign"
    );
    let dir = trusted_dir();
    install(dir.path(), b"not an ELF object");
    let (_, fault) = unsafe_location(verify(&plugin_path("gtk", dir.path()), current_user() + 1));
    assert_eq!(fault, LocationFault::ForeignOwner);
}

#[test]
fn a_directory_in_place_of_the_library_is_refused() {
    let dir = trusted_dir();
    let path = plugin_path("gtk", dir.path());
    std::fs::create_dir(&path).expect("mkdir");
    mode(&path, 0o755);
    assert_eq!(
        unsafe_location(load("gtk", dir.path())).1,
        LocationFault::WrongKind
    );
}

/// A symlink is followed on purpose (packages ship `lib.so -> lib.so.1`), and it is the
/// target and its directory that are judged, not the link.
#[test]
fn a_symlink_to_a_trusted_file_in_another_directory_is_accepted_up_to_the_loader() {
    let elsewhere = trusted_dir();
    let target = elsewhere.path().join("real.so");
    std::fs::write(&target, b"not an ELF object").expect("write");
    mode(&target, 0o755);
    let dir = trusted_dir();
    symlink(&target, plugin_path("gtk", dir.path())).expect("symlink");
    let Err(UiUnavailableReason::PluginCannotLoad { error, .. }) = load("gtk", dir.path()) else {
        panic!("a trusted target must reach dlopen, which refuses a text file");
    };
    assert!(!error.contains("/proc/self/fd"), "{error}");
}

#[test]
fn a_symlink_out_of_the_directory_into_a_writable_one_is_refused() {
    let elsewhere = trusted_dir();
    let target = elsewhere.path().join("real.so");
    std::fs::write(&target, b"not an ELF object").expect("write");
    mode(&target, 0o755);
    mode(elsewhere.path(), 0o777);
    let dir = trusted_dir();
    symlink(&target, plugin_path("gtk", dir.path())).expect("symlink");
    let (path, fault) = unsafe_location(load("gtk", dir.path()));
    assert_eq!(fault, LocationFault::WritableByOthers);
    assert_eq!(
        path,
        report_text(
            &std::fs::canonicalize(elsewhere.path()).expect("real"),
            process_home().as_deref()
        )
    );
}

#[test]
fn a_symlink_to_a_writable_file_is_refused() {
    let elsewhere = trusted_dir();
    let target = elsewhere.path().join("real.so");
    std::fs::write(&target, b"not an ELF object").expect("write");
    mode(&target, 0o666);
    let dir = trusted_dir();
    symlink(&target, plugin_path("gtk", dir.path())).expect("symlink");
    let (path, fault) = unsafe_location(load("gtk", dir.path()));
    assert_eq!(fault, LocationFault::WritableByOthers);
    assert_eq!(
        path,
        report_text(
            &std::fs::canonicalize(&target).expect("real"),
            process_home().as_deref()
        )
    );
}

#[test]
fn a_dangling_symlink_is_a_missing_plugin() {
    let dir = trusted_dir();
    symlink("/nonexistent/real.so", plugin_path("gtk", dir.path())).expect("symlink");
    assert!(matches!(
        load("gtk", dir.path()),
        Err(UiUnavailableReason::PluginMissing { .. })
    ));
}

#[test]
fn a_refusal_sanitizes_bidi_and_control_chars_in_path() {
    let dir = trusted_dir();
    let bidi_dir = dir.path().join("sub\u{202E}dir\u{2028}line");
    std::fs::create_dir(&bidi_dir).expect("create_dir");
    install(&bidi_dir, b"not an ELF object");
    mode(&bidi_dir, 0o777);
    let (path, fault) = unsafe_location(load("gtk", &bidi_dir));
    assert_eq!(fault, LocationFault::WritableByOthers);
    assert!(
        path.contains("sub?dir?line"),
        "expected sanitized path, got {path}"
    );
    assert!(!path.contains('\u{202E}'), "{path}");
    assert!(!path.contains('\u{2028}'), "{path}");
}

#[test]
fn a_loader_error_is_bounded_in_the_refusal() {
    // dlopen's message names the path; a path of any length must not make the report grow.
    let dir = trusted_dir();
    let long = dir.path().join("x".repeat(100));
    std::fs::create_dir(&long).expect("mkdir");
    mode(&long, 0o755);
    install(&long, b"not an ELF object");
    let Err(UiUnavailableReason::PluginCannotLoad { error, .. }) = load("gtk", &long) else {
        panic!("a text file must not load");
    };
    assert!(
        error.chars().count() <= tessera_ui::plugin::REPORT_LIMIT + 1,
        "{error}"
    );
}

#[test]
fn a_loader_error_redacts_home_in_dlerror() {
    let home_path = process_home().expect("HOME is set, so there is a home directory to redact");
    let dir = tempfile::Builder::new()
        .prefix("tessera-test-")
        .tempdir_in(&home_path)
        .expect("a directory can be created in HOME");
    mode(dir.path(), 0o755);
    install(dir.path(), b"not an ELF object");
    let Err(UiUnavailableReason::PluginCannotLoad { error, .. }) = load("gtk", dir.path()) else {
        panic!("a text file must not load");
    };
    assert!(
        !error.contains(&home_path.display().to_string()),
        "dlerror contains unredacted home: {error}"
    );
}

#[test]
fn a_plugin_library_is_named_after_its_provider() {
    assert_eq!(
        plugin_path("gtk", Path::new("/usr/lib/tessera")),
        PathBuf::from("/usr/lib/tessera/libtessera_ui_plugin_gtk.so")
    );
}

#[test]
fn a_missing_plugin_is_reported_with_its_path() {
    let dir = tempfile::tempdir().expect("tempdir");
    let Err(UiUnavailableReason::PluginMissing { path }) = load("gtk", dir.path()) else {
        panic!("a directory without the library must say it is missing");
    };
    assert!(path.ends_with("libtessera_ui_plugin_gtk.so"), "{path}");
}

#[test]
fn a_file_that_is_no_library_cannot_load() {
    let dir = trusted_dir();
    install(dir.path(), b"not an ELF object");
    let Err(UiUnavailableReason::PluginCannotLoad { path, error }) = load("gtk", dir.path()) else {
        panic!("a text file must not load");
    };
    assert!(path.ends_with("libtessera_ui_plugin_gtk.so"), "{path}");
    assert!(!error.is_empty());
}

#[test]
fn a_compiled_in_provider_is_never_replaced_by_its_plugin() {
    let dir = tempfile::tempdir().expect("tempdir");
    let registry = UiRegistry::new().register(&tessera_ui_gtk::GtkProvider);
    let registry = register_plugins(registry, dir.path());
    // Every other plugin is not compiled in, so its (absent) plugin is represented by a stand-in.
    assert_eq!(registry.ids(), PLUGINS);
    assert!(loaded().is_empty());
}

#[test]
fn plugins_that_cannot_load_register_providers_that_say_why() {
    let dir = tempfile::tempdir().expect("tempdir");
    let registry = register_plugins(UiRegistry::new(), dir.path());
    assert_eq!(registry.ids(), PLUGINS);
    let facts = UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("GNOME"))
        .with_display(Some(":97"));
    let Err(UiError::NoAvailableProvider { reasons }) = registry.preview(&facts) else {
        panic!("a stand-in must never serve");
    };
    // The baseline plugin is reported as what it is: its path, not installed.
    let gtk = reasons.iter().find(|(id, _)| *id == UiProviderId::GTK);
    let Some((_, UiUnavailableReason::PluginMissing { path })) = gtk else {
        panic!("the GTK stand-in must say the plugin is missing, got {reasons:?}");
    };
    assert!(path.ends_with("libtessera_ui_plugin_gtk.so"), "{path}");
}

/// The Qt plugin is optional: off a Qt desktop its absence is "does not apply here", not an
/// error that every GNOME or XFCE machine would show; on Plasma or LXQt the absent file is
/// reported with its path. (Asked for by name, `TESSERA_UI=qt` reports the path too: the
/// request is read from the environment, which these parallel tests leave alone.)
#[test]
fn a_missing_qt_plugin_is_not_an_error_off_a_qt_desktop() {
    let dir = tempfile::tempdir().expect("tempdir");
    let registry = register_plugins(UiRegistry::new(), dir.path());
    let reason = |desktop: &'static str| {
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some(desktop))
            .with_display(Some(":97"));
        let Err(UiError::NoAvailableProvider { reasons }) = registry.preview(&facts) else {
            panic!("a stand-in must never serve");
        };
        reasons
            .into_iter()
            .find_map(|(id, reason)| (id == UiProviderId::QT).then_some(reason))
            .expect("the Qt stand-in was tried")
    };
    for desktop in ["GNOME", "XFCE", ""] {
        assert_eq!(
            reason(desktop),
            UiUnavailableReason::NotTheDesktopToolkit {
                desktop: desktop.to_owned()
            },
            "{desktop:?}"
        );
    }
    for desktop in ["KDE", "ubuntu:LXQt"] {
        let UiUnavailableReason::PluginMissing { path } = reason(desktop) else {
            panic!("{desktop}: Qt is wanted there, so its absence is reported");
        };
        assert!(path.ends_with("libtessera_ui_plugin_qt.so"), "{path}");
    }
}
