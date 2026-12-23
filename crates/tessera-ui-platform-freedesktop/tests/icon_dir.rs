// SPDX-License-Identifier: GPL-3.0-or-later
//! The registered extension icons become loose SVG files a toolkit finds by name.
#![cfg(target_os = "linux")]

use tessera_ui_platform_freedesktop::icon_dir::{
    APPS, registered_icon_dir, registered_icon_file, write_icon_dir,
};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::test_support::extension::{FAKE_ICON, FAKE_ICONS};

#[test]
fn every_icon_of_a_bundle_is_written_under_its_name() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    write_icon_dir(FAKE_ICONS, dir.path()).expect("the icons are written");
    let svg = std::fs::read(dir.path().join(APPS).join(format!("{FAKE_ICON}.svg")))
        .expect("the icon file");
    assert_eq!(svg, FAKE_ICONS.icons[0].svg);
}

#[test]
fn the_registered_icons_get_a_directory_while_the_process_runs() {
    tessera_ui::extension::register_icons(FAKE_ICONS).expect("the icons register once");
    let dir = registered_icon_dir().expect("a directory for the registered icons");
    let file = registered_icon_file(FAKE_ICON).expect("the file of a registered icon");
    assert_eq!(file, dir.join(APPS).join(format!("{FAKE_ICON}.svg")));
    assert_eq!(registered_icon_file("input-mouse-symbolic"), None);
    tessera_core::process_folders::remove_own();
    assert!(!dir.exists(), "the directory goes as the process ends");
}
