// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::NodeKind;

use super::common::{GALLERY_URL, gallery_model, open_panel};

/// The position of the heading row titled `title` on page `page`.
fn heading_row(open: &OpenWindow, page: usize, title: &str) -> usize {
    open.state
        .rows_of(page)
        .iter()
        .position(|row| row.kind == NodeKind::Group && row.title == title)
        .unwrap_or_else(|| panic!("no heading titled {title:?} on page {page}"))
}

/// The positions of the rows under the heading at `heading`, up to the next heading.
fn rows_under(open: &OpenWindow, page: usize, heading: usize) -> Vec<usize> {
    let rows = &open.state.rows_of(page);
    (heading + 1..rows.len())
        .take_while(|&row| rows[row].kind != NodeKind::Group)
        .collect()
}

crate::support::qt_tests! {
    /// Writes `px` after the field; the label does not repeat it as "(pixels)".
    fn the_pixel_rows_show_the_unit_after_the_field_not_in_the_label() {
        let open = OpenWindow::open();
        for (section, anchors) in [
            (
                SectionId::Spacing,
                &["spacing.margin-size", "spacing.padding"][..],
            ),
            (
                SectionId::Layouts,
                &["layouts.min-width", "layouts.min-height"][..],
            ),
        ] {
            open.show(section);
            for anchor in anchors {
                let row = open.row(anchor);
                assert!(
                    open.root.type_of(&format!("{row}-unit")).is_some(),
                    "{anchor}: the limits are drawn"
                );
                assert_eq!(
                    open.text(&format!("{row}-unit"), "text"),
                    "px",
                    "{anchor}"
                );
                let title = open.text(&row, "label");
                assert!(!title.contains("pixels"), "{anchor}: {title}");
            }
        }
    }

    /// "When the windows do not fit" is a plain group: its heading is a `GroupHeading` and every
    /// row under it is drawn, a search hit on one of them included.
    fn the_layouts_limits_group_draws_all_its_rows() {
        let open = OpenWindow::open();
        let page = open.show(SectionId::Layouts);
        let heading = heading_row(&open, page, &open.state.text("ui-section-layouts-capacity"));
        assert!(!rows_under(&open, page, heading).is_empty(), "the group holds the limits");
        let new_heading = heading_row(
            &open,
            page,
            &open.state.text("ui-section-layouts-new-windows"),
        );
        assert!(!rows_under(&open, page, new_heading).is_empty(), "the group holds the new-window rows");
        for at in [heading, new_heading] {
            assert_eq!(
                open.root.type_of(&format!("row-{at}")).as_deref(),
                Some("GroupHeading")
            );
        }
        let total = open.state.rows_of(page).len();
        assert_eq!(open.text("layouts-rows", "count"), total.to_string());
        let member = open.row("layouts.min-width");
        assert!(open.root.type_of(&member).is_some(), "{member} is not drawn");

        let index = i32::try_from(page).unwrap();
        assert!(
            open.root
                .invoke_text("selectSection", "layouts.min-width", index)
        );
        support::settle();
        assert!(
            open.root.type_of(&member).is_some(),
            "{member} is not drawn after the hit"
        );
    }

    /// Behavior groups render as visible plain headings with their rows, never fold headers.
    fn behavior_groups_are_open_and_have_plain_headings() {
        let open = OpenWindow::open();
        let page = open.show(SectionId::Layouts);
        let rows = open.state.rows_of(page);
        assert!(
            rows.iter().all(|row| row.kind != NodeKind::Fold),
            "a behavior group is collapsible"
        );
        let groups: Vec<_> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.kind == NodeKind::Group)
            .map(|(at, _)| at)
            .collect();
        assert!(!groups.is_empty(), "the behavior has group headings");
        for at in groups {
            assert_eq!(
                open.root.type_of(&format!("row-{at}")).as_deref(),
                Some("GroupHeading"),
                "group row {at} became collapsible"
            );
        }
        assert_eq!(open.text("layouts-rows", "count"), rows.len().to_string());
    }

    /// The setting rows of the page are Plasma form rows, as on the other pages: the label ends
    /// at 40 % of the row and every control starts in one column beside it.
    fn the_setting_rows_are_form_rows_with_one_control_column() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
                model.custom_layouts = tessera_ui::extension::FeatureGate::Available;
                tessera_ui::preferences::capture::reference(model);
            })
            .open();
        open.show(SectionId::Layouts);
        support::settle();
        let rect = |name: &str| {
            open.root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the page draws no {name}"))
        };
        let limit = open.row("layouts.min-width");
        assert_eq!(open.text(&format!("{limit}-slider"), "visible"), "false");
        assert_eq!(open.text(&format!("{limit}-field"), "visible"), "true");
        let column = rect(&format!("{limit}-controls"))[0];
        for name in [
            limit,
            open.row("layouts.max-count"),
            open.row("layouts.overflow-policy"),
            "layouts-switch-session.arrangement".to_owned(),
            "layouts-custom-folder".to_owned(),
            "layouts-custom-script-foco-central".to_owned(),
        ] {
            let [x, _, width, height] = rect(&name);
            let label = rect(&format!("{name}-label"));
            let controls = rect(&format!("{name}-controls"));
            assert!(
                (0.40..0.45).contains(&((controls[0] - x) / width)),
                "{name}: the control starts at {} of a row {width} wide",
                controls[0] - x
            );
            assert!((controls[0] - column).abs() <= 1.0, "{name}: {controls:?} is off the column {column}");
            assert!(label[0] + label[2] <= controls[0], "{name}: the label ends under its control");
            assert!(controls[3] < height, "{name}: the row has no padding");
        }
        assert!(
            rect("layouts-custom-script-foco-central")[1] < rect("layouts-custom-folder")[1],
            "the folder stands after the scripts in it, as the tree declares them"
        );
    }

    /// In the wide window the cycle list and the detail card sit side by side, never one over
    /// the other.
    fn the_cards_of_the_cycle_sit_side_by_side() {
        let open = OpenWindow::open();
        open.show(SectionId::Layouts);
        let cycle: Vec<_> = open
            .state
            .layouts()
            .entries()
            .iter()
            .filter(|entry| entry.in_cycle)
            .map(|entry| entry.id.key())
            .collect();
        assert!(cycle.len() > 1, "the cycle has layouts to put side by side");
        let at = |object: &str, property: &str| open.number(object, property);
        let gallery_end = at("layouts-gallery", "x") + at("layouts-gallery", "width");
        let gallery_bottom = at("layouts-gallery", "y") + at("layouts-gallery", "height");
        assert!(
            at("layouts-detail", "x") >= gallery_end - 0.5
                && at("layouts-detail", "y") < gallery_bottom - 0.5,
            "the detail card starts at ({}, {}), the gallery ends at ({gallery_end}, {gallery_bottom})",
            at("layouts-detail", "x"),
            at("layouts-detail", "y"),
        );
    }

    /// "Custom layouts" is a plain group: its heading and the button that opens the folder are
    /// always drawn, and the button sends the change the GTK button sends.
    fn the_custom_layouts_group_shows_the_folder_button() {
        let panel = open_panel(GALLERY_URL, gallery_model());
        assert_eq!(
            panel.text("layouts-custom-heading", "title"),
            panel.state.text("ui-section-layouts-custom")
        );
        assert!(panel.visible("layouts-custom-folder"));
        assert_eq!(
            panel.text("layouts-custom-folder", "text"),
            panel.state.text("ui-button-open-custom-layouts-folder")
        );

        panel.click("layouts-custom-folder");
        assert_eq!(
            *panel.changes.borrow(),
            [tessera_ui::preferences::PreferencesChange::OpenCustomLayoutsFolder]
        );
        assert!(
            !panel.visible("layouts-custom-folder-error"),
            "an accepted request shows no refusal"
        );
    }

    /// "Where to use" is one column in the compact window (the name, then the choice under it):
    /// no header of monitor names, one grid column for each row; the wide window has the area
    /// column and one for each monitor.
    fn the_where_table_is_one_column_in_the_compact_window() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.per_workspace_layouts = false;
                model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
                model.arrangement =
                    tessera_ui::preferences::ArrangementChoice::IndependentPerOutput;
            })
            .open();
        open.show(SectionId::Layouts);
        let row = "layouts-where-row-tiling.layout";
        assert_eq!(open.text(row, "columns"), "3", "the area and one for each monitor");
        assert_eq!(open.text("layouts-where-head", "visible"), "true");
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        assert_eq!(open.text("preferences", "compact"), "true");
        assert_eq!(open.text(row, "columns"), "1");
        assert_eq!(open.text("layouts-where-head", "visible"), "false");
        assert!(open.root.set_text("preferences", "compactWidth", "0"));
        support::settle();
        assert_eq!(open.text(row, "columns"), "3");
    }
}
