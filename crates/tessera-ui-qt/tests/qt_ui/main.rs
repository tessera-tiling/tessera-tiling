// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt tests that run on the offscreen platform, in one binary: Qt wants the process's main
//! thread and one application per process, so libtest cannot run them, and a binary per file
//! would start Qt (and repeat this scaffold) once per file. The tests are grouped by what they
//! prove: `components` (the QML controls and editors), `window` (the Preferences window as a
//! whole), `save_toast` (the toast and the failure band), `pages` (the pages with a bridge of their own), `provider` (the plugin itself) and
//! `hud`. The X11 tests live in `tests/x11`, the ones that own a whole `QtRuntime` in
//! `tests/runtime`.
//!
//! # What this does not prove
//!
//! - KDE styling and Plasma theme behavior in a live Plasma session.
//! - That the Rules editor opened from the Areas hand-off belongs to `PreferencesWindow.qml`, not to the page.
//! - A layer-shell surface on a live Wayland compositor, or the composition-root move of an X11 window.
//! - The GNOME Shell extension in a live GNOME session.
//! - Widths with live Plasma fonts, or what Orca reads on the desktop.
//!
//! The binary is opt-in and exits 3 when a prerequisite is missing.

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod badge;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod components;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod escape;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod guide;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod hud;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod hud_button;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod icon_probe;

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod icon_root;

#[cfg(all(target_os = "linux", tessera_qt_available))]
mod installed_probe;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod locale;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod pages;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod provider;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod qml_diagnostics;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod question_dialog;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod save_toast;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod shim_load;
#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../support/mod.rs"]
mod support;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod window;
#[cfg(all(target_os = "linux", tessera_qt_available))]
mod window_contract;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() -> std::process::ExitCode {
    use support::rerun;

    // A host without a desktop has no platform theme of its own: the sidebar icons must
    // resolve there too, so the tests run again as a child that names the generic theme.
    if !rerun::is_rerun() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let envs = [
            ("QT_QPA_PLATFORMTHEME", "generic".as_ref()),
            // This program holds the Qt provider itself, and a session loads every installed UI
            // plugin: a second copy of the provider in one process makes Qt abort.
            ("TESSERA_UI_PLUGIN_DIR", "/nonexistent".as_ref()),
        ];
        let status = rerun::rerun_with_env(&args, &envs, &[]);
        return status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(
                std::process::ExitCode::FAILURE,
                std::process::ExitCode::from,
            );
    }
    let all: Vec<(&str, fn())> = [
        badge::TESTS.to_vec(),
        components::tests(),
        escape::TESTS.to_vec(),
        guide::TESTS.to_vec(),
        hud::TESTS.to_vec(),
        hud_button::TESTS.to_vec(),
        icon_probe::TESTS.to_vec(),
        icon_root::TESTS.to_vec(),
        installed_probe::TESTS.to_vec(),
        pages::tests(),
        provider::tests(),
        question_dialog::TESTS.to_vec(),
        save_toast::saves::TESTS.to_vec(),
        shim_load::TESTS.to_vec(),
        window::tests(),
        window_contract::TESTS.to_vec(),
        // Opens the provider's own Preferences window and leaves it open: nothing after it may
        // measure a window of its own.
        locale::TESTS.to_vec(),
    ]
    .concat();
    // An extension registers its icons before the application starts, which makes them files then.
    // A child of `icon_root` registers a set of its own.
    if std::env::var_os(icon_root::CASE).is_none() {
        tessera_ui::extension::register_icons(
            tessera_ui_test_support::test_support::extension::FAKE_ICONS,
        )
        .expect("nothing registered icons before");
    }
    let skipped = support::take_missing_cases();
    if skipped.is_empty() {
        support::run_binary("qt_ui", &all)
    } else {
        support::run_binary_with_skips("qt_ui", &all, &skipped)
    }
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() -> std::process::ExitCode {
    unrun::unrun(
        "qt_ui",
        "Qt is unavailable or the Qt tests are not supported on this platform",
    )
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
#[path = "../support/unrun_binary.rs"]
mod unrun;
