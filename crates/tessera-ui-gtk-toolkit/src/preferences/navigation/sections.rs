// SPDX-License-Identifier: GPL-3.0-or-later
//! The section list: focus, selection, group headers, row content and the search results.

use super::*;

/// The widget that takes the keyboard focus in a navigation row: a section row
/// is the stop itself; a search result row is not focusable and holds its button.
pub(super) fn focus_target(row: &gtk4::ListBoxRow) -> Option<gtk4::Widget> {
    if row.is_focusable() {
        return Some(row.clone().upcast());
    }
    row.child().filter(|child| child.is::<gtk4::Button>())
}

/// Highlights the row of `section` in the section list.
pub(super) fn select_section(list: &gtk4::ListBox, section: SectionId) {
    let mut index = 0;
    while let Some(row) = list.row_at_index(index) {
        let selected = row.widget_name().as_str() == section.id();
        if selected {
            list.select_row(Some(&row));
        }
        if let Some(icon) = row.child().and_then(|content| content.first_child()) {
            icon.queue_draw();
        }
        row.update_state(&[gtk4::accessible::State::Selected(Some(selected))]);
        index += 1;
    }
}

/// The index of the row of `list` that holds the keyboard focus, if any.
pub(super) fn focused_row_index(list: &gtk4::ListBox) -> Option<i32> {
    let mut index = 0i32;
    let mut child = list.first_child();

    while let Some(widget) = child {
        if let Some(row) = widget.downcast_ref::<gtk4::ListBoxRow>() {
            if focus_target(row).is_some_and(|target| target.is_focus()) {
                return Some(index);
            }
            index += 1;
        }
        child = widget.next_sibling();
    }
    None
}

/// Redraws the list with the sections of every group.
pub(super) fn render_sections(
    list: &gtk4::ListBox,
    localizer: &Localizer,
    active: SectionId,
    design: Design,
) {
    list.remove_all();
    // One Tab stop for the whole list: the arrows move between the rows.
    list.set_tab_behavior(gtk4::ListTabBehavior::Item);

    for section in SectionId::all().iter().copied() {
        let row = gtk4::ListBoxRow::builder()
            .activatable(true)
            .selectable(true)
            .focusable(true)
            .height_request(px(GnomeHig.metric(Measure::NavRowHeight)))
            .child(&nav_row_content(section, localizer, design))
            .name(section.id())
            .build();
        // The row is the accessible object: its title is its one name, set explicitly so the
        // name does not depend on how GTK derives a row's name from its content.
        row.update_property(&[gtk4::accessible::Property::Label(&section.title(localizer))]);

        list.append(&row);
    }
    select_section(list, active);
}

/// Gives each row the header the shared navigation rows put before it: the title of the group
/// it opens, or the line that sets the untitled last group apart. `set_header` only takes
/// effect from the list's header function: set anywhere else the label is never parented and
/// the group titles render blank. A row that names no section (a search result) gets none.
pub(super) fn install_group_headers(
    list: &gtk4::ListBox,
    localizer: &Rc<Localizer>,
    design: tessera_ui::Design,
) {
    let section_of = |row: &gtk4::ListBoxRow| SectionId::from_id(&row.widget_name());
    let localizer = Rc::clone(localizer);
    list.set_header_func(move |row, before| {
        let Some(section) = section_of(row) else {
            row.set_header(gtk4::Widget::NONE);
            return;
        };
        let sections: Vec<SectionId> = before
            .and_then(section_of)
            .into_iter()
            .chain([section])
            .collect();
        let rows = navigation_rows(&sections);
        let header = rows.len().checked_sub(2).map(|at| rows[at]);
        match header {
            Some(NavRow::Caption(group)) => {
                let title = group.title(&localizer);
                let current = row.header().and_downcast::<gtk4::Label>();
                if current.is_none_or(|label| label.text() != title) {
                    row.set_header(Some(&create_group_header(&title)));
                }
            }
            Some(NavRow::Separator) => {
                let rule =
                    tessera_ui::toolkit::drawn::DrawnValues::for_design(design).sidebar_separator;
                let line = row
                    .header()
                    .and_downcast::<gtk4::Separator>()
                    .unwrap_or_else(|| {
                        let line = gtk4::Separator::new(gtk4::Orientation::Horizontal);
                        line.set_accessible_role(gtk4::AccessibleRole::Presentation);
                        row.set_header(Some(&line));
                        line
                    });
                // The core measures both gaps from the line to the rows. They belong to the line:
                // a gap put inside the row under it makes that row's name taller than the others.
                line.set_margin_top(i32::try_from(rule.gap_above).unwrap_or(0));
                line.set_margin_bottom(i32::try_from(rule.gap_below).unwrap_or(0));
                line.set_margin_start(i32::try_from(rule.inset).unwrap_or(0));
                line.set_margin_end(i32::try_from(rule.inset).unwrap_or(0));
            }
            Some(NavRow::Item(_)) | None => row.set_header(gtk4::Widget::NONE),
        }
    });
}

/// Builds a group header label with native GTK styling. A `Label` itself, not a
/// `Box` around it: a `Box` set as a `ListBoxRow` header emits a `Gtk-CRITICAL`
/// (`gtk_root_get_focus`) when the window is first shown.
pub(super) fn create_group_header(title: &str) -> gtk4::Label {
    let label = gtk4::Label::builder()
        .label(title)
        .xalign(0.0)
        .accessible_role(gtk4::AccessibleRole::Heading)
        .build();
    label.add_css_class("caption");
    label.add_css_class("heading");
    label.add_css_class("tessera-group-title");
    label.update_property(&[gtk4::accessible::Property::Level(3)]);
    label
}

/// Builds the content of one section row: its symbol and its title.
///
/// The row itself is the focus stop, the activation target and the accessible
/// object, so it carries the section title as its only accessible name.
pub(super) fn nav_row_content(
    section: SectionId,
    localizer: &Localizer,
    design: Design,
) -> gtk4::Box {
    let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, gap(Spacing::Tight));
    row_box.set_margin_top(gap(Spacing::Tight));
    row_box.set_margin_bottom(gap(Spacing::Tight));
    // No side margin: the row's own CSS margin and the theme's padding are the inset, and the
    // name gets the room they leave inside the sidebar (WCAG 1.4.4: no name loses its end).

    if matches!(section, SectionId::Contributed(_)) {
        let icon = gtk4::Image::from_icon_name(section.icon_name());
        icon.set_icon_size(gtk4::IconSize::Normal);
        icon.set_accessible_role(gtk4::AccessibleRole::Presentation);
        row_box.append(&icon);
    } else {
        use tessera_ui::EnvironmentAppearance;
        use tessera_ui::preview::artwork::SymbolPictureContext;
        use tessera_ui::toolkit::component::{NodeKind, NodeState, Symbol, TreeNode};
        use tessera_ui::toolkit::drawn::DrawnValues;
        use tessera_ui::toolkit::factory::{Position, ResolvedNode};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::Rect;
        use tessera_ui::toolkit::names::ColorScheme;

        let side = GnomeHig.metric(Measure::NavIconSize);
        let tree = TreeNode::new(
            NodeId::root(Surface::Preferences).child(section.id()),
            NodeKind::NavItem,
        )
        .with_symbol(Symbol::Section(section));
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: side,
                height: side,
            }),
            localizer,
            Rc::new(DrawnValues::for_design(design)),
        );
        let icon = gtk4::DrawingArea::builder()
            .content_width(px(side))
            .content_height(px(side))
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        icon.set_draw_func(move |area, cr, width, height| {
            let mut node = node.clone();
            node.state = NodeState::Checked(
                area.ancestor(gtk4::ListBoxRow::static_type())
                    .and_downcast::<gtk4::ListBoxRow>()
                    .is_some_and(|row| row.is_selected()),
            );
            let scheme = if crate::preferences::style::is_dark(area) {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
            let context = SymbolPictureContext::of(
                &node,
                &crate::preferences::style::GtkThemePalette,
                scheme,
                crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
                design,
                area.direction() == gtk4::TextDirection::Rtl,
                f64::from(area.scale_factor()),
                &GnomeHig,
            );
            if let Some(image) = node
                .symbol_picture(context)
                .and_then(|picture| picture.raster())
                && let Some(surface) = crate::preferences::pictures::artwork_surface(
                    image.width,
                    image.height,
                    image.rgba,
                )
            {
                crate::preferences::pictures::draw_artwork_surface(
                    cr,
                    &surface,
                    f64::from(width),
                    f64::from(height),
                );
            }
        });
        row_box.append(&icon);
    }

    // One line inside the `NavRowHeight` row: a name wider than the sidebar
    // ends in an ellipsis, so no section makes its row taller than the others. The label keeps
    // the whole name as its text, which is the row's accessible name (WCAG 1.4.4).
    let title = section.title(localizer);
    let text = gtk4::Label::new(Some(&title));
    // A name the sidebar cuts is still read whole: by the pointer here, by the row's accessible
    // name for a screen reader.
    text.set_tooltip_text(Some(&title));
    text.set_xalign(0.0);
    text.set_hexpand(true);
    text.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    row_box.append(&text);
    // The count pill of the row, hidden until `NavigationShell::set_badges` gives it a text and
    // the class of its level. The title expands, so the pill ends the row.
    let badge = gtk4::Label::new(None);
    // The selected row inks its name, not the badge, which keeps the colour of its level.
    badge.add_css_class("tessera-nav-badge");
    badge.set_visible(false);
    row_box.append(&badge);
    row_box
}

/// Redraws the results list with the search results and shows it.
pub(super) fn render_results(
    list: &gtk4::ListBox,
    localizer: &Localizer,
    hits: &[SearchMatch],
    on_result: &Rc<dyn Fn(&SearchEntry)>,
) {
    list.remove_all();
    // A result is a button inside a non-focusable row: GTK walks them with Tab.
    list.set_tab_behavior(gtk4::ListTabBehavior::All);

    if hits.is_empty() {
        // One paragraph: the verdict and the way on.
        let empty = gtk4::Label::new(Some(&SearchPresentation::no_results(localizer)));
        empty.set_xalign(0.0);
        empty.set_wrap(true);
        empty.add_css_class("dim-label");
        empty.add_css_class("caption");
        empty.set_margin_top(gap(Spacing::Tight));
        empty.set_margin_bottom(gap(Spacing::Tight));
        empty.set_margin_start(gap(Spacing::Related));
        empty.set_margin_end(gap(Spacing::Related));
        list.append(&empty);
        list.set_visible(true);
        return;
    }

    for hit in hits {
        let entry = hit.entry.clone();

        let button = gtk4::Button::new();
        button.set_halign(gtk4::Align::Fill);
        button.set_hexpand(true);
        button.add_css_class("flat");

        // One line: the label on the left, its page small and grey on
        // the right.
        let row_box = gtk4::Box::new(gtk4::Orientation::Horizontal, gap(Spacing::Related));
        row_box.set_margin_start(gap(Spacing::Tight));
        row_box.set_margin_end(gap(Spacing::Tight));

        let text = gtk4::Label::new(Some(&entry.label));
        text.set_xalign(0.0);
        text.set_hexpand(true);
        text.set_wrap(true);
        // A word wider than the sidebar breaks across lines instead of being cut:
        // results that share a prefix stay apart (WCAG 1.4.4, 2.4.6).
        text.set_wrap_mode(gtk4::pango::WrapMode::Word);
        text.set_max_width_chars(chars(Measure::SearchLabelChars));
        row_box.append(&text);

        let where_label = gtk4::Label::new(Some(&entry.section.title(localizer)));
        where_label.set_xalign(1.0);
        // Wraps like the label: a long page name is read whole at a large text scale
        // (WCAG 1.4.4).
        where_label.set_wrap(true);
        where_label.set_wrap_mode(gtk4::pango::WrapMode::Word);
        where_label.set_max_width_chars(chars(Measure::SearchPlaceChars));
        where_label.add_css_class("caption");
        where_label.add_css_class("dim-label");
        row_box.append(&where_label);

        button.set_child(Some(&row_box));
        button.update_property(&[gtk4::accessible::Property::Label(&entry.label)]);
        // The section is the result's description: the catalog repeats labels
        // across sections ("Language" in General and in About) (WCAG 2.4.6).
        set_description(&button, &where_label);

        let handler = Rc::clone(on_result);
        let target = entry.clone();
        let row = gtk4::ListBoxRow::builder()
            .activatable(false)
            .selectable(false)
            .focusable(false)
            .child(&button)
            .build();
        button.connect_clicked(move |_| handler(&target));

        list.append(&row);
    }
    // Opening the popup measures the list immediately, so populate it first.
    list.set_visible(true);
}
