// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Spacing page holds what used to live in General: the gap between windows, the screen
//! edges, the usable area and the title bars. One distance edits the four screen edges; a
//! configuration that keeps different distances per side is shown whole and read-only.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_appearance`.

use crate::support;

mod edges_order;
mod preview;
mod spacing_preview_width;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::DecorationsSupport;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::spacing::sides_id;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{Margins, PreferencesChange, PreferencesModel};

use support::{
    OpenPreferences, confirm_number, find_named, find_named_as, find_present, find_widget,
    is_shown, looks, open_with_services, settle, show_section, widgets_under,
};

/// An open Spacing page: the window (kept alive), the page and what the window reported.
struct Open {
    window: gtk4::ApplicationWindow,
    page: gtk4::Widget,
    emitted: Rc<RefCell<Vec<PreferencesChange>>>,
    _open: OpenPreferences,
}

/// Opens the Spacing page over `model`. The session keeps the padding it is told to save, so
/// the window reads it back as it does in the app: "adjust each side" off makes the four sides
/// the top one the reader typed, not the one the model started with.
fn open_appearance(
    style: &str,
    look: &Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    model: &PreferencesModel,
) -> Open {
    let session = Rc::new(RefCell::new(model.clone()));
    let held = Rc::clone(&session);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let services = tessera_ui_gtk_toolkit::PreferencesServices::new(
        Rc::new({
            let session = Rc::clone(&session);
            move || session.borrow().clone()
        }),
        Rc::new({
            let changes = Rc::clone(&changes);
            move |change| {
                let mut saved = session.borrow_mut();
                let padding = &mut saved.general.screen_padding;
                match change {
                    PreferencesChange::SetPadding(all) => {
                        *padding = Margins {
                            top: all,
                            right: all,
                            bottom: all,
                            left: all,
                        };
                    }
                    PreferencesChange::SetPaddingSides {
                        top,
                        right,
                        bottom,
                        left,
                    } => {
                        *padding = Margins {
                            top,
                            right,
                            bottom,
                            left,
                        };
                    }
                    _ => {}
                }
                changes.borrow_mut().push(change);
                Ok(())
            }
        }),
    );
    let (app, window) = open_with_services(&format!("spacing.{style}"), look.as_ref(), &services);
    let page = show_section(&window, SectionId::Spacing, style);
    Open {
        window: window.clone(),
        page,
        emitted: Rc::clone(&changes),
        _open: OpenPreferences {
            app,
            window,
            changes,
            model: model.clone(),
            session: held,
        },
    }
}

fn english_model() -> (Localizer, PreferencesModel) {
    let english = crate::support::en_localizer();
    let model = PreferencesModel::from_config(Settings::default(), &english);
    (english, model)
}

/// Whether the row of `field` writes `unit` beside it: an ancestor of the field, below the
/// first one that also holds another row, holds a label with the unit text.
fn row_writes_unit(
    field: &gtk4::Widget,
    unit: &str,
    other_rows: &[&str],
    page: &gtk4::Widget,
) -> bool {
    let others: Vec<gtk4::Widget> = other_rows
        .iter()
        .filter_map(|name| find_named(page, name))
        .collect();
    let mut scope = Some(field.clone());
    while let Some(current) = scope {
        if others
            .iter()
            .any(|other| other.is_ancestor(&current) || current.is_ancestor(other))
        {
            return false;
        }
        let has_unit = find_widget(&current, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.label() == unit)
        })
        .is_some();
        if has_unit {
            return true;
        }
        scope = current.parent();
    }
    false
}

/// The row id of the switch of "Adjust each side": the node the core names ([`sides_id`]) is
/// the control of that row, and the widget carries the id of the row.
pub(super) fn sides_row() -> String {
    sides_id(&NodeId::root(Surface::Preferences))
        .key("row")
        .expect("the sides node is the control of a row")
        .to_string()
}

/// The switch of "Adjust each side": the control anchored where the card of the sides used to be.
fn sides_switch(page: &gtk4::Widget) -> gtk4::Widget {
    find_named(page, &sides_row()).expect("the adjust-each-side switch")
}

/// Whether the switch of "Adjust each side" is on.
fn sides_on(page: &gtk4::Widget) -> bool {
    sides_switch(page).property::<bool>("active")
}

/// The field of the `side` ("top", "right", "bottom", "left"): the plain entry or the libadwaita
/// spin row of the number row of that side.
fn side_field(page: &gtk4::Widget, side: &str) -> gtk4::Widget {
    find_named(page, &format!("spacing.padding-{side}")).expect("the side field")
}

/// The number a side field shows.
fn side_value(field: &gtk4::Widget) -> i32 {
    field
        .downcast_ref::<gtk4::Editable>()
        .expect("the side field is editable")
        .text()
        .parse()
        .expect("the side field shows a number")
}

/// The text of the field of the one distance (the plain entry or the libadwaita spin row).
fn distance_text(page: &gtk4::Widget) -> String {
    find_named(page, ControlId::TilingPadding.id())
        .and_downcast::<gtk4::Editable>()
        .expect("the distance field is editable")
        .text()
        .to_string()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn appearance_holds_margins_borders_and_usable_area() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            // The title-bar choice is offered only where the adapter can hide decorations.
            model.general.decorations_support = DecorationsSupport::Supported { refusals: vec![] };
            let open = open_appearance(style, &look, &model);

            for anchor in [
                // The gap between windows.
                ControlId::OuterMargins.id(),
                ControlId::TilingGap.id(),
                ControlId::SmartMargins.id(),
                // The screen edges.
                ControlId::TilingPadding.id(),
                ControlId::DisablePadding.id(),
                // The usable area.
                ControlId::IgnoreMenuBar.id(),
                // The title bars.
                ControlId::Look.id(),
            ] {
                assert!(
                    find_named(&open.page, anchor).is_some(),
                    "{style}: the appearance page has {anchor}"
                );
            }

            // Nothing of the retired General page is left on the page.
            let mut names = Vec::new();
            names.extend(
                widgets_under(&open.page)
                    .iter()
                    .map(|widget| widget.widget_name().to_string()),
            );
            assert!(
                names.iter().all(|name| !name.starts_with("general.")),
                "{style}: no general.* anchor on the appearance page: {names:?}"
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_single_padding_value_edits_all_sides() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.screen_padding = Margins {
                top: 4,
                right: 4,
                bottom: 4,
                left: 4,
            };
            let open = open_appearance(style, &look, &model);

            let padding =
                find_named(&open.page, ControlId::TilingPadding.id()).expect("the padding field");
            assert!(padding.is_sensitive(), "{style}: one distance is editable");

            confirm_number(&padding, "12");
            assert!(
                open.emitted
                    .borrow()
                    .contains(&PreferencesChange::SetPadding(12)),
                "{style}: 12 + Enter reports SetPadding(12): {:?}",
                open.emitted.borrow()
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adjust_each_side_is_a_switch_between_distance_and_builtin_display() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.screen_padding = Margins {
                top: 4,
                right: 4,
                bottom: 4,
                left: 4,
            };
            let open = open_appearance(style, &look, &model);
            let switch = sides_switch(&open.page);
            assert!(
                switch.find_property("active").is_some(),
                "{style}: the control is a switch"
            );
            let top = |widget: &gtk4::Widget| {
                widget
                    .compute_point(&open.page, &gtk4::graphene::Point::zero())
                    .expect("both are on the page")
                    .y()
            };
            let distance =
                find_named(&open.page, ControlId::TilingPadding.id()).expect("the distance");
            let builtin = find_named(&open.page, ControlId::DisablePadding.id())
                .expect("the built-in switch");
            assert!(
                top(&distance) < top(&switch) && top(&switch) < top(&builtin),
                "{style}: the distance, then adjust each side, then the built-in display"
            );

            // The switch is a state of the screen: flipping it saves nothing.
            switch.set_property("active", true);
            settle();
            assert!(
                open.emitted.borrow().is_empty(),
                "{style}: nothing is saved by turning it on: {:?}",
                open.emitted.borrow()
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adjust_each_side_swaps_the_distance_for_four_fields() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (english, mut model) = english_model();
            model.general.screen_padding = Margins {
                top: 4,
                right: 4,
                bottom: 4,
                left: 4,
            };
            let open = open_appearance(style, &look, &model);
            let sides = ["top", "right", "bottom", "left"];
            let distance =
                find_named(&open.page, ControlId::TilingPadding.id()).expect("the distance");
            assert!(
                !sides_on(&open.page) && is_shown(&distance),
                "{style}: equal sides start with the one distance"
            );
            assert!(
                row_writes_unit(
                    &distance,
                    &english.text("ui-unit-pixels"),
                    &[ControlId::DisablePadding.id(), ControlId::TilingGap.id()],
                    &open.page
                ),
                "{style}: the distance writes its unit"
            );
            for side in sides {
                // The core tree leaves out the rows a page swaps: no side field is drawn while
                // the one distance is.
                assert!(
                    find_present(&open.page, &format!("spacing.padding-{side}")).is_none(),
                    "{style}: the {side} field is not drawn beside the one distance"
                );
            }

            sides_switch(&open.page).set_property("active", true);
            settle();
            assert!(
                find_present(&open.page, ControlId::TilingPadding.id()).is_none(),
                "{style}: the one distance gives way to the fields"
            );
            let title = english.text("ui-label-padding-each-side");
            assert!(
                find_widget(&open.page, &|widget| {
                    is_shown(widget)
                        && widget
                            .downcast_ref::<gtk4::Label>()
                            .is_some_and(|label| label.text() == title)
                })
                .is_some(),
                "{style}: the line is titled \"{title}\""
            );
            for side in sides {
                let field = side_field(&open.page, side);
                assert!(is_shown(field.upcast_ref()), "{style}: the {side} field");
                assert_eq!(side_value(&field), 4, "{style}: the {side} value is copied");
            }
            assert!(
                open.emitted.borrow().is_empty(),
                "{style}: showing the fields saves nothing: {:?}",
                open.emitted.borrow()
            );

            confirm_number(side_field(&open.page, "top").upcast_ref(), "9");
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&PreferencesChange::SetPaddingSides {
                    top: 9,
                    right: 4,
                    bottom: 4,
                    left: 4
                }),
                "{style}: the top field saves the four sides"
            );

            // Back to one distance: the one at the top becomes the four.
            sides_switch(&open.page).set_property("active", false);
            settle();
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&PreferencesChange::SetPadding(9)),
                "{style}: turning it off saves one distance"
            );
            let distance =
                find_named(&open.page, ControlId::TilingPadding.id()).expect("the distance");
            assert!(is_shown(&distance), "{style}: the one distance is back");
            assert_eq!(
                distance_text(&open.page),
                "9",
                "{style}: it shows the distance that holds"
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn different_sides_start_with_the_four_fields_and_no_single_distance() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (english, mut model) = english_model();
            model.general.screen_padding = Margins {
                top: 4,
                right: 8,
                bottom: 4,
                left: 8,
            };
            let open = open_appearance(style, &look, &model);
            assert!(
                sides_on(&open.page),
                "{style}: different sides start with the switch on"
            );
            assert!(
                find_present(&open.page, ControlId::TilingPadding.id()).is_none(),
                "{style}: no single distance is drawn for different sides"
            );
            for (side, value) in [("top", 4), ("right", 8), ("bottom", 4), ("left", 8)] {
                let field = side_field(&open.page, side);
                assert!(is_shown(field.upcast_ref()), "{style}: the {side} field");
                assert_eq!(side_value(&field), value, "{style}: the {side} value");
            }
            let hint = english.text("ui-hint-screen-padding-asymmetric");
            assert!(
                find_widget(&open.page, &|widget| {
                    widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.label() == hint)
                })
                .is_none(),
                "{style}: no banner explains the fields"
            );
            assert!(
                open.emitted.borrow().is_empty(),
                "{style}: opening the page reported nothing: {:?}",
                open.emitted.borrow()
            );

            confirm_number(side_field(&open.page, "top").upcast_ref(), "9");
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&PreferencesChange::SetPaddingSides {
                    top: 9,
                    right: 8,
                    bottom: 4,
                    left: 8
                }),
                "{style}: the top field saves the four sides"
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn margin_has_a_slider_and_a_field_that_write_the_same_key() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.window_margins = true;
            model.general.window_margin_size = 8;
            let open = open_appearance(style, &look, &model);

            let slider = find_named_as::<gtk4::Scale>(
                &open.page,
                &format!("{}-slider", ControlId::TilingGap.id()),
            )
            .expect("the margin slider");
            let field =
                find_named(&open.page, ControlId::TilingGap.id()).expect("the margin field");
            let same = |size| {
                PreferencesChange::SetMargins(Margins {
                    top: size,
                    right: size,
                    bottom: size,
                    left: size,
                })
            };

            slider.set_value(20.0);
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&same(20)),
                "{style}: the slider saves the margin size"
            );
            confirm_number(&field, "30");
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&same(30)),
                "{style}: the field saves the same key"
            );
            assert!(
                (slider.value() - 30.0).abs() < f64::EPSILON,
                "{style}: the slider follows the field"
            );
            open.window.destroy();
        }
    });
}

/// The slider lives inside the row of its field (the field itself in the libadwaita row, the
/// control box beside it in the plain one), not loose under the card.
fn sits_in_the_row_of(slider: &gtk4::Widget, field: &gtk4::Widget) -> bool {
    slider.is_ancestor(field) || (slider.parent().is_some() && slider.parent() == field.parent())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_margin_slider_is_inside_the_margin_row() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.window_margins = true;
            let open = open_appearance(style, &look, &model);
            let slider = find_named(&open.page, &format!("{}-slider", ControlId::TilingGap.id()))
                .expect("slider");
            let field = find_named(&open.page, ControlId::TilingGap.id()).expect("field");
            assert!(
                sits_in_the_row_of(&slider, &field),
                "{style}: the slider is a descendant of the margin row"
            );
            // The core's order: the slider, then the number field.
            let left = |widget: &gtk4::Widget| {
                widget
                    .compute_point(&open.page, &gtk4::graphene::Point::zero())
                    .expect("both are on the page")
                    .x()
            };
            let number = find_widget(&field, &|widget| {
                widget.is::<gtk4::Entry>() || widget.is::<gtk4::SpinButton>()
            })
            .expect("the number field");
            assert!(
                left(&slider) < left(&number),
                "{style}: the slider comes before the number field"
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_padding_row_has_a_slider_and_says_it_is_the_same_on_the_four_sides() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let help = crate::support::en("ui-tooltip-padding");
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.screen_padding = Margins {
                top: 4,
                right: 4,
                bottom: 4,
                left: 4,
            };
            let open = open_appearance(style, &look, &model);
            let slider = find_named_as::<gtk4::Scale>(
                &open.page,
                &format!("{}-slider", ControlId::TilingPadding.id()),
            )
            .expect("the padding slider");
            let field =
                find_named(&open.page, ControlId::TilingPadding.id()).expect("the padding field");
            assert!(
                sits_in_the_row_of(slider.upcast_ref(), &field),
                "{style}: the slider is a descendant of the padding row"
            );
            assert!(
                widgets_under(&open.page).into_iter().any(|widget| widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == help)),
                "{style}: the row says the value is the same on the four sides"
            );

            slider.set_value(30.0);
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&PreferencesChange::SetPadding(30)),
                "{style}: the slider saves the one distance"
            );
            confirm_number(&field, "12");
            assert!(
                (slider.value() - 12.0).abs() < f64::EPSILON,
                "{style}: the slider follows the field"
            );
            open.window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn title_bars_are_two_radios_and_only_the_second_is_explained() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let english = crate::support::en_localizer();
        let keep = english.text("ui-window-decorations-keep");
        let hide = english.text("ui-window-decorations-hide-tiled");
        let help = english.text("ui-window-decorations-hide-tiled-help");
        let radio_named = |page: &gtk4::Widget, label: &str| {
            widgets_under(page)
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::CheckButton>().ok())
                .find(|radio| radio.label().as_deref() == Some(label))
        };
        for (style, look) in looks() {
            let (_, mut model) = english_model();
            model.general.decorations_support = DecorationsSupport::Supported { refusals: vec![] };
            let open = open_appearance(style, &look, &model);

            let first = radio_named(&open.page, &keep).expect("the radio that keeps the bars");
            let second = radio_named(&open.page, &hide).expect("the radio that hides them");
            // The anchor is the node the core names: the group that holds both radios.
            let anchor = find_named(&open.page, ControlId::Look.id()).expect("the anchor");
            assert!(
                first.is_ancestor(&anchor) && second.is_ancestor(&anchor),
                "{style}: the anchor is the group of the two radios"
            );
            assert!(
                first.is_active() && !second.is_active(),
                "{style}: keep is the saved value"
            );

            // The one short explanation sits under the second radio only: the smallest
            // ancestor of a radio that holds the text, before the group holds the other radio.
            let explained = |radio: &gtk4::CheckButton, other: &gtk4::CheckButton| {
                std::iter::successors(radio.parent(), |widget| widget.parent())
                    .take_while(|ancestor| !other.is_ancestor(ancestor))
                    .any(|ancestor| {
                        widgets_under(&ancestor).iter().any(|widget| {
                            widget
                                .downcast_ref::<gtk4::Label>()
                                .is_some_and(|label| label.text() == help)
                        })
                    })
            };
            assert!(
                explained(&second, &first),
                "{style}: the second radio says what it does"
            );
            assert!(
                !explained(&first, &second),
                "{style}: the first radio is not explained"
            );
            assert!(
                widgets_under(&open.page).iter().all(|widget| {
                    widget
                        .downcast_ref::<gtk4::Label>()
                        .is_none_or(|label| !label.text().contains("Alt+drag"))
                }),
                "{style}: the long tooltip text is gone"
            );

            second.set_active(true);
            assert_eq!(
                open.emitted.borrow().last(),
                Some(&PreferencesChange::SetWindowDecorations(
                    tessera_settings::WindowDecorations::HideTiled
                )),
                "{style}: picking the second radio saves hide-tiled"
            );
            open.window.destroy();
        }
    });
}
