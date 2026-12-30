// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt finds the icons of an extension build in the icon root of the process, whatever set the
//! build ships, with the icon cache of the root and without it.
//!
//! The icons are registered once for a process, so each set runs in a child of its own.

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::extension::{ContributedIcon, IconBundle};
use tessera_ui_platform_freedesktop::icon_dir;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim;

use crate::support::rerun;

/// Set in a child, where the harness registers no icons of its own.
pub(crate) const CASE: &str = "TESSERA_QT_ICON_ROOT_CASE";
// No theme holds a shorter form of these names, which Qt would fall back to.
const ONE: &str = "zzprobeone";
const TWO: &str = "zzprobetwo";
const SQUARE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16"/></svg>"#;
const CIRCLE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="8"/></svg>"#;

const fn icon(name: &'static str, svg: &'static [u8]) -> ContributedIcon {
    ContributedIcon {
        name,
        svg,
        sf_symbol: None,
        glyph: "",
    }
}

static FIRST: IconBundle = IconBundle {
    icons: &[icon(ONE, SQUARE)],
};
/// `ONE` replaced, `TWO` added.
static UPDATED: IconBundle = IconBundle {
    icons: &[icon(ONE, CIRCLE), icon(TWO, SQUARE)],
};
/// `ONE` removed.
static REMOVED: IconBundle = IconBundle {
    icons: &[icon(TWO, SQUARE)],
};

crate::support::qt_tests! {
    fn the_icons_of_each_extension_set_resolve_and_no_other() {
        let Ok(case) = std::env::var(CASE) else {
            let name = format!(
                "{}::the_icons_of_each_extension_set_resolve_and_no_other",
                module_path!()
            );
            for case in ["first", "updated", "removed", "uncached"] {
                let status = rerun::rerun_with_env(
                    &["--exact", &name],
                    &[(CASE, case.as_ref()), ("QT_QPA_PLATFORMTHEME", "generic".as_ref())],
                    &[],
                );
                assert!(status.success(), "{case}: {status}");
            }
            return;
        };
        let (bundle, absent) = match case.as_str() {
            "first" => (FIRST, Some(TWO)),
            "removed" => (REMOVED, Some(ONE)),
            _ => (UPDATED, None),
        };
        tessera_ui::extension::register_icons(bundle).expect("the icons register once");
        let _qt = QtRuntime::new("en", SchemeChoice::System).expect("Qt");
        let root = icon_dir::registered_icon_dir().expect("an icon root");
        if case == "uncached" {
            std::fs::remove_file(root.join("hicolor/icon-theme.cache")).expect("the cache");
        }
        for icon in bundle.icons {
            assert!(shim::icon_resolves(icon.name), "{case}: {}", icon.name);
            let file = icon_dir::registered_icon_file(icon.name).expect("its file");
            assert_eq!(std::fs::read(file).expect("the icon"), icon.svg);
        }
        if let Some(name) = absent {
            assert!(!shim::icon_resolves(name), "{case}: {name}");
        }
        tessera_core::process_folders::remove_own();
    }
}
