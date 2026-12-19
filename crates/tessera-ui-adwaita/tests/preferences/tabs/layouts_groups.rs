// SPDX-License-Identifier: GPL-3.0-or-later
use gtk4::prelude::*;

use super::refused_choices::{looks, model, settle};

/// The headings of the Layouts groups, as catalog ids.
const HEADINGS: &[&str] = &[
    "ui-section-layouts-cycle",
    "ui-section-layouts-initial",
    "ui-layouts-where-title",
    "ui-section-layouts-new-windows",
    "ui-section-layouts-capacity",
    "ui-section-layouts-custom",
];

/// The control ids of the core that sit on the Layouts page next to the `layouts.` anchors.
const CORE_CONTROLS: &[&str] = &[
    "workspaces.per-workspace-layouts",
    "session.arrangement",
    "tiling.layout",
    "general.restore-layouts",
];

/// The groups in order, as the core's tree names them: the page, the gallery and the resize
/// interval of the cycle,
/// where to use, the initial choice with the layout suggestions and their two widths, then the three open behavior groups with the controls
/// they show (new windows, limits, and the custom-layouts folder).
const EXPECTED: &[&str] = &[
    "layouts.page",
    "heading: Your cycle",
    "layouts.gallery",
    "layouts.resize-interval",
    "heading: Where to use",
    "workspaces.per-workspace-layouts",
    "session.arrangement",
    "layouts.table",
    "layouts.workspace-layout-0",
    "layouts.workspace-layout-1",
    "heading: On startup",
    "tiling.layout",
    "general.restore-layouts",
    "layouts.suggestions-switch",
    "layouts.centered-max-width",
    "layouts.adaptive-min-column",
    "heading: New windows and adjustments",
    "layouts.new-windows-to-main",
    "heading: When windows do not fit",
    "layouts.min-width",
    "layouts.min-height",
    "layouts.max-count",
    "layouts.overflow-policy",
    "layouts.overflow-hud-warning",
    "heading: Custom layouts",
    "layouts.custom-layouts-folder",
];

/// Every heading and anchor `keep` accepts under `root`, depth first.
fn walk(
    root: &gtk4::Widget,
    headings: &[String],
    keep: &dyn Fn(&str) -> bool,
    found: &mut Vec<String>,
) {
    let name = root.widget_name();
    if keep(&name) {
        found.push(name.to_string());
    }
    if let Some(label) = root.downcast_ref::<gtk4::Label>()
        && headings.iter().any(|heading| *heading == label.text())
    {
        found.push(format!("heading: {}", label.text()));
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        walk(&widget, headings, keep, found);
        child = widget.next_sibling();
    }
}

/// What the preferences window of each look holds that `keep` accepts,
/// with the headings of `heading_ids`.
fn groups_found(
    id: &str,
    heading_ids: &[&str],
    keep: &dyn Fn(&str) -> bool,
) -> Vec<(String, Vec<String>)> {
    gtk4::init().expect("GTK display is available");
    let localizer = crate::support::en_localizer();
    let headings = heading_ids
        .iter()
        .map(|id| localizer.text(id))
        .collect::<Vec<_>>();
    let mut all = Vec::new();
    for (style, look) in looks() {
        let app = crate::support::application(format!("app.tesseratiling.test.{id}.{style}"));
        crate::support::configure_with_snapshot(&app, look, model(), model, |_| Ok(()));
        app.activate_action("preferences", None);
        settle();
        let windows = app.windows();
        assert_eq!(windows.len(), 1, "exactly one preferences window is open");
        let window = windows[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("preferences window is an ApplicationWindow");
        for section in tessera_ui::SectionId::all().iter().copied() {
            tessera_ui_gtk_toolkit::preferences::show_section(&window, section);
            settle();
        }
        tessera_ui_gtk_toolkit::preferences::show_section(&window, tessera_ui::SectionId::Layouts);
        settle();

        let mut found = Vec::new();
        walk(window.upcast_ref(), &headings, keep, &mut found);
        all.push((style.to_string(), found));

        for window in app.windows() {
            window.destroy();
        }
    }
    all
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layouts_tab_keeps_its_groups_in_order() {
    crate::support::synced(|| {
        for (style, found) in groups_found("layouts_groups", HEADINGS, &|name| {
            // A knob's slider is part of its control; each look nests it differently.
            (name.starts_with("layouts.") && !name.ends_with("-slider"))
                || CORE_CONTROLS.contains(&name)
        }) {
            assert_eq!(found, EXPECTED, "{style}");
        }
    })
}

/// The assignment form is gone: workspace rules are cards of the Rules
/// list, added and edited in the rule editor, so no page keeps a second
/// list or form of them, and the heading of that group is not drawn.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn no_page_keeps_a_second_list_or_form_of_the_workspace_rules() {
    crate::support::synced(|| {
        for (style, found) in groups_found(
            "assignment_gone",
            &["ui-label-workspace-assignments"],
            &|name| {
                // Only the Rules list's own cards may carry the core row key (`...#<title>`): the
                // page names a card by the id of its node.
                let rules_card = name.contains("/page:rules/") && name.contains('#');
                (name.contains("assignment-") && !rules_card)
                    || name == "layouts.workspace-assignments"
                    || name == "rules.workspace-assignments"
            },
        ) {
            assert!(found.is_empty(), "{style}: still drawn: {found:?}");
        }
    })
}
