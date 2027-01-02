// SPDX-License-Identifier: GPL-3.0-or-later
//! Xfce's owner-hosted picker and rule editor stay inside 430x780 and 1120x780 owners, with
//! light/dark tests for containment, modal input, action reachability and focus return.
//!
//! The `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_window dialog_fit_430::`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesChange;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;

use support::{settle, wait_until};

/// The preferences window mapped at 430x780 on `section`, settled for its sheet.
fn owner_430(section: &str, id: &str) -> support::OpenPreferences {
    let open = support::OpenPreferences::builder(Rc::new(PlainLook::xfce()))
        .id(id)
        .locale("en")
        .size(430, 780)
        .open();
    open.window.present();
    support::section_stack(open.window.upcast_ref()).set_visible_child_name(section);
    settle();
    assert!(
        wait_until(|| open.window.is_mapped()),
        "the 430x780 owner maps"
    );
    open
}
pub(crate) fn owner_at(section: &str, id: &str, width: i32) -> support::OpenPreferences {
    let open = support::OpenPreferences::builder(Rc::new(PlainLook::xfce()))
        .id(id)
        .locale("en")
        .size(width, 780)
        .open();
    open.window.present();
    support::section_stack(open.window.upcast_ref()).set_visible_child_name(section);
    settle();
    assert!(
        wait_until(|| open.window.is_mapped()),
        "the {width}x780 owner maps"
    );
    open
}

pub(crate) struct SchemeRestore<'a> {
    settings: &'a gtk4::Settings,
    interface_scheme: Option<gtk4::glib::Value>,
    prefer_dark: bool,
}

impl<'a> SchemeRestore<'a> {
    pub(crate) fn new(settings: &'a gtk4::Settings) -> Self {
        Self {
            settings,
            interface_scheme: settings
                .find_property("gtk-interface-color-scheme")
                .map(|_| settings.property_value("gtk-interface-color-scheme")),
            prefer_dark: settings.is_gtk_application_prefer_dark_theme(),
        }
    }
}

impl Drop for SchemeRestore<'_> {
    fn drop(&mut self) {
        if let Some(value) = &self.interface_scheme {
            self.settings
                .set_property_from_value("gtk-interface-color-scheme", value);
        } else {
            self.settings
                .set_gtk_application_prefer_dark_theme(self.prefer_dark);
        }
    }
}

pub(crate) fn set_scheme(settings: &gtk4::Settings, dark: bool) {
    let Some(property) = settings.find_property("gtk-interface-color-scheme") else {
        settings.set_gtk_application_prefer_dark_theme(dark);
        return;
    };
    let value = gtk4::glib::EnumClass::with_type(property.value_type())
        .unwrap()
        .to_value(if dark { 2 } else { 3 })
        .expect("enum value");
    settings.set_property_from_value("gtk-interface-color-scheme", &value);
}

/// The visible sheet over `owner`, either hosted by its overlay or in a transient window.
fn sheet_over(owner: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    support::find_present(owner.upcast_ref(), SHEET_LAYER_NAME).or_else(|| {
        let owned: gtk4::Window = owner.clone().upcast();
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
            .find(|dialog| {
                dialog.widget_name() == SHEET_LAYER_NAME
                    && dialog.is_visible()
                    && dialog.transient_for() == Some(owned.clone())
            })
            .map(|dialog| dialog.upcast())
    })
}

fn descendants(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

/// The scrolled form inside `dialog`.
fn scrolled_in(dialog: &gtk4::Widget) -> gtk4::ScrolledWindow {
    support::find_typed(dialog.upcast_ref()).expect("the dialog scrolls its form")
}

/// The catalog grids inside `dialog`: the family card lines of the add sheet.
fn grids_in(dialog: &gtk4::Widget) -> Vec<gtk4::FlowBox> {
    descendants(dialog.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::FlowBox>().ok())
        .collect()
}

/// The catalog cards inside `dialog`.
fn catalog_cards(dialog: &gtk4::Widget) -> Vec<gtk4::Widget> {
    descendants(dialog.upcast_ref())
        .into_iter()
        .filter(|widget| widget.has_css_class("tessera-catalog-card"))
        .collect()
}

fn english(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_add_sheet_is_modal_inside_xfce_owners_at_both_sizes_and_schemes() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _scheme_restore = SchemeRestore::new(&settings);
        for (width, dark) in [(430, false), (430, true), (1120, false), (1120, true)] {
            set_scheme(&settings, dark);
            let id = format!(
                "dialogFit{width}Picker{}",
                if dark { "Dark" } else { "Light" }
            );
            let open = owner_at("layouts", &id, width);
            let add = support::button_labelled(
                open.window.upcast_ref(),
                &english("ui-layouts-add-layout"),
            );
            add.grab_focus();
            add.emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_some()),
                "the add sheet opens"
            );
            let layer = support::find_present(open.window.upcast_ref(), SHEET_LAYER_NAME)
                .expect("the add sheet is embedded in its owner");
            assert!(wait_until(|| layer.is_mapped()), "the add sheet maps");
            settle();
            assert!(
                layer.width() <= open.window.width() && layer.height() <= open.window.height(),
                "the owner layer ({}x{}) stays inside its window ({}x{})",
                layer.width(),
                layer.height(),
                open.window.width(),
                open.window.height()
            );
            assert!(
                !add.is_sensitive(),
                "owner input is disabled while the modal sheet is open"
            );
            // A small screen gives the owner less than it asks for, and its opener can lie partly
            // or wholly below the edge: press where the opener shows under the sheet.
            let owner = open.window.upcast_ref::<gtk4::Widget>();
            let sheet = layer
                .compute_bounds(owner)
                .expect("the sheet is in its owner");
            let opener = add
                .compute_bounds(owner)
                .expect("the opener is in its owner");
            let sizes = format!(
                "owner {width}x780 asked, {}x{} given, sheet {sheet:?}, opener {opener:?}",
                owner.width(),
                owner.height()
            );
            let point = opener.intersection(&sheet).unwrap_or(sheet).center();
            let (x, y) = (f64::from(point.x()), f64::from(point.y()));
            assert!(
                owner.contains(x, y),
                "({x}, {y}) lies in the owner: {sizes}"
            );
            let hit = owner.pick(x, y, gtk4::PickFlags::DEFAULT);
            assert!(
                hit.as_ref()
                    .is_some_and(|hit| *hit == layer || hit.is_ancestor(&layer)),
                "the sheet takes the pointer at ({x}, {y}), not {hit:?}: {sizes}"
            );
            support::press_key(
                &layer,
                gtk4::gdk::Key::Escape,
                gtk4::gdk::ModifierType::empty(),
            );
            assert!(
                wait_until(|| sheet_over(&open.window).is_none()),
                "Escape closes the sheet"
            );
            assert!(add.is_sensitive(), "owner input is restored after close");
            assert!(
                support::focus_is_inside(&open.window, &add),
                "focus returns to the opener"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "Escape does not change the cycle"
            );
            open.window.destroy();
            settle();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_gallery_fits_in_both_owner_sizes_and_schemes() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _restore = SchemeRestore::new(&settings);
        for (width, dark) in [(430, false), (430, true), (1120, false), (1120, true)] {
            set_scheme(&settings, dark);
            let open = owner_at("layouts", &format!("galleryMatrix{width}{dark}"), width);
            support::button_labelled(open.window.upcast_ref(), &english("ui-layouts-add-layout"))
                .emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_some()),
                "gallery opens"
            );
            let dialog = sheet_over(&open.window).expect("gallery");
            assert!(wait_until(|| dialog.is_mapped()), "gallery maps");
            settle();
            let across = scrolled_in(&dialog).hadjustment();
            assert!(
                across.upper() <= across.page_size() + 1.0,
                "{width}px dark={dark}: gallery overflows"
            );
            let grids = grids_in(&dialog);
            assert!(!grids.is_empty(), "gallery has grids");
            assert!(!catalog_cards(&dialog).is_empty(), "gallery has cards");
            for grid in grids {
                assert!(
                    wait_until(|| grid.width() > 0),
                    "{width}px dark={dark}: grid is allocated"
                );
                for card in descendants(grid.upcast_ref())
                    .into_iter()
                    .filter(|w| w.has_css_class("tessera-catalog-card"))
                {
                    let bounds = card.compute_bounds(&grid).expect("card in grid");
                    assert!(
                        bounds.x() >= -1.0
                            && bounds.x() + bounds.width() <= grid.width() as f32 + 1.0,
                        "{width}px dark={dark}: card overflows its grid"
                    );
                }
            }
            open.window.destroy();
            settle();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_gallery_reflows_instead_of_scrolling_sideways() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = owner_430("layouts", "dialogFit430Gallery");
        support::button_labelled(open.window.upcast_ref(), &english("ui-layouts-add-layout"))
            .emit_clicked();
        assert!(
            wait_until(|| sheet_over(&open.window).is_some()),
            "the add sheet opens"
        );
        let dialog = sheet_over(&open.window).expect("the add sheet opens");
        assert!(wait_until(|| dialog.is_mapped()), "the add sheet maps");
        settle();

        // The content, not the scrollbar: no column may need room past the viewport.
        let scrolled = scrolled_in(&dialog);
        let across = scrolled.hadjustment();
        let cards = catalog_cards(&dialog);
        let last = cards.last().expect("the gallery lists choices");
        let down = scrolled.vadjustment();
        let content = scrolled
            .child()
            .and_then(|viewport| viewport.first_child())
            .expect("the viewport holds the gallery content");
        let widths = || {
            let grids: Vec<_> = grids_in(&dialog)
                .iter()
                .map(|grid| {
                    (
                        grid.width(),
                        grid.column_spacing(),
                        grid.max_children_per_line(),
                    )
                })
                .collect();
            let cards: Vec<_> = cards.iter().map(|card| card.width()).collect();
            format!(
                "page {}px, gallery {}px, grids (width, gap, max columns) {grids:?}, card widths {cards:?}px",
                across.page_size(),
                content.width()
            )
        };
        assert!(
            across.upper() <= across.page_size() + 1.0,
            "the gallery fits its viewport without sideways scrolling: upper {}, {}",
            across.upper(),
            widths()
        );
        // The actual grid allocation: every card ends inside its own line.
        for grid in grids_in(&dialog) {
            for card in descendants(grid.upcast_ref())
                .into_iter()
                .filter(|widget| widget.has_css_class("tessera-catalog-card"))
            {
                let bounds = card.compute_bounds(&grid).expect("a card inside its grid");
                assert!(
                    f64::from(bounds.x() + bounds.width()) <= f64::from(grid.width()) + 1.0,
                    "no card bleeds past its line in the {}px grid, {}",
                    grid.width(),
                    widths()
                );
            }
        }

        // Scroll the last gallery choice into the viewport before activating it.
        let bounds = last
            .compute_bounds(&content)
            .expect("the last card is in the content");
        let (start, end) = (
            f64::from(bounds.y()),
            f64::from(bounds.y() + bounds.height()),
        );
        assert!(
            end > down.page_size(),
            "the last choice starts below the fold, {}",
            widths()
        );
        down.set_value(end - down.page_size());
        settle();
        let (top, bottom) = (down.value(), down.value() + down.page_size());
        assert!(
            start >= top - 1.0 && end <= bottom + 1.0,
            "last card {start}..{end} lies inside the scrolled viewport {top}..{bottom}, upper {}, {}",
            down.upper(),
            widths()
        );

        // Pressing it is the end of the reach: the layout joins the cycle.
        let before = open.changes.borrow().len();
        last.observe_controllers()
            .into_iter()
            .flatten()
            .find_map(|controller| controller.downcast::<gtk4::GestureClick>().ok())
            .expect("a catalog card takes a press")
            .emit_by_name::<()>("released", &[&1_i32, &0.0_f64, &0.0_f64]);
        settle();
        assert!(
            sheet_over(&open.window).is_none(),
            "choosing a layout closes the sheet"
        );
        assert!(
            open.changes.borrow().len() == before + 1
                && matches!(
                    open.changes.borrow().last(),
                    Some(PreferencesChange::SetLayoutCycle(_))
                ),
            "choosing a layout sends one cycle change: {:?}",
            open.changes.borrow()
        );
        open.window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rule_editor_actions_stay_within_reach_for_xfce_owner_variants() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _scheme_restore = SchemeRestore::new(&settings);
        for (width, dark) in [(430, false), (430, true), (1120, false), (1120, true)] {
            set_scheme(&settings, dark);
            let id = format!(
                "dialogFit{width}Editor{}",
                if dark { "Dark" } else { "Light" }
            );
            let open = owner_at("rules", &id, width);
            support::named::<gtk4::Button>(
                open.window.upcast_ref(),
                &support::rules_node(&["new"]),
            )
            .emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_some()),
                "the rule editor opens"
            );
            let dialog = sheet_over(&open.window).expect("the rule editor opens");
            assert!(wait_until(|| dialog.is_mapped()), "the rule editor maps");
            settle();
            assert!(
                dialog.width() <= open.window.width() && dialog.height() <= open.window.height(),
                "the editor ({}x{}) stays inside its owner ({}x{})",
                dialog.width(),
                dialog.height(),
                open.window.width(),
                open.window.height()
            );

            let save =
                support::button_labelled(dialog.upcast_ref(), &english("ui-rule-editor-save"));
            let cancel =
                support::button_labelled(dialog.upcast_ref(), &english("ui-rule-editor-cancel"));
            assert!(
                save.is_mapped() && cancel.is_mapped(),
                "Save and Cancel show while the editor is open"
            );
            support::find_typed::<gtk4::Entry>(dialog.upcast_ref())
                .expect("the editor has its application field")
                .set_text("firefox");
            settle();
            assert!(
                save.is_sensitive(),
                "the application makes the rule complete"
            );
            save.emit_clicked();
            settle();
            assert!(
                sheet_over(&open.window).is_none(),
                "Save takes the editor away"
            );
            assert_eq!(
                open.changes.borrow().len(),
                1,
                "Save sends one change: {:?}",
                open.changes.borrow()
            );
            open.window.destroy();
            settle();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rule_editor_keeps_its_core_close_action_in_the_owner_sheet() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _scheme_restore = SchemeRestore::new(&settings);
        for (width, dark) in [(430, false), (430, true), (1120, false), (1120, true)] {
            set_scheme(&settings, dark);
            let id = format!(
                "dialogFit{width}EditorClose{}",
                if dark { "Dark" } else { "Light" }
            );
            let open = owner_at("rules", &id, width);
            let new_rule = support::named::<gtk4::Button>(
                open.window.upcast_ref(),
                &support::rules_node(&["new"]),
            );
            new_rule.grab_focus();
            let owner_default: gtk4::Widget = new_rule.clone().upcast();
            open.window.set_default_widget(Some(&owner_default));
            new_rule.emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_some()),
                "the rule editor opens"
            );
            let layer = support::find_present(open.window.upcast_ref(), SHEET_LAYER_NAME)
                .expect("the rule editor is embedded in its owner");
            assert!(wait_until(|| layer.is_mapped()), "the rule editor maps");
            settle();
            assert!(
                !new_rule.is_sensitive(),
                "owner input is disabled while the editor is open"
            );
            assert!(
                wait_until(|| {
                    new_rule
                        .compute_bounds(&open.window)
                        .and_then(|bounds| {
                            open.window.pick(
                                f64::from(bounds.x() + bounds.width() / 2.0),
                                f64::from(bounds.y() + bounds.height() / 2.0),
                                gtk4::PickFlags::DEFAULT,
                            )
                        })
                        .is_some_and(|widget| widget == layer || widget.is_ancestor(&layer))
                }),
                "pointer input over New Rule is intercepted by the modal sheet"
            );
            open.window.set_visible(false);
            assert!(
                wait_until(|| sheet_over(&open.window).is_none()),
                "hiding the owner closes the rule editor"
            );
            settle();
            assert!(
                new_rule.is_sensitive(),
                "owner input is restored after hide"
            );
            assert!(
                open.window.default_widget().as_ref() == Some(&owner_default),
                "the owner's default widget is restored after hide"
            );
            open.window.present();
            assert!(wait_until(|| open.window.is_mapped()), "the owner remaps");
            new_rule.emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_some()),
                "the rule editor reopens after the owner is shown again"
            );
            let layer = support::find_present(open.window.upcast_ref(), SHEET_LAYER_NAME)
                .expect("the reopened rule editor is embedded in its owner");
            assert!(
                !new_rule.is_sensitive(),
                "owner input is disabled while the reopened editor is open"
            );
            let close = support::named::<gtk4::Button>(&layer, "rules.editor.close");
            assert!(
                wait_until(|| close.is_mapped()),
                "the core close action maps again"
            );
            close.emit_clicked();
            assert!(
                wait_until(|| sheet_over(&open.window).is_none()),
                "the reopened editor closes with its core close action"
            );
            assert!(
                new_rule.is_sensitive(),
                "owner input is restored after close"
            );
            assert!(
                open.window.default_widget().as_ref() == Some(&owner_default),
                "the owner's default widget is restored after close"
            );
            assert!(
                support::focus_is_inside(&open.window, &new_rule),
                "closing returns focus to the rule editor opener"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "closing does not save a rule"
            );
            open.window.destroy();
            settle();
        }
    });
}
