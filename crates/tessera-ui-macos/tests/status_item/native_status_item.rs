// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `NSStatusItem` menu behaviour, run on the main thread inside a live `NSApplication` loop.
//! Needs a logged-in macOS session; it creates a menu-bar item for about a second per scenario
//! and removes it.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("native_status_item_support.rs");
    include!("native_status_item_runner.rs");

    /// A layout entry shows the thumbnail as its menu image, painted and kept visible
    /// (macOS 27 hides menu item images otherwise); any other entry has none.
    fn layout_entries_carry_a_thumbnail_image(backend: &Backend) {
        let name = "layout_entries_carry_a_thumbnail_image";
        let tree = menu(
            "",
            vec![
                entry("go", "Go", TrayAction::Reevaluate),
                layouts("layout", "Layout", &[("Grid", LayoutId::Grid, true)]),
            ],
        );
        backend
            .publish(TrayIcon::Enabled, &tree, &english())
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        let menu = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let go = menu.itemAtIndex(0).unwrap_or_else(|| fail(name, "no row"));
        let grid = menu
            .itemAtIndex(1)
            .and_then(|item| item.submenu())
            .and_then(|submenu| submenu.itemAtIndex(0))
            .unwrap_or_else(|| fail(name, "no layout row"));
        if go.image().is_some() || grid.image().is_none() {
            fail(name, "image only on the layout entry expected");
        }
        if grid
            .image()
            .is_some_and(|image| tessera_ui_test_support::macos::thumbnail::painted(&image) == 0)
        {
            fail(name, "the layout thumbnail is blank");
        }
        if !common::image_always_visible(&grid) {
            fail(name, "the layout thumbnail is left for AppKit to hide");
        }
        if grid.state() != NSControlStateValueOn {
            fail(name, "the layout entry lost its single-choice mark");
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// An entry marked for attention (the missing Accessibility grant) draws a warning image,
    /// says why in its tip, is not checked, and a click only reports its action.
    fn attention_entry_is_marked_and_navigates(backend: &Backend, fired: &Fired) {
        let name = "attention_entry_is_marked_and_navigates";
        let organize = TreeNode::new(menu_id().child("organize"), NodeKind::MenuItem)
            .with_text(TextRef::verbatim("Organize"))
            .with_action(TrayAction::OpenPermissions)
            .with_attention(TextRef::verbatim("Permission required"));
        let tree = menu(
            "",
            vec![organize, entry("go", "Go", TrayAction::Reevaluate)],
        );
        backend
            .publish(TrayIcon::Enabled, &tree, &english())
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        let menu = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let marked = menu.itemAtIndex(0).unwrap_or_else(|| fail(name, "no row"));
        let plain = menu
            .itemAtIndex(1)
            .unwrap_or_else(|| fail(name, "no second row"));
        let Some(image) = marked.image() else {
            fail(name, "the marked entry has no image");
        };
        if plain.image().is_some() {
            fail(name, "the warning image belongs to the marked entry only");
        }
        if tessera_ui_test_support::macos::thumbnail::painted(&image) == 0 {
            fail(name, "the warning symbol paints nothing");
        }
        if !common::image_always_visible(&marked) {
            fail(name, "AppKit may hide the warning image");
        }
        if marked.toolTip().map(|tip| tip.to_string()) != Some("Permission required".to_owned()) {
            fail(name, "the tip does not say why");
        }
        if marked.state() == NSControlStateValueOn || !marked.isEnabled() {
            fail(name, "the marked entry must be enabled and not checked");
        }
        fired.lock().unwrap().clear();
        menu.performActionForItemAtIndex(0);
        let got = fired.lock().unwrap().clone();
        if got != vec![TrayAction::OpenPermissions] {
            fail(name, &format!("fired {got:?}"));
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// The layout radio shows exactly the chosen layout checked; the button carries the tooltip.
    fn radio_state_and_tooltip(backend: &Backend) {
        let name = "radio_state_and_tooltip";
        let tree = menu(
            "Tessera tip",
            vec![layouts(
                "layout",
                "Layout",
                &[
                    ("Tall", LayoutId::Tall, false),
                    ("Wide", LayoutId::Wide, true),
                    ("Grid", LayoutId::Grid, false),
                ],
            )],
        );
        backend
            .publish(TrayIcon::Enabled, &tree, &english())
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        let menu = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let layout = menu
            .itemAtIndex(0)
            .and_then(|item| item.submenu())
            .unwrap_or_else(|| fail(name, "no layout submenu"));
        let states: Vec<_> = (0..3)
            .map(|index| {
                layout
                    .itemAtIndex(index)
                    .unwrap_or_else(|| fail(name, "missing radio option"))
                    .state()
            })
            .collect();
        let expected = [
            NSControlStateValueOff,
            NSControlStateValueOn,
            NSControlStateValueOff,
        ];
        if states != expected {
            fail(
                name,
                &format!("radio states {states:?}, expected {expected:?}"),
            );
        }
        if backend.button_tooltip().as_deref() != Some("Tessera tip") {
            fail(name, &format!("tooltip {:?}", backend.button_tooltip()));
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }
    /// In both states the button shows the coloured mark at its AppKit-table size, with 1x and
    /// 2x representations, not as a template, and VoiceOver reads the status.
    fn the_button_mark_is_sharp_coloured_and_named(backend: &Backend) {
        let name = "the_button_mark_is_sharp_coloured_and_named";
        for icon in [TrayIcon::Enabled, TrayIcon::Disabled, TrayIcon::Enabled] {
            backend
                .publish(icon, &menu("Tessera: status", Vec::new()), &english())
                .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
            let mark = backend
                .button_mark()
                .unwrap_or_else(|| fail(name, "the button has no image"));
            use tessera_ui::toolkit::layout::TranslationTable;
            let side = isize::try_from(
                tessera_ui_tables::macos::AppKitTable
                    .metric(tessera_ui::toolkit::names::Measure::StatusItemSide),
            )
            .expect("a small side");
            let points = side as f64;
            let mut pixels = mark.pixels.clone();
            pixels.sort_unstable();
            if mark.points != (points, points)
                || pixels != [(side, side), (side * 2, side * 2)]
                || mark.template
            {
                fail(name, &format!("{icon:?}: {mark:?}"));
            }
            let image = backend
                .status_item()
                .and_then(|item| item.button(MainThreadMarker::new().expect("main thread")))
                .and_then(|button| button.image())
                .unwrap_or_else(|| fail(name, "the live button has no image"));
            for scale in [1, 2] {
                use objc2_app_kit::NSBitmapImageRep;
                use tessera_ui::preview::artwork::Playback;
                let pixels = side * scale;
                let rep = image
                    .representations()
                    .iter()
                    .filter_map(|rep| rep.downcast::<NSBitmapImageRep>().ok())
                    .find(|rep| rep.pixelsWide() == pixels && rep.pixelsHigh() == pixels)
                    .unwrap_or_else(|| fail(name, "the live image lacks a scale representation"));
                let mut rgba = Vec::with_capacity((pixels * pixels * 4) as usize);
                for y in 0..pixels {
                    for x in 0..pixels {
                        let color = rep.colorAtX_y(x, y).expect("a bitmap pixel");
                        rgba.extend(
                            [
                                color.redComponent(),
                                color.greenComponent(),
                                color.blueComponent(),
                                color.alphaComponent(),
                            ]
                            .map(|channel| (channel * 255.0).round() as u8),
                        );
                    }
                }
                let actual = tessera_ui::thumbnail::Thumbnail {
                    width: pixels as usize,
                    height: pixels as usize,
                    rgba,
                };
                let expected = icon
                    .artwork(side as u32)
                    .frame(false, None, None, Playback::Still)
                    .and_then(|frame| frame.raster(pixels as u32, pixels as u32))
                    .expect("the approved mark");
                tessera_ui_test_support::conformance::assert_artwork_pixels(&actual, &expected);
            }
            if mark.description.as_deref() != Some("Tessera: status")
                || mark.label.as_deref() != Some("Tessera: status")
            {
                fail(name, &format!("{icon:?}: unnamed {mark:?}"));
            }
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// The whole menu the model builds, as AppKit holds it: the model's order, the check on
    /// "Arrange windows" and on the chosen layout, the key hint, and the action each row fires.
    fn full_menu_matches_the_model(backend: &Backend, fired: &Fired) {
        use objc2_app_kit::NSEventModifierFlags;
        use tessera_i18n::Localizer;
        use tessera_ui::SectionId;
        use tessera_ui::toolkit::tray::tray_menu;
        use tessera_ui::tray::{TrayLayoutPlace, TrayMenuModel, TrayShortcut};

        let name = "full_menu_matches_the_model";
        let localizer = Localizer::with_locale("pt-BR");
        let model = TrayMenuModel::new(
            true,
            LayoutId::Tall,
            vec![
                LayoutId::Tall,
                LayoutId::Wide,
                LayoutId::Maximized,
                LayoutId::Column,
            ],
        )
        .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt><Shift>t"))
        .with_layout_place(Some(TrayLayoutPlace::Monitor(
            "Principal (DP-2)".to_owned(),
        )));
        fired.lock().unwrap().clear();
        backend
            .publish(model.icon(), &tray_menu(&model), &localizer)
            .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
        let menu = backend
            .attached_menu()
            .unwrap_or_else(|| fail(name, "no menu attached"));
        let rows: Vec<String> = menu
            .itemArray()
            .iter()
            .map(|item| {
                if item.isSeparatorItem() {
                    "---".to_owned()
                } else {
                    item.title().to_string()
                }
            })
            .collect();
        let expected = [
            "Organização ativa · Principal à esquerda",
            "Organizar janelas",
            "Parar de organizar e devolver as janelas",
            "Layout em Principal (DP-2)",
            "Reorganizar janelas agora",
            "---",
            "Atalhos na tela",
            "Preferências…",
            "Ajuda",
            "---",
            "Sair do Tessera",
        ];
        if rows != expected {
            fail(name, &format!("rows {rows:?}, expected {expected:?}"));
        }
        let at = |index: isize| {
            menu.itemAtIndex(index)
                .unwrap_or_else(|| fail(name, "missing row"))
        };
        if at(0).isEnabled()
            || at(1).state() != NSControlStateValueOn
            || at(1).keyEquivalent().to_string() != "t"
            || at(1).keyEquivalentModifierMask()
                != NSEventModifierFlags::Control
                    | NSEventModifierFlags::Option
                    | NSEventModifierFlags::Shift
        {
            fail(
                name,
                "state line enabled, or toggle unchecked / without its key hint",
            );
        }
        let help: Vec<String> = at(8)
            .submenu()
            .unwrap_or_else(|| fail(name, "no help submenu"))
            .itemArray()
            .iter()
            .map(|item| item.title().to_string())
            .collect();
        // "Reiniciar o Tessera" closes the submenu: the AppKit provider offers the relaunch.
        let expected_help = [
            "Sobre e diagnóstico",
            "Copiar relatório",
            "Restaurar layouts da configuração…",
            "Reiniciar o Tessera",
        ];
        if help != expected_help {
            fail(name, &format!("help {help:?}, expected {expected_help:?}"));
        }
        // Activating a row goes through the same path as a click.
        let layouts = at(3)
            .submenu()
            .unwrap_or_else(|| fail(name, "no layout submenu"));
        layouts.performActionForItemAtIndex(1);
        menu.performActionForItemAtIndex(2);
        menu.performActionForItemAtIndex(7);
        at(8).submenu().unwrap().performActionForItemAtIndex(0);
        let got = fired.lock().unwrap().clone();
        let expected_actions = vec![
            TrayAction::SelectLayout(LayoutId::Wide),
            TrayAction::RestoreWindowPositions,
            TrayAction::OpenPreferences,
            TrayAction::OpenPage(SectionId::About),
        ];
        if got != expected_actions {
            fail(
                name,
                &format!("fired {got:?}, expected {expected_actions:?}"),
            );
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// With organization on and off, and with each layout chosen, the attached menu holds
    /// exactly the core's rows (title, enabled, check, submenus) and every enabled row fires
    /// the core's action. "Reorganize windows now" fires only while organization is on.
    fn menu_mirrors_the_core_tree_in_every_state(backend: &Backend, fired: &Fired) {
        use tessera_ui::toolkit::tray::{tray_items, tray_menu};
        use tessera_ui::tray::TrayMenuModel;

        let name = "menu_mirrors_the_core_tree_in_every_state";
        let localizer = english();
        let cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Grid];
        for tiling in [true, false] {
            for active in cycle.clone() {
                let model = TrayMenuModel::new(tiling, active, cycle.clone());
                let tree = tray_menu(&model);
                fired.lock().unwrap().clear();
                backend
                    .publish(model.icon(), &tree, &localizer)
                    .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));
                let menu = backend
                    .attached_menu()
                    .unwrap_or_else(|| fail(name, "no menu attached"));
                let items = tray_items(&tree, &localizer);
                let (got, want) = (appkit_rows(&menu), core_rows(&items));
                if got != want {
                    fail(
                        name,
                        &format!("tiling {tiling} {active:?}: {got:?} != {want:?}"),
                    );
                }
                fire_all(&menu);
                let fired_now = fired.lock().unwrap().clone();
                if fired_now != core_actions(&items) {
                    fail(name, &format!("tiling {tiling}: fired {fired_now:?}"));
                }
                if fired_now.contains(&TrayAction::Reevaluate) != tiling {
                    fail(name, "reorganize-now must follow organization");
                }
            }
        }
        backend
            .remove()
            .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
        pass(name);
    }

    /// "Copy report" lands on the private pasteboard.
    fn copy_report_reaches_the_pasteboard() {
        let name = "copy_report_reaches_the_pasteboard";
        let private = common::TestPasteboard::new();
        let pasteboard = &private.pasteboard;
        // SAFETY: `NSPasteboardTypeString` is an AppKit constant.
        let kind = unsafe { NSPasteboardTypeString };
        let report = "tessera report probe";
        let slot: Rc<RefCell<Option<Result<(), UiRuntimeFailure>>>> = Rc::default();
        let sink = Rc::clone(&slot);
        AppKitRuntimeAdapter::with_pasteboard(private.target.clone()).copy_to_clipboard(
            report,
            Box::new(move |result| *sink.borrow_mut() = Some(result)),
        );
        let copied = slot
            .borrow_mut()
            .take()
            .expect("the pasteboard answers now");
        let read = pasteboard.stringForType(kind).map(|text| text.to_string());
        if copied.is_err() || read.as_deref() != Some(report) {
            fail(name, &format!("copied {copied:?}, pasteboard {read:?}"));
        }
        pass(name);
    }

    fn run_all(backend: &Backend, fired: Fired) {
        radio_state_and_tooltip(backend);
        the_button_mark_is_sharp_coloured_and_named(backend);
        layout_entries_carry_a_thumbnail_image(backend);
        attention_entry_is_marked_and_navigates(backend, &fired);
        full_menu_matches_the_model(backend, &fired);
        menu_mirrors_the_core_tree_in_every_state(backend, &fired);
        copy_report_reaches_the_pasteboard();
        let open = |label: &str, action| menu("", vec![entry("only", label, action)]);
        scenario(
            backend,
            "menu_actions_survive_an_update_while_open",
            &fired,
            false,
            vec![
                menu(
                    "",
                    vec![
                        entry("preferences", "Preferences", TrayAction::OpenPreferences),
                        entry("toggle", "Toggle", TrayAction::ToggleTiling),
                    ],
                ),
                menu(
                    "",
                    vec![
                        entry("toggle", "Toggle", TrayAction::ToggleTiling),
                        entry("preferences", "Preferences", TrayAction::OpenPreferences),
                    ],
                ),
            ],
            vec![TrayAction::OpenPreferences, TrayAction::ToggleTiling],
        );
        scenario(
            backend,
            "menu_actions_survive_two_updates_while_open",
            &fired,
            false,
            vec![
                open("Preferences", TrayAction::OpenPreferences),
                open("Toggle", TrayAction::ToggleTiling),
                open("Again", TrayAction::Reevaluate),
            ],
            vec![
                TrayAction::OpenPreferences,
                TrayAction::ToggleTiling,
                TrayAction::Reevaluate,
            ],
        );
        // AppKit posts the end-tracking notification before it sends the chosen item's action.
        scenario(
            backend,
            "menu_actions_survive_the_end_of_tracking",
            &fired,
            true,
            vec![
                open("Preferences", TrayAction::OpenPreferences),
                open("Toggle", TrayAction::ToggleTiling),
                open("Again", TrayAction::Reevaluate),
            ],
            vec![
                TrayAction::OpenPreferences,
                TrayAction::ToggleTiling,
                TrayAction::Reevaluate,
            ],
        );
    }

    pub fn main() {
        run_native(|backend, fired| run_all(backend, Arc::clone(fired)));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
