// SPDX-License-Identifier: GPL-3.0-or-later
//! The accessible names of the preference controls: a row's visible title is
//! the one name of its control, its explanation describes the control and
//! never names it, and a decorative glyph is no part of any name.
//!
//! The relations are read through GTK's test accessors, because gtk4-rs has
//! no public reader for them. Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y accessible_names::`.

use crate::support;

use std::collections::BTreeMap;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::{preferences::show_section, present_preferences};

use crate::support::{
    accessible_has_property, accessible_property_text, accessible_relation_is,
    accessible_relation_targets, collect_labels, looks, named_by_visible_title, settle, walk,
};

fn open(
    style: &str,
    look: &dyn tessera_ui_gtk_toolkit::preferences::GtkLook,
    id: &str,
    locale: &str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    open_on(None, style, look, id, locale)
}

/// Like [`open`], on `section` when given: the window realizes only the page it shows, so a
/// control that lives on one page is found there.
fn open_on(
    section: Option<SectionId>,
    style: &str,
    look: &dyn tessera_ui_gtk_toolkit::preferences::GtkLook,
    id: &str,
    locale: &str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_accessible_names.{id}.{style}.{}",
        locale.replace('-', "_")
    ));
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    if let Some(section) = section {
        model.active_tab = section;
    }
    let window = present_preferences(&app, look, &model, Rc::new(|_| {}));
    window.present();
    settle();
    for section in SectionId::all().iter().copied() {
        tessera_ui_gtk_toolkit::preferences::show_section(&window, section);
        settle();
    }
    tessera_ui_gtk_toolkit::preferences::show_section(&window, model.active_tab);
    settle();

    (app, window)
}

/// Whether `control` has a `Label` property of its own.
fn has_label_property(control: &gtk4::Widget) -> bool {
    accessible_has_property(control, gtk4::AccessibleProperty::Label)
}

/// The `Label` property of `control`, as stored, when it has one.
fn label_property(control: &gtk4::Widget) -> Option<String> {
    accessible_property_text(control, gtk4::AccessibleProperty::Label)
}

/// The addresses of the targets of the `LabelledBy` relation of `control`.
fn labelled_by_targets(control: &gtk4::Widget) -> Vec<usize> {
    accessible_relation_targets(control, gtk4::AccessibleRelation::LabelledBy).unwrap_or_default()
}

/// The addresses of the targets of the `DescribedBy` relation of `control`.
fn described_by_targets(control: &gtk4::Widget) -> Vec<usize> {
    accessible_relation_targets(control, gtk4::AccessibleRelation::DescribedBy).unwrap_or_default()
}

/// Every widget under `root`, by the address of its accessible object.
fn widgets_by_address(root: &gtk4::Widget) -> BTreeMap<usize, gtk4::Widget> {
    let mut all = BTreeMap::new();
    walk(root, &mut |widget| {
        all.insert(widget.as_ptr() as usize, widget.clone());
    });
    all
}

/// The text a widget gives a label that points at it: a `Label` text, else its
/// own accessible name.
fn text_of_target(target: &gtk4::Widget) -> String {
    match target.downcast_ref::<gtk4::Label>() {
        Some(label) => label.text().to_string(),
        None => label_property(target).unwrap_or_default(),
    }
}

/// The labels that name `control` through its `LabelledBy` relation.
fn naming_labels(root: &gtk4::Widget, control: &gtk4::Widget) -> Vec<(gtk4::Widget, String)> {
    let by_address = widgets_by_address(root);
    labelled_by_targets(control)
        .into_iter()
        .filter_map(|address| {
            let widget = by_address.get(&address)?;
            let text = text_of_target(widget);
            Some((widget.clone(), text))
        })
        .collect()
}

/// The labels that describe `control` through its `DescribedBy` relation.
fn describing_labels(root: &gtk4::Widget, control: &gtk4::Widget) -> Vec<(gtk4::Widget, String)> {
    let by_address = widgets_by_address(root);
    described_by_targets(control)
        .into_iter()
        .filter_map(|address| {
            let widget = by_address.get(&address)?;
            let text = text_of_target(widget);
            Some((widget.clone(), text))
        })
        .collect()
}

/// The accessible name of `control`, as a reader composes it: the `Label`
/// property of its own, else the text of the labels that name it.
fn accessible_name(root: &gtk4::Widget, control: &gtk4::Widget) -> Option<String> {
    if let Some(text) = label_property(control).filter(|text| !text.trim().is_empty()) {
        return Some(text);
    }
    let named = naming_labels(root, control)
        .into_iter()
        .map(|(_, text)| text)
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if named.trim().is_empty() {
        None
    } else {
        Some(named)
    }
}

/// Whether `control` is described by exactly `labels`.
fn described_by(control: &gtk4::Widget, labels: &[gtk4::Label]) -> bool {
    let targets: Vec<&gtk4::Widget> = labels.iter().map(|label| label.upcast_ref()).collect();
    accessible_relation_is(control, gtk4::AccessibleRelation::DescribedBy, &targets)
}

/// The title label of the row of `control` (the label whose mnemonic target it
/// is) and the explanation labels under it.
fn row_labels(
    root: &gtk4::Widget,
    control: &gtk4::Widget,
) -> Option<(gtk4::Label, Vec<gtk4::Label>)> {
    let mut labels = Vec::new();
    collect_labels(root, &mut labels);
    let title = labels
        .into_iter()
        .find(|label| label.mnemonic_widget().as_ref() == Some(control))?;
    let mut notes = Vec::new();
    let mut sibling = title.next_sibling();
    while let Some(widget) = sibling {
        if let Some(note) = widget.downcast_ref::<gtk4::Label>() {
            notes.push(note.clone());
        }
        sibling = widget.next_sibling();
    }

    Some((title, notes))
}

/// Every control of type `T` under the window, the section search aside.
fn controls<T: IsA<gtk4::Widget>>(window: &gtk4::ApplicationWindow) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(window.upcast_ref(), &mut |widget| {
        if widget.is::<T>() && !widget.is::<gtk4::SearchEntry>() && !widget.is::<gtk4::Text>() {
            found.push(widget.clone());
        }
    });
    found
}

/// Every widget under the window whose GType is named `name`: libadwaita's rows are no typed
/// class of this crate.
fn controls_named(window: &gtk4::ApplicationWindow, name: &str) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(window.upcast_ref(), &mut |widget| {
        if widget.type_().name() == name {
            found.push(widget.clone());
        }
    });
    found
}

/// Every control of the kind is named: the row's visible title names it, or it
/// carries an accessible name of its own.
///
/// No control is skipped: one without any name at all fails the test.
fn assert_named_by_title(style: &str, window: &gtk4::ApplicationWindow, found: &[gtk4::Widget]) {
    let root = window.upcast_ref::<gtk4::Widget>();
    assert!(
        !found.is_empty(),
        "the {style} window has controls of the kind"
    );
    for control in found {
        let name = accessible_name(root, control);
        assert!(
            name.is_some(),
            "{} ({}) has no accessible name",
            control.widget_name(),
            control.type_().name()
        );
        // Where the row names the control by a visible title, that title is the
        // one name the control has.
        if let Some((title, _)) = row_labels(root, control) {
            let text = title.text().to_string();
            assert!(
                named_by_visible_title(root, control, &text),
                "{} is named by its title {text:?}",
                control.widget_name()
            );
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_switch_is_labelled_by_its_visible_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) = open(style, look.as_ref(), "switch", "en");
            assert_named_by_title(style, &window, &controls::<gtk4::Switch>(&window));
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_choice_is_labelled_by_its_visible_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            // The choices live on the Application page. The plain look draws them as drop-downs,
            // libadwaita as combo rows.
            let (_app, window) = open_on(
                Some(SectionId::Application),
                style,
                look.as_ref(),
                "choice",
                "en",
            );
            let choices = if style == "adwaita" {
                controls_named(&window, "AdwComboRow")
            } else {
                controls::<gtk4::DropDown>(&window)
            };
            assert_named_by_title(style, &window, &choices);
            window.destroy();
        }
    });
}

/// A number drawn as a box alone keeps the unit drawn beside it for a reader: the unit opens
/// the box's description, and the row's visible title still names the box.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_box_only_number_is_described_by_its_unit_and_named_by_its_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) =
                open_on(Some(SectionId::Layouts), style, look.as_ref(), "unit", "en");
            let root = window.upcast_ref::<gtk4::Widget>();
            let control = support::find_named(root, "layouts.resize-interval")
                .expect("the resize step is anchored in the Layouts tab");
            let description =
                accessible_property_text(&control, gtk4::AccessibleProperty::Description)
                    .unwrap_or_default();
            assert!(
                description.starts_with('%'),
                "{style}: the resize step is described by its unit: {description:?}"
            );
            let title = Localizer::with_locale("en").text("ui-label-window-resize-interval");
            assert!(
                named_by_visible_title(root, &control, &title),
                "{style}: the resize step is named by its visible title {title:?}"
            );
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn help_text_describes_the_control_and_never_names_it() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) = open(style, look.as_ref(), "description", "en");
            assert!(show_section(&window, SectionId::Spacing));
            settle();
            let root = window.upcast_ref::<gtk4::Widget>();
            let mut explained = 0;
            for control in controls::<gtk4::Switch>(&window)
                .into_iter()
                .chain(controls::<gtk4::DropDown>(&window))
                .chain(controls::<gtk4::Entry>(&window))
            {
                let name = accessible_name(root, &control).unwrap_or_default();
                let explanations = describing_labels(root, &control)
                    .into_iter()
                    .map(|(_, text)| text)
                    .filter(|text| !text.trim().is_empty())
                    .collect::<Vec<_>>();
                if explanations.is_empty() {
                    continue;
                }
                explained += 1;
                // The explanation describes the control; it never names it.
                for explanation in &explanations {
                    assert_ne!(
                        name,
                        *explanation,
                        "{}: the explanation is not the name",
                        control.widget_name()
                    );
                }
                // Where the row has a title and notes under it, the control is
                // described by exactly those notes and carries no name of its own.
                if let Some((_, notes)) = row_labels(root, &control) {
                    if notes.is_empty() {
                        continue;
                    }
                    assert!(
                        !has_label_property(&control),
                        "{}: the explanation is not the name",
                        control.widget_name()
                    );
                    assert!(
                        described_by(&control, &notes),
                        "{}: described by its explanation {:?}",
                        control.widget_name(),
                        notes.iter().map(|note| note.text()).collect::<Vec<_>>()
                    );
                }
            }
            assert!(
                explained > 0,
                "the {style} window has controls with an explanation"
            );
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_text_field_has_a_name() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) = open(style, look.as_ref(), "entry", "en");
            let root = window.upcast_ref::<gtk4::Widget>();
            // Plain GTK edits text in entries; libadwaita in entry rows. Both are editables.
            let entries = controls::<gtk4::Editable>(&window);
            assert!(!entries.is_empty(), "the {style} window has text fields");
            for entry in entries {
                assert!(
                    accessible_name(root, &entry).is_some(),
                    "{} has an accessible name",
                    entry.widget_name()
                );
            }
            window.destroy();
        }
    });
}

/// The product name is the title of the sidebar's own bar; the list draws no masthead and no
/// decorative glyph before it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_brand_is_the_title_of_the_side_bar_and_no_glyph_draws_before_it() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let localizer = support::en_localizer();
            let (_app, window) = open(style, look.as_ref(), "brand", "en");
            let mut labels = Vec::new();
            collect_labels(window.upcast_ref(), &mut labels);

            assert!(
                labels
                    .iter()
                    .all(|label| !label.text().contains('\u{25e7}')),
                "the {style} window draws no brand glyph"
            );
            assert!(
                labels
                    .iter()
                    .any(|label| label.text().as_str() == localizer.text("ui-nav-brand")),
                "the {style} window names the product in the sidebar's bar"
            );
            window.destroy();
        }
    });
}

/// The mark of the About page stands beside the name of the application, so it is decoration: a
/// screen reader must not meet a picture without a name.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_mark_is_hidden_from_assistive_technology() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) =
                open_on(Some(SectionId::About), style, look.as_ref(), "mark", "en");
            let mut marks = Vec::new();
            walk(window.upcast_ref(), &mut |widget| {
                if widget.has_css_class("tessera-about-mark") {
                    marks.push(widget.clone());
                }
            });
            assert!(!marks.is_empty(), "the {style} window draws the mark");
            for mark in marks {
                let picture = mark
                    .parent()
                    .and_then(|over| over.first_child())
                    .expect("the icon lies over the picture");
                assert_eq!(
                    picture.accessible_role(),
                    gtk4::AccessibleRole::Presentation,
                    "the {style} mark is hidden from assistive technology"
                );
            }
            window.destroy();
        }
    });
}

/// A layout preview sits beside its layout's name, so the tree marks it decorative and a
/// library keeps it out of the accessibility tree; only the diagrams are named pictures.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_preview_is_decorative_and_hidden_from_assistive_technology() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) = open(style, look.as_ref(), "preview", "en");
            let mut previews = Vec::new();
            let mut diagrams = Vec::new();
            walk(window.upcast_ref(), &mut |widget| {
                // A row diagram and the Appearance spacing picture are named by their label
                // alone and stay in the tree.
                if widget.has_css_class("row-diagram") || widget.has_css_class("spacing-preview") {
                    diagrams.push(widget.clone());
                } else if widget.has_css_class("tessera-preview") {
                    previews.push(widget.clone());
                }
            });
            assert!(!previews.is_empty(), "the window draws a layout preview");
            assert!(
                !diagrams.is_empty(),
                "the window draws the mouse row diagrams"
            );
            for diagram in &diagrams {
                assert!(has_label_property(diagram), "an illustration has a name");
            }
            for preview in previews {
                assert_eq!(
                    preview.accessible_role(),
                    gtk4::AccessibleRole::Presentation,
                    "the {style} layout preview is hidden from assistive technology"
                );
            }
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn navigation_items_have_one_name() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_app, window) = open(style, look.as_ref(), "navigation", "en");
            let rows = support::sidebar_rows(&support::sidebar(window.upcast_ref()));
            assert!(!rows.is_empty(), "the sidebar lists the sections");
            for row in rows {
                let row = row.upcast::<gtk4::Widget>();
                assert!(
                    has_label_property(&row),
                    "a sidebar row has the name of its section"
                );
                assert!(
                    row.tooltip_text().is_none(),
                    "a sidebar row has no tooltip that would repeat its name"
                );
            }
            window.destroy();
        }
    });
}
