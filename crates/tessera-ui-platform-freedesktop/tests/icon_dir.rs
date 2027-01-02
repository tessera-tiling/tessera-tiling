// SPDX-License-Identifier: GPL-3.0-or-later
//! The registered extension icons become loose SVG files a toolkit finds by name.
#![cfg(target_os = "linux")]

use tessera_ui::extension::{ContributedIcon, IconBundle};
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

const fn icon(name: &'static str) -> ContributedIcon {
    ContributedIcon {
        name,
        svg: b"<svg/>",
        sf_symbol: None,
        glyph: "",
    }
}

/// Reads the cache the way Qt does: the chain of the name's bucket, then its directories.
#[test]
fn the_icon_cache_lists_every_icon_in_its_directory() {
    static ICONS: IconBundle = IconBundle {
        icons: &[icon("one-symbolic"), icon("four")],
    };
    let dir = tempfile::tempdir().expect("a temporary directory");
    write_icon_dir(ICONS, dir.path()).expect("the icons are written");
    let hicolor = dir.path().join("hicolor");
    let file = hicolor.join("icon-theme.cache");
    let cache = std::fs::read(&file).expect("the icon cache");
    let word = |at: u32| {
        let at = at as usize;
        u32::from_be_bytes(cache[at..at + 4].try_into().expect("a word"))
    };
    let text = |at: u32| {
        let rest = &cache[at as usize..];
        std::ffi::CStr::from_bytes_until_nul(rest)
            .expect("a name")
            .to_str()
            .expect("UTF-8")
    };
    assert_eq!(cache[..4], [0, 1, 0, 0]);
    let (table, directories) = (word(4), word(8));
    assert_eq!(word(table), 1);
    let mut listed = Vec::new();
    let mut entry = word(table + 4);
    while entry != u32::MAX {
        let images = word(entry + 8);
        assert_eq!(word(images), 1);
        let directory = word(images + 4) >> 16;
        listed.push((
            text(word(entry + 4)),
            text(word(directories + 4 + 4 * directory)),
        ));
        entry = word(entry);
    }
    listed.sort_unstable();
    assert_eq!(
        listed,
        [("four", "scalable/apps"), ("one-symbolic", "scalable/apps")]
    );
    // An older cache than a directory it lists is ignored.
    let modified = |path: &std::path::Path| path.metadata().and_then(|data| data.modified());
    let written = modified(&file).expect("the time of the cache");
    assert!(written >= modified(&hicolor).expect("the time of hicolor"));
    assert!(written >= modified(&dir.path().join(APPS)).expect("the time of apps"));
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
