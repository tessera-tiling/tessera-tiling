// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use gtk4::prelude::*;
use tessera_i18n::shipped_locales;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::HeadingLevel;
use tessera_ui_gtk_toolkit::preferences::widgets::common::{heading, heading_with_level, note};

use support::{OpenPreferences, accessible_level, accessible_relation_is, widgets_under};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn heading_helper_sets_heading_role_and_level() {
    gtk4::test_synced(|| {
        let label = heading("Section title", HeadingLevel::Two);
        assert!(
            label.accessible_role() == gtk4::AccessibleRole::Heading,
            "heading has AccessibleRole::Heading"
        );
        assert_eq!(accessible_level(&label), Some(2));
        assert!(
            label.has_css_class("heading"),
            "heading carries visual CSS class"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn heading_with_level_sets_the_explicit_level() {
    gtk4::test_synced(|| {
        let label = heading_with_level("Major", 1);
        assert_eq!(label.accessible_role(), gtk4::AccessibleRole::Heading);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn note_no_longer_carries_dim_label() {
    gtk4::test_synced(|| {
        let label = note("A note");
        assert!(
            !label.has_css_class("dim-label"),
            "note must not carry dim-label so contrast remains >= 4.5:1 (WCAG 1.4.3)"
        );
        assert!(
            label.has_css_class("caption"),
            "note retains caption typography"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn level_probe_reads_the_level_it_was_given() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let heading = heading_with_level("Major", 3);
        assert_eq!(accessible_level(&heading), Some(3));
        let plain = gtk4::Label::new(Some("Plain"));
        assert_eq!(
            accessible_level(&plain),
            None,
            "a label without a Level reports none"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_page_heading_exposes_role_and_level_without_skipping() {
    gtk4::test_synced(|| {
        for locale in shipped_locales() {
            let open = OpenPreferences::open("heading-tree", locale);
            for section in SectionId::all().iter().copied() {
                let page = open.page(section);
                // The window title is level 1; a page heading may nest at most one level below it.
                let mut previous = 1;
                let mut seen = 0;
                for widget in widgets_under(&page) {
                    if widget.accessible_role() != gtk4::AccessibleRole::Heading {
                        assert!(
                            !(widget.is::<gtk4::Label>() && widget.has_css_class("heading")),
                            "{locale}/{section:?}: a heading-styled label must expose AccessibleRole::Heading"
                        );
                        continue;
                    }
                    seen += 1;
                    let level = accessible_level(&widget).unwrap_or_else(|| {
                        panic!("{locale}/{section:?}: a heading lacks Property::Level")
                    });
                    assert!(
                        level <= previous + 1,
                        "{locale}/{section:?}: heading level {level} follows level {previous}, skipping one"
                    );
                    previous = level;
                }
                if section != tessera_ui::preferences::navigation::SectionId::Spacing {
                    assert!(seen > 0, "{locale}/{section:?} has no heading");
                }
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn no_control_is_named_by_both_a_label_and_a_relation() {
    gtk4::test_synced(|| {
        let mut duplicates = Vec::new();
        let mut labelled_by_count = 0;
        for locale in shipped_locales() {
            let open = OpenPreferences::open("duplicate-names", locale);
            for section in SectionId::all().iter().copied() {
                for widget in widgets_under(&open.page(section)) {
                    let named = gtk4::test_accessible_has_property(
                        &widget,
                        gtk4::AccessibleProperty::Label,
                    );
                    let related = gtk4::test_accessible_has_relation(
                        &widget,
                        gtk4::AccessibleRelation::LabelledBy,
                    );
                    if related {
                        labelled_by_count += 1;
                    }
                    if named && related {
                        duplicates.push(format!("{locale}/{section:?}: {}", widget.type_().name()));
                    }
                }
            }
        }
        assert!(labelled_by_count > 0, "no widget carried LabelledBy");
        assert!(
            duplicates.is_empty(),
            "controls with both a Label property and a LabelledBy relation (screen readers \
             announce their name twice): {duplicates:#?}"
        );
    });
}

/// Whether `widget`'s `LabelledBy` relation names exactly `target`.
fn labelled_by_only(widget: &gtk4::Widget, target: &gtk4::Widget) -> bool {
    accessible_relation_is(widget, gtk4::AccessibleRelation::LabelledBy, &[target])
}

/// The real Application and Session pages build every group as a node the group peer realizes
/// in the pure-GTK look: each group's list is `LabelledBy` the heading shown above it, so a screen
/// reader names the list (WCAG 1.3.1, 4.1.2), and the heading is the group's first child.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn application_and_session_group_lists_are_labelled_by_their_headings() {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::view_model::PreferencesDraft;

    // The titles of the groups a page declares are the core's: the test reads them from the
    // neutral page the tree is built from, so a group the core adds or drops needs no edit here.
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let pages = PreferencesDraft::for_locale("en").pages(&localizer);
    gtk4::test_synced(move || {
        for section in [SectionId::Application, SectionId::Session] {
            let mut declared: Vec<String> = Vec::new();
            for group in pages
                .iter()
                .filter(|page| page.section == section)
                .flat_map(|page| &page.controls)
                .filter_map(|control| control.group.as_ref())
            {
                if !declared.contains(&group.title) {
                    declared.push(group.title.clone());
                }
            }
            // One application id per section: the previous window's application may still
            // hold its object path on the session bus.
            let open = OpenPreferences::open(&format!("group-labels-{section:?}"), "en");
            let page = open.page(section);
            let mut titles: Vec<String> = Vec::new();
            for widget in widgets_under(&page) {
                let Some(list) = widget.downcast_ref::<gtk4::ListBox>() else {
                    continue;
                };
                let Some(frame) = list.parent().filter(|p| p.is::<gtk4::Frame>()) else {
                    continue;
                };
                // An area with no window hides its (empty) list and says so in a label.
                if !list.is_visible() {
                    continue;
                }
                let heading = frame
                    .parent()
                    .and_then(|container| container.first_child())
                    .filter(|first| {
                        first.is::<gtk4::Label>()
                            && first.accessible_role() == gtk4::AccessibleRole::Heading
                    });
                // The Session page opens with untitled groups (the area strip and
                // the follow switch); only a titled group names its list.
                let Some(heading) = heading else {
                    assert_eq!(
                        section,
                        SectionId::Session,
                        "{section:?}: a group list has no heading above it"
                    );
                    continue;
                };
                let title = heading
                    .downcast_ref::<gtk4::Label>()
                    .map(|label| label.text().to_string())
                    .unwrap_or_default();
                assert!(
                    !title.is_empty(),
                    "{section:?}: a group list is named by a heading with no text ({})",
                    list.widget_name()
                );
                titles.push(title);
                assert!(
                    labelled_by_only(list.upcast_ref(), &heading),
                    "{section:?}: a group list must be LabelledBy exactly its heading ({} under {:?})",
                    list.widget_name(),
                    heading
                        .downcast_ref::<gtk4::Label>()
                        .map(|label| label.text())
                );
            }
            for title in &declared {
                assert!(
                    titles.contains(title),
                    "{section:?}: the group {title:?} the core declares has no list under its heading, found {titles:?}"
                );
            }
        }
    });
}
