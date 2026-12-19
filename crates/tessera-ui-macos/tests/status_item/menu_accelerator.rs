// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu the peers realize shows the shortcut hints the tree declares: the
//! `NSMenuItem` of "Arrange windows" and of "Reorganize windows now" reads back the key and the
//! modifier mask of its node's accelerator, and an item whose node has none shows no key.
//!
//! `harness = false`: `NSMenuItem` is main-thread-only, which libtest never gives a test. It
//! opens no window and no menu-bar item.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSEventModifierFlags, NSMenuItem,
    };
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::event::EventSink;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::toolkit::tray::tray_menu;
    use tessera_ui::tray::{TrayMenuModel, TrayShortcut};
    use tessera_ui_macos::peers::AppKitFactory;

    use crate::common::run_case;

    fn deaf() -> EventSink {
        Rc::new(|_| {})
    }

    fn model(toggle: Option<&str>) -> TrayMenuModel {
        TrayMenuModel::new(true, LayoutId::Column, LayoutId::ALL.to_vec())
            .with_toggle_shortcut(toggle.and_then(TrayShortcut::parse))
    }

    /// The key and the modifier mask of every item the realizer made, by title.
    fn keys(realizer: &Realizer<AppKitFactory>) -> Vec<(String, String, NSEventModifierFlags)> {
        realizer
            .factory()
            .peers()
            .iter()
            .filter_map(|record| record.object.as_ref()?.downcast_ref::<NSMenuItem>())
            .filter(|item| !item.title().is_empty())
            .map(|item| {
                (
                    item.title().to_string(),
                    item.keyEquivalent().to_string(),
                    item.keyEquivalentModifierMask(),
                )
            })
            .collect()
    }

    fn the_menu_items_read_back_the_accelerator_of_their_node(mtm: MainThreadMarker) {
        let localizer = Localizer::with_locale("en");
        let organize = localizer.text("ui-tray-organize");
        let rearrange = localizer.text("ui-command-reevaluate-windows");
        let mut realizer =
            Realizer::new(AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), deaf()));
        let realize = |realizer: &mut Realizer<AppKitFactory>, model: &TrayMenuModel| {
            realizer
                .realize(
                    &tray_menu(model),
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("a menu needs no frame");
        };

        realize(&mut realizer, &model(Some("<Control><Alt><Shift>t")));
        let read = keys(&realizer);
        let item = |title: &str| {
            read.iter()
                .find(|(shown, ..)| shown == title)
                .unwrap_or_else(|| panic!("no menu item titled {title:?} in {read:?}"))
        };
        let control_alt_shift = NSEventModifierFlags::Control
            | NSEventModifierFlags::Option
            | NSEventModifierFlags::Shift;
        assert_eq!(
            (&item(&organize).1, item(&organize).2),
            (&"t".to_owned(), control_alt_shift)
        );
        assert_eq!(
            item(&rearrange).1,
            "",
            "Reorganize windows now has no shortcut"
        );
        let keyed = read.iter().filter(|(_, key, _)| !key.is_empty()).count();
        assert_eq!(keyed, 1, "only the hinted item carries a key: {read:?}");

        // The model drops its hints (the permission is missing): the same peers lose the keys.
        realize(&mut realizer, &model(None));
        let read = keys(&realizer);
        assert!(
            read.iter().all(|(_, key, _)| key.is_empty()),
            "an item without an accelerator shows no key: {read:?}"
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let passed = run_case(
            mtm,
            "the_menu_items_read_back_the_accelerator_of_their_node",
            || the_menu_items_read_back_the_accelerator_of_their_node(mtm),
        );
        assert!(passed, "the accelerator case failed");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
