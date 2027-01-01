// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds the QML module and the cxx-qt bridge. Qt exists only on Linux: for any other target
//! the crate is empty and this script does nothing. A build script's `cfg` describes the
//! host, so the target is read from `CARGO_CFG_TARGET_OS` (a Windows or macOS cross-lint from
//! a Linux host must not look for Qt).

#[cfg(all(target_os = "linux", not(test)))]
fn qt_available() -> bool {
    if let Ok(qmake) = std::env::var("QMAKE")
        && std::process::Command::new(&qmake)
            .arg("-query")
            .output()
            .is_ok_and(|out| out.status.success())
    {
        return true;
    }
    for cmd in ["qmake6", "qmake"] {
        if let Ok(output) = std::process::Command::new(cmd).arg("-query").output()
            && output.status.success()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("QT_VERSION:6.") || stdout.contains("version: 6.") {
                return true;
            }
        }
    }
    if let Ok(status) = std::process::Command::new("pkg-config")
        .args(["--exists", "Qt6Core", "Qt6Gui", "Qt6Quick"])
        .status()
        && status.success()
    {
        return true;
    }
    false
}

/// Whether `TESSERA_REQUIRE_TOOLS` (a comma-separated list, or `all`) names Qt. CI sets it so a
/// missing Qt prerequisite fails the build instead of producing a stub crate whose tests
/// silently pass (CONVENTIONS.md: a skipped test is never a pass).
#[cfg(all(target_os = "linux", not(test)))]
fn qt_required() -> bool {
    std::env::var("TESSERA_REQUIRE_TOOLS").is_ok_and(|tools| {
        tools
            .split(',')
            .map(str::trim)
            .any(|t| t == "qt" || t == "all")
    })
}

/// Ends the build when Qt is required, otherwise warns and lets the caller emit the stub crate.
#[cfg(all(target_os = "linux", not(test)))]
fn stub_or_fail(reason: &str) {
    if qt_required() {
        panic!(
            "{reason}; TESSERA_REQUIRE_TOOLS requires qt, so the empty tessera-ui-qt stub is refused"
        );
    }
    println!("cargo:warning={reason}. Producing empty tessera-ui-qt stub crate.");
}

/// Builds the ordered list of candidate directories for KF6 KI18n headers.
///
/// KF6 6.32 split `KLocalizedQmlContext` into `KI18nQml/` while keeping `KLocalizedString` and
/// sibling headers in `KI18n/`, so each root probes both subdirectories.
#[cfg(target_os = "linux")]
fn ki18n_candidates_from(
    kf6_include_dir: Option<&std::path::Path>,
    qt_install_prefix: Option<&std::path::Path>,
) -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;

    let mut candidates = Vec::new();
    if let Some(dir) = kf6_include_dir {
        candidates.push(dir.join("KI18nQml"));
        candidates.push(dir.join("KI18n"));
        candidates.push(dir.to_path_buf());
    }
    if let Some(prefix) = qt_install_prefix {
        let kf6 = prefix.join("include/KF6");
        candidates.push(kf6.join("KI18nQml"));
        candidates.push(kf6.join("KI18n"));
    }
    for root in ["/usr/include/KF6", "/usr/local/include/KF6"] {
        let kf6 = PathBuf::from(root);
        candidates.push(kf6.join("KI18nQml"));
        candidates.push(kf6.join("KI18n"));
    }
    candidates
}

/// Directories that may hold the KF6 KI18n headers, in probe order.
#[cfg(all(target_os = "linux", not(test)))]
fn ki18n_candidates() -> Vec<std::path::PathBuf> {
    let kf6_include_dir = std::env::var_os("KF6_INCLUDE_DIR").map(std::path::PathBuf::from);
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake6".to_owned());
    let qt_install_prefix = std::process::Command::new(qmake)
        .args(["-query", "QT_INSTALL_PREFIX"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()));
    ki18n_candidates_from(kf6_include_dir.as_deref(), qt_install_prefix.as_deref())
}

#[cfg(target_os = "linux")]
struct Ki18nProbe {
    include_dirs: Option<Vec<std::path::PathBuf>>,
    rerun_paths: Vec<std::path::PathBuf>,
}

#[cfg(target_os = "linux")]
fn push_unique(paths: &mut Vec<std::path::PathBuf>, path: std::path::PathBuf) {
    if !paths.contains(&path) {
        paths.push(path);
    }
}

#[cfg(target_os = "linux")]
fn is_safe_rerun_dir(dir: &std::path::Path) -> bool {
    !matches!(
        dir.to_str(),
        Some("/" | "/usr" | "/usr/include" | "/usr/local" | "/usr/local/include")
    )
}

/// Resolves the KF6 KI18n include directories from candidate paths without emitting cargo output.
///
/// Registers only existing header files or specific existing leaf directories so missing paths or
/// system include roots (`/usr/include`) never trigger repeated rebuilds.
#[cfg(target_os = "linux")]
fn resolve_ki18n_dirs(candidates: &[std::path::PathBuf]) -> Ki18nProbe {
    let mut rerun_paths = Vec::new();

    let Some(matched_dir) = candidates
        .iter()
        .find(|dir| dir.join("KLocalizedQmlContext").is_file())
    else {
        for dir in candidates {
            if dir.exists() && is_safe_rerun_dir(dir) {
                push_unique(&mut rerun_paths, dir.clone());
            }
        }
        return Ki18nProbe {
            include_dirs: None,
            rerun_paths,
        };
    };

    let mut include_dirs = vec![matched_dir.clone()];
    push_unique(&mut rerun_paths, matched_dir.join("KLocalizedQmlContext"));

    if matched_dir.file_name() == Some(std::ffi::OsStr::new("KI18nQml"))
        && let Some(sibling) = matched_dir.parent().map(|parent| parent.join("KI18n"))
        && sibling.is_dir()
    {
        let sibling_header = sibling.join("KLocalizedString");
        if sibling_header.is_file() {
            push_unique(&mut rerun_paths, sibling_header);
        } else if is_safe_rerun_dir(&sibling) {
            push_unique(&mut rerun_paths, sibling.clone());
        }
        push_unique(&mut include_dirs, sibling);
    }

    let has_klocalized_string = include_dirs
        .iter()
        .any(|dir| dir.join("KLocalizedString").is_file());
    if !has_klocalized_string
        && let Some(fallback) = candidates
            .iter()
            .find(|dir| dir.join("KLocalizedString").is_file())
    {
        push_unique(&mut rerun_paths, fallback.join("KLocalizedString"));
        push_unique(&mut include_dirs, fallback.clone());
    }

    Ki18nProbe {
        include_dirs: Some(include_dirs),
        rerun_paths,
    }
}

/// Locate KF6 KI18n headers, which do not ship a pkg-config file.
/// `KLocalizedQmlContext` provides the globals used by KDE QML components.
#[cfg(all(target_os = "linux", not(test)))]
fn ki18n_include_dirs() -> Option<Vec<std::path::PathBuf>> {
    let probe = resolve_ki18n_dirs(&ki18n_candidates());
    for path in probe.rerun_paths {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    probe.include_dirs
}

/// `klocalizedqmlcontext.h` includes `<qqmlintegration.h>` without the module prefix, and the
/// Qt6 qml-integration headers live in `<QT_INSTALL_HEADERS>/QtQmlIntegration`. They are
/// header-only (no pkg-config module of their own), so only the include directory is needed.
#[cfg(all(target_os = "linux", not(test)))]
fn qml_integration_include_dir() -> Option<std::path::PathBuf> {
    let qmake = std::env::var("QMAKE").unwrap_or_else(|_| "qmake6".to_owned());
    let output = std::process::Command::new(qmake)
        .args(["-query", "QT_INSTALL_HEADERS"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let dir = std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())
        .join("QtQmlIntegration");
    dir.join("qqmlintegration.h").is_file().then_some(dir)
}

#[cfg(all(target_os = "linux", not(test)))]
fn main() {
    println!("cargo:rustc-check-cfg=cfg(tessera_qt_available)");
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_OS");
    println!("cargo:rerun-if-env-changed=QMAKE");
    println!("cargo:rerun-if-env-changed=KF6_INCLUDE_DIR");
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-env-changed=TESSERA_REQUIRE_TOOLS");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }

    if !qt_available() {
        stub_or_fail("Qt 6 development packages (qmake6/Qt6Core/Qt6Gui/Qt6Quick) not found");
        return;
    }

    let Some(ki18n_dirs) = ki18n_include_dirs() else {
        stub_or_fail(
            "KI18n QML (KF6, KLocalizedQmlContext) not found; set KF6_INCLUDE_DIR to the directory holding KI18nQml/ or KI18n/",
        );
        return;
    };
    let Some(qml_integration) = qml_integration_include_dir() else {
        stub_or_fail(
            "Qt QtQmlIntegration headers (qqmlintegration.h) not found under QT_INSTALL_HEADERS",
        );
        return;
    };

    println!("cargo:rustc-cfg=tessera_qt_available");
    // Read by `tessera-ui-plugin-qt` as `DEP_TESSERA_UI_QT_QT_AVAILABLE` (the `links` key of this
    // package), so the plugin library is empty exactly when this crate is the stub.
    println!("cargo:qt_available=1");

    // cxx-qt-build copies QML files into `<cargo_target_dir>/cxxqt/qml_modules/<uri>/`
    // using `std::fs::copy`. If source QML files are read-only (or were read-only in a prior build),
    // `std::fs::copy` preserves the read-only file permissions on the target file.
    // On subsequent builds, overwriting existing read-only files in target fails with EACCES.
    // Removing stale exported QML files before cxx-qt-build allows rebuilding cleanly.
    clean_exported_qml_modules("app.tesseratiling.tessera");

    use cxx_qt_build::{CppFile, CxxQtBuilder, QmlFile, QmlModule};

    // The URI is the import namespace of the module inside this application
    // (`import app.tesseratiling.tessera`); the application id (`app.tesseratiling.Tessera`) names the desktop
    // file, the D-Bus name and the metainfo, and `org.kde.*` is KDE's own namespace.
    let module = QmlModule::new("app.tesseratiling.tessera")
        .qml_file(QmlFile::from("qml/Ui.qml").singleton(true))
        .qml_file(QmlFile::from("qml/Translation.qml").singleton(true))
        .qml_files([
            "qml/PreferencesWindow.qml",
            "qml/PanelLayout.qml",
            "qml/Sidebar.qml",
            "qml/RowDelegate.qml",
            "qml/FieldRow.qml",
            "qml/FoldBackground.qml",
            "qml/EntryRow.qml",
            "qml/SwitchRow.qml",
            "qml/PillSwitch.qml",
            "qml/Pill.qml",
            "qml/Keycap.qml",
            "qml/KeycapRow.qml",
            "qml/ChoiceBox.qml",
            "qml/ChoiceRow.qml",
            "qml/ButtonRow.qml",
            "qml/OutlineButton.qml",
            "qml/ActionButton.qml",
            "qml/InfoRow.qml",
            "qml/HelpText.qml",
            "qml/StatusBand.qml",
            "qml/NoticeBand.qml",
            "qml/HudCard.qml",
            "qml/CardBadge.qml",
            "qml/SymbolIcon.qml",
            "qml/NumberRow.qml",
            "qml/ColorRow.qml",
            "qml/ColorDialogHost.qml",
            "qml/PrototypeOutline.qml",
            "qml/CardFrame.qml",
            "qml/CardSegment.qml",
            "qml/FormRow.qml",
            "qml/FormListCard.qml",
            "qml/GroupHeading.qml",
            "qml/RadioRow.qml",
            "qml/Toast.qml",
            "qml/OverlaySheet.qml",
            "qml/PaintedPicture.qml",
            "qml/ArtworkView.qml",
            "qml/RowDiagram.qml",
            "qml/HudWindow.qml",
            "qml/GuideWindow.qml",
            "qml/WelcomeWindow.qml",
            "qml/GuideLayer.qml",
            "qml/HudLayer.qml",
            "qml/FormDelegateCollapsible.qml",
            "qml/QuestionPrompt.qml",
            "qml/HiddenBadge.qml",
            "qml/LayoutGalleryPanel.qml",
            "qml/AboutPanel.qml",
            "qml/AreasPanel.qml",
            "qml/RulesPagePanel.qml",
            "qml/ShortcutsPanel.qml",
            "qml/SettingsPanel.qml",
            "qml/rules/RuleRow.qml",
            "qml/rules/RuleTester.qml",
            "qml/rules/RuleEditor.qml",
            "qml/about/IdentityCard.qml",
            "qml/about/HealthStrip.qml",
            "qml/about/SessionCard.qml",
            "qml/about/ProblemsCard.qml",
            "qml/about/HelpFolds.qml",
            "qml/about/ResetPrompt.qml",
            "qml/about/IntegrationGroup.qml",
            "qml/settings/SettingsCell.qml",
            "qml/settings/PermissionLevelsRow.qml",
            "qml/settings/NodeActionButton.qml",
            "qml/settings/ModifierRow.qml",
            "qml/settings/RecorderControl.qml",
            "qml/settings/TreeNodeView.qml",
            "qml/settings/SpacingPreview.qml",
            "qml/layouts/WhereToUse.qml",
            "qml/areas/AreaCard.qml",
            "qml/areas/AreaRow.qml",
            "qml/prefs/PageHeader.qml",
            "qml/prefs/StyleRestart.qml",
            "qml/prefs/FailureBand.qml",
            "qml/prefs/PageList.qml",
            "qml/prefs/CompactBand.qml",
            "qml/prefs/ShortcutsHeader.qml",
            "qml/prefs/PanelButtons.qml",
        ]);

    let builder = CxxQtBuilder::new_qml_module(module)
        .qt_module("Gui")
        .qt_module("Quick")
        .qrc("icons.qrc")
        .files([
            "src/platform/bridge.rs",
            "src/platform/artwork.rs",
            "src/platform/button_geometry.rs",
            "src/platform/areas.rs",
            "src/platform/layouts.rs",
            "src/platform/rules.rs",
            "src/platform/settings.rs",
            "src/platform/shell_actions.rs",
            "src/platform/shortcuts.rs",
            "src/platform/about.rs",
        ])
        .cpp_file("cpp/shim.cpp")
        .cpp_file("cpp/artwork_item.cpp")
        .cpp_file("cpp/button_geometry.cpp")
        .cpp_file(CppFile::from("cpp/artwork_item.h").moc(true))
        .cpp_file("cpp/input_area.cpp");
    // The QML test driver is part of the build only for the tests (feature `probe`).
    let builder = if std::env::var_os("CARGO_FEATURE_PROBE").is_some() {
        builder.cpp_file("cpp/shim_probe.cpp")
    } else {
        builder
    };
    // SAFETY: the closure only adds include directories to the C++ build; it touches nothing
    // cxx-qt-build set up. KI18n has no pkg-config file to take the directory from.
    let builder = unsafe {
        builder.cc_builder(move |cc| {
            for dir in &ki18n_dirs {
                cc.include(dir);
            }
            cc.include(&qml_integration);
            cc.include("cpp");
        })
    };
    // qt-build-utils runs rcc with env_clear(), so SOURCE_DATE_EPOCH never reaches it and the
    // default resource format embeds each file's mtime (the generated qmldir = build time):
    // format 1 stores no timestamps, which keeps the plugin bit-for-bit reproducible.
    // SAFETY: the build script is single-threaded; nothing reads the environment concurrently.
    unsafe { std::env::set_var("CXX_QT_AUTORCC_OPTIONS", "--format-version:1") };
    builder.build();
    // After build(): cxx-qt's static libraries reference KLocalizedQmlContext, and with
    // --as-needed a -l placed before them is dropped (no DT_NEEDED, dlopen fails at run time).
    for lib in [
        "KF6I18nQml",
        "KF6I18n",
        "Qt6Quick",
        "Qt6Qml",
        "Qt6Gui",
        "Qt6Core",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
}

#[cfg(all(not(target_os = "linux"), not(test)))]
fn main() {
    println!("cargo:rustc-check-cfg=cfg(tessera_qt_available)");
}

#[cfg(all(target_os = "linux", not(test)))]
fn clean_exported_qml_modules(uri: &str) {
    use std::path::PathBuf;

    let mut search_dirs = Vec::new();

    if let Ok(export_dir) = std::env::var("CXX_QT_EXPORT_DIR") {
        search_dirs.push(PathBuf::from(export_dir).join("qml_modules"));
    }

    if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
        search_dirs.push(PathBuf::from(target_dir).join("cxxqt").join("qml_modules"));
    }

    if let Ok(out_dir) = std::env::var("OUT_DIR") {
        let mut dir = PathBuf::from(out_dir);
        while dir.pop() {
            if dir.file_name() == Some(std::ffi::OsStr::new("target"))
                || dir.join(".rustc_info.json").exists()
            {
                search_dirs.push(dir.join("cxxqt").join("qml_modules"));
                break;
            }
        }
    }

    let subpath = uri.replace('.', "/");
    for base in search_dirs {
        let module_dir = base.join(&subpath);
        if module_dir.is_dir() {
            let _ = std::fs::remove_dir_all(&module_dir);
        }
    }
}

#[cfg(all(target_os = "linux", test))]
mod tests {
    use super::{ki18n_candidates_from, resolve_ki18n_dirs};
    use std::path::{Path, PathBuf};

    struct TempTree {
        root: PathBuf,
    }

    impl TempTree {
        fn new(name: &str) -> Self {
            static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "tessera-ui-qt-build-test-{name}-{}-{seq}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("create temp test root");
            Self { root }
        }

        fn touch(&self, rel: &str) -> PathBuf {
            let path = self.root.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("create parent dirs");
            }
            std::fs::write(&path, "").expect("create header file");
            path
        }

        fn mkdir(&self, rel: &str) -> PathBuf {
            let path = self.root.join(rel);
            std::fs::create_dir_all(&path).expect("create subdir");
            path
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn candidates_probe_both_ki18n_qml_and_ki18n_in_order() {
        let candidates =
            ki18n_candidates_from(Some(Path::new("/kf6/root")), Some(Path::new("/qt/prefix")));

        assert_eq!(
            candidates,
            vec![
                PathBuf::from("/kf6/root/KI18nQml"),
                PathBuf::from("/kf6/root/KI18n"),
                PathBuf::from("/kf6/root"),
                PathBuf::from("/qt/prefix/include/KF6/KI18nQml"),
                PathBuf::from("/qt/prefix/include/KF6/KI18n"),
                PathBuf::from("/usr/include/KF6/KI18nQml"),
                PathBuf::from("/usr/include/KF6/KI18n"),
                PathBuf::from("/usr/local/include/KF6/KI18nQml"),
                PathBuf::from("/usr/local/include/KF6/KI18n"),
            ]
        );
    }

    #[test]
    fn resolves_kf6_632_split_ki18n_qml_and_sibling_ki18n() {
        let tree = TempTree::new("kf632");
        let qml_header = tree.touch("KI18nQml/KLocalizedQmlContext");
        let string_header = tree.touch("KI18n/KLocalizedString");
        let candidates = ki18n_candidates_from(Some(&tree.root), None);

        let probe = resolve_ki18n_dirs(&candidates);

        assert_eq!(
            probe.include_dirs,
            Some(vec![tree.root.join("KI18nQml"), tree.root.join("KI18n")])
        );
        assert_eq!(probe.rerun_paths, vec![qml_header, string_header]);
    }

    #[test]
    fn resolves_legacy_kf6_single_ki18n_dir() {
        let tree = TempTree::new("legacy");
        let qml_header = tree.touch("KI18n/KLocalizedQmlContext");
        tree.touch("KI18n/KLocalizedString");
        let candidates = ki18n_candidates_from(Some(&tree.root), None);

        let probe = resolve_ki18n_dirs(&candidates);

        assert_eq!(probe.include_dirs, Some(vec![tree.root.join("KI18n")]));
        assert_eq!(probe.rerun_paths, vec![qml_header]);
    }

    #[test]
    fn resolves_direct_kf6_include_dir_and_sibling_ki18n() {
        let tree = TempTree::new("direct");
        let qml_header = tree.touch("KI18nQml/KLocalizedQmlContext");
        let string_header = tree.touch("KI18n/KLocalizedString");
        let direct_dir = tree.root.join("KI18nQml");
        let candidates = ki18n_candidates_from(Some(&direct_dir), None);

        let probe = resolve_ki18n_dirs(&candidates);

        assert_eq!(
            probe.include_dirs,
            Some(vec![direct_dir, tree.root.join("KI18n")])
        );
        assert_eq!(probe.rerun_paths, vec![qml_header, string_header]);
    }

    #[test]
    fn resolves_split_ki18n_qml_with_fallback_klocalized_string_dir() {
        let kf6 = TempTree::new("sim-kf6");
        let qt = TempTree::new("sim-qt");
        let qml_header = kf6.touch("KI18nQml/KLocalizedQmlContext");
        let empty_sibling = kf6.mkdir("KI18n");
        let fallback_string = qt.touch("include/KF6/KI18n/KLocalizedString");
        let candidates = ki18n_candidates_from(Some(&kf6.root), Some(&qt.root));

        let probe = resolve_ki18n_dirs(&candidates);

        assert_eq!(
            probe.include_dirs,
            Some(vec![
                kf6.root.join("KI18nQml"),
                empty_sibling.clone(),
                qt.root.join("include/KF6/KI18n"),
            ])
        );
        assert_eq!(
            probe.rerun_paths,
            vec![qml_header, empty_sibling, fallback_string]
        );
    }

    #[test]
    fn missing_headers_never_watches_system_include_root() {
        let tree = TempTree::new("missing");
        let existing_leaf = tree.mkdir("KI18n");
        let candidates = vec![
            PathBuf::from("/usr/include"),
            tree.root.join("KI18nQml"),
            existing_leaf.clone(),
        ];

        let probe = resolve_ki18n_dirs(&candidates);

        assert_eq!(probe.include_dirs, None);
        assert_eq!(probe.rerun_paths, vec![existing_leaf]);
    }
}
