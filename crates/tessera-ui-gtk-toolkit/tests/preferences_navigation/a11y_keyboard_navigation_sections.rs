// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use support::{collect_labels, find_named, find_stack, sidebar, sidebar_rows, texts_under};

use std::cell::RefCell;
use std::rc::Rc;
use support::wait_until;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::preference_control_id;
use tessera_ui::preferences::sections::{describe_shortcuts, page_description_id};
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// The title a navigation row shows.
fn row_text(row: &gtk4::ListBoxRow) -> String {
    let mut texts = Vec::new();
    texts_under(row.upcast_ref(), &mut texts);
    texts.into_iter().next().unwrap_or_default()
}

type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

/// The preferences window in `locale`, with every reported change recorded.
fn open(
    app_id: &str,
    locale: &'static str,
) -> (gtk4::Application, gtk4::ApplicationWindow, Changes) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.keyboard_sections.{app_id}"));

    let changes: Changes = Rc::default();
    let recorded = Rc::clone(&changes);
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let window = present_preferences(
        &app,
        &PlainLook,
        &model,
        Rc::new(move |change| recorded.borrow_mut().push(change)),
    );
    window.present();
    assert!(wait_until(|| window.is_visible()));
    support::settle_layout();
    (app, window, changes)
}

fn close(app: &gtk4::Application, window: &gtk4::ApplicationWindow) {
    window.destroy();
    for window in app.windows() {
        window.destroy();
    }
    support::settle_layout();
}

/// Gives the keyboard focus to `button` and triggers its `activate` signal,
/// which is what Enter and Space on a focused button emit.
fn activate_by_keyboard(window: &gtk4::ApplicationWindow, button: &gtk4::Button, what: &str) {
    button.grab_focus();
    assert!(
        wait_until(|| gtk4::prelude::RootExt::focus(window).as_ref()
            == Some(button.upcast_ref::<gtk4::Widget>())),
        "{what} takes the keyboard focus"
    );
    button.emit_activate();
}

/// Gives the keyboard focus to the navigation `row` and triggers its `activate`
/// signal, which is what Enter and Space on a focused row emit.
fn activate_row_by_keyboard(window: &gtk4::ApplicationWindow, row: &gtk4::ListBoxRow, what: &str) {
    row.grab_focus();
    assert!(
        wait_until(|| gtk4::prelude::RootExt::focus(window).as_ref()
            == Some(row.upcast_ref::<gtk4::Widget>())),
        "{what} takes the keyboard focus"
    );
    row.emit_activate();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keyboard_traversal_across_all_sections_in_en_and_pt_br() {
    gtk4::test_synced(|| {
        for locale in LOCALES {
            let (app, window, changes) =
                open(&format!("traversal-{}", locale.replace('-', "_")), locale);
            let localizer = Localizer::with_locale(locale);
            let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
            model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                .into_iter()
                .collect();
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = find_stack(&root).expect("the preferences window holds a stack");
            let rows = sidebar_rows(&sidebar(&root));
            // The sidebar lists only the sections the model offers, in table order.
            let offered: Vec<SectionId> = SectionId::all()
                .iter()
                .copied()
                .filter(|section| section.offered(&model))
                .collect();
            assert_eq!(
                rows.len(),
                offered.len(),
                "{locale}: the sidebar lists every offered section"
            );

            // Walk forward, then backward, proving every section can be reached
            // and left purely through keyboard activation without mouse events.
            let order = offered
                .iter()
                .enumerate()
                .chain(offered.iter().enumerate().rev());
            for (index, section) in order {
                let title = section.title(&localizer);
                assert_eq!(
                    row_text(&rows[index]),
                    title,
                    "{locale}: the sidebar row of {} carries the language of the window",
                    section.id()
                );
                activate_row_by_keyboard(&window, &rows[index], &format!("{locale}: {title}"));
                assert!(
                    wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
                    "{locale}: keyboard activation of {title:?} shows the page {}",
                    section.id()
                );
                let page = stack.page(&stack.visible_child().expect("a visible page"));
                assert_eq!(
                    page.title().as_deref(),
                    Some(title.as_str()),
                    "{locale}: the page of {} is named as its navigation entry",
                    section.id()
                );
                let mut texts = Vec::new();
                texts_under(&root, &mut texts);
                assert!(
                    texts.contains(&localizer.text(page_description_id(*section, &model))),
                    "{locale}: the header describes {}",
                    section.id()
                );
            }

            assert!(
                changes.borrow().is_empty(),
                "{locale}: moving between sections reports no change: {:?}",
                changes.borrow()
            );
            close(&app, &window);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keyboard_activation_of_controls_reports_the_matching_change_in_both_languages() {
    gtk4::test_synced(|| {
        for locale in LOCALES {
            let (app, window, changes) =
                open(&format!("activation-{}", locale.replace('-', "_")), locale);
            let localizer = Localizer::with_locale(locale);
            assert_eq!(
                localizer.text(preference_control_id(
                    &PreferencesChange::OpenCustomLayoutsFolder,
                    Default::default(),
                )),
                match locale {
                    "en" => "Layouts folder",
                    "pt-BR" => "Pasta de layouts",
                    _ => unreachable!("locale is from LOCALES"),
                },
                "{locale}: action report name is localized"
            );
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = find_stack(&root).expect("the preferences window holds a stack");
            let rows = sidebar_rows(&sidebar(&root));
            let open_section = |section: SectionId| {
                let row = rows
                    .iter()
                    .find(|row| row.widget_name() == section.id())
                    .expect("the sidebar has a row for the section");
                activate_row_by_keyboard(&window, row, section.id());
                assert!(
                    wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
                    "{locale}: {} opens",
                    section.id()
                );
                support::settle_layout();
            };

            // 1. Keyboard activation on an action row button dispatches
            //    its matching `PreferencesChange` cleanly.
            open_section(SectionId::Layouts);
            // The page folds the group of the custom layouts, closed until the reader opens
            // it: the keyboard reaches the button once the fold is open.
            support::settle_layout();
            let folder_button = find_named(&root, "layouts.custom-layouts-folder")
                .expect("layouts.custom-layouts-folder button exists");
            support::open_fold_of(&folder_button);
            let folder_button = folder_button
                .downcast::<gtk4::Button>()
                .expect("it is a button");
            activate_by_keyboard(&window, &folder_button, "custom layouts folder button");
            assert!(
                wait_until(|| changes
                    .borrow()
                    .contains(&PreferencesChange::OpenCustomLayoutsFolder)),
                "{locale}: activating action button reports OpenCustomLayoutsFolder"
            );
            assert_eq!(
                changes
                    .borrow()
                    .iter()
                    .filter(|change| **change == PreferencesChange::OpenCustomLayoutsFolder)
                    .count(),
                1,
                "{locale}: action button reports change exactly once"
            );

            // 2. Keyboard activation of "Default" in Shortcuts section
            //    dispatches `PreferencesChange::SetShortcut`.
            open_section(SectionId::Shortcuts);
            let shortcut_rows = describe_shortcuts(&localizer);
            let first_shortcut = &shortcut_rows[0];
            // The More menu of the row is a drop-down of the tree: the reader opens it from the
            // keyboard and picks "Restore default".
            let recorder = find_named(&root, &first_shortcut.key)
                .unwrap_or_else(|| panic!("{locale}: the row of the first command is listed"));
            let row = support::ancestors(&recorder)
                .find(|ancestor| ancestor.is::<gtk4::ListBoxRow>())
                .expect("the recorder sits in a row");
            let more = support::find_typed::<gtk4::MenuButton>(&row)
                .unwrap_or_else(|| panic!("{locale}: the row offers a More menu"));
            let restore_text = localizer.text("ui-shortcut-dialog-restore");
            let model = more.menu_model().expect("the More menu has its options");
            let restore_at = (0..model.n_items())
                .find(|at| {
                    model
                        .item_attribute_value(
                            *at,
                            gtk4::gio::MENU_ATTRIBUTE_LABEL,
                            Some(gtk4::glib::VariantTy::STRING),
                        )
                        .and_then(|value| value.str().map(str::to_owned))
                        .is_some_and(|label| label == restore_text)
                })
                .unwrap_or_else(|| panic!("{locale}: the More menu offers Restore default"));
            more.grab_focus();
            more.activate_action("menu.pick", Some(&(restore_at as u32).to_variant()))
                .expect("menu.pick activates");
            support::settle_layout();

            assert!(
                changes.borrow().iter().any(|change| matches!(
                    change,
                    PreferencesChange::SetShortcut {
                        shortcut,
                        accelerator
                    } if *shortcut == first_shortcut.action && *accelerator == first_shortcut.accelerator
                )),
                "{locale}: confirming the default dispatches SetShortcut"
            );

            // 3. Mnemonic link: the row title label is set as the language control's
            //    mnemonic widget. No label uses underline, so this checks the link
            //    only, not Alt+key navigation.
            open_section(SectionId::Application);
            let language_control = find_named(&root, "application.language")
                .expect("the language selector is anchored in Application section");
            let mut labels = Vec::new();
            collect_labels(&root, &mut labels);
            let linked: Vec<_> = labels
                .iter()
                .filter(|label| {
                    label.mnemonic_widget().is_some_and(|linked| {
                        linked == language_control || language_control.is_ancestor(&linked)
                    })
                })
                .collect();
            assert_eq!(
                linked.len(),
                1,
                "{locale}: exactly one label carries the language control as its mnemonic"
            );
            assert_eq!(
                linked[0].text().as_str(),
                localizer.text("ui-label-language"),
                "{locale}: the label linked for mnemonic is the row's title"
            );

            close(&app, &window);
        }
    });
}
