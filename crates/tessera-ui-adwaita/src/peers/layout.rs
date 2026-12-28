// SPDX-License-Identifier: GPL-3.0-or-later
//! How a row is laid out: the entries a combo row lists, hidden chrome, filled cards and holders, prefixes, number fit and stacked combo rows.

use super::*;
use tessera_ui::toolkit::layout::{Axis, combo_row_form, fitted_row_axis};

fn gtk_axis(axis: Axis) -> gtk4::Orientation {
    match axis {
        Axis::Vertical => gtk4::Orientation::Vertical,
        Axis::Horizontal => gtk4::Orientation::Horizontal,
    }
}

/// Shows `node` on its libadwaita row: the title, whether the user may act on it, the options
/// of a choice and the value of the node.
///
/// Returns how many entries the row lists before the options of the node: a combo row always
/// has one selected, so a choice with none chosen leads with an entry that names the control
/// (the title), which selects nothing.
pub(super) fn show(row: &gtk4::Widget, node: &ResolvedNode) -> usize {
    let mut offset = 0;
    let title = node.text.as_deref().unwrap_or_default();
    // A number shows its unit beside its value, so the row carries the bare title while the
    // declared name (title with unit) names the row and its fields for a screen reader.
    let name = node
        .accessible_name
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or(title);
    row.set_property("title", title);
    row.set_sensitive(node.enabled);
    // A disabled row tells why: the tooltip is the reason the node gives, and none while enabled.
    row.set_tooltip_text(
        node.disabled_reason
            .as_deref()
            .filter(|reason| !reason.is_empty()),
    );
    match (node.kind, &node.state) {
        (NodeKind::Choice, _) => {
            // A combo row always has one entry selected: a choice with none chosen leads with
            // an entry that names the control, and picking that entry reports nothing.
            let none = node.selected.is_none();
            offset = usize::from(none);
            let mut texts: Vec<&str> = Vec::with_capacity(node.options.len() + offset);
            if none {
                texts.push(title);
            }
            texts.extend(node.options.iter().map(|o| o.text.as_str()));
            // A new model closes the pop-up the reader has open: only new texts make one.
            if !lists(row, &texts) {
                row.set_property("model", gtk4::StringList::new(&texts));
            }
            let at = node.selected.map_or(0, |at| at + offset);
            row.set_property("selected", u32::try_from(at).unwrap_or(0));
        }
        (NodeKind::Switch, NodeState::Checked(on)) => {
            row.set_property("active", *on);
            // The row is named by the declared name once (WCAG 4.1.2), not by its title
            // label too; the switch inside carries the same name, as the spin button of
            // a number row does.
            row.reset_relation(gtk4::AccessibleRelation::LabelledBy);
            row.update_property(&[gtk4::accessible::Property::Label(name)]);
            if let Some(inner) = crate::preferences::widgets::find::<gtk4::Switch>(row) {
                inner.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                inner.update_property(&[gtk4::accessible::Property::Label(name)]);
            }
            if let Some(inner) = crate::preferences::widgets::find::<gtk4::CheckButton>(row) {
                inner.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                inner.update_property(&[gtk4::accessible::Property::Label(name)]);
            }
        }
        (NodeKind::Button, _) => {
            let button = row.property::<Option<gtk4::Widget>>("activatable-widget");
            if let Some(button) = button.and_downcast::<gtk4::Button>() {
                if let Some(label) = button
                    .child()
                    .and_downcast::<gtk4::Box>()
                    .and_then(|content| content.first_child())
                    .and_downcast::<gtk4::Label>()
                {
                    label.set_text(title);
                } else {
                    button.set_label(title);
                }
            }
        }
        (
            NodeKind::Number,
            NodeState::Number(NumberState {
                value,
                low,
                high,
                step,
                draft,
            }),
        ) => {
            let step = f64::from(*step);
            // The slider travels `low..=high`; a value read past `high` shows as it is in the
            // box, the slider resting at the end.
            if let Some(knob) = crate::preferences::widgets::find::<gtk4::Scale>(row) {
                knob.adjustment().configure(
                    f64::from(*value),
                    f64::from(*low),
                    f64::from(*high),
                    step,
                    step,
                    0.0,
                );
                knob.update_property(&[gtk4::accessible::Property::Label(name)]);
            }
            // The box takes any number a `u32` holds, so a value typed past the range reaches
            // the tree, which refuses it with the reason of the control.
            row.property::<gtk4::Adjustment>("adjustment").configure(
                f64::from(*value),
                f64::from(*low),
                f64::from(tessera_ui::toolkit::component::NumberState::BOX_HIGH),
                step,
                step,
                0.0,
            );
            // What the reader typed and the page did not take stays in the box until they
            // correct it or leave with Escape, which rebuilds the tree without it.
            if let (Some(draft), Some(text)) =
                (draft.as_deref(), row.dynamic_cast_ref::<gtk4::Editable>())
            {
                text.set_text(draft);
            }
            // The row is named by the declared name once (WCAG 4.1.2), not by its title
            // label too; the spin button of the row speaks through the same name, as does the
            // text it shows, or a unit row would keep the bare title where the declared name
            // carries the unit.
            row.reset_relation(gtk4::AccessibleRelation::LabelledBy);
            row.update_property(&[gtk4::accessible::Property::Label(name)]);
            if let Some(spin) = crate::preferences::widgets::find::<gtk4::SpinButton>(row) {
                // The row names the spin button once: a template labelled-by would name it
                // again, by a title label the row replaced.
                spin.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                spin.update_property(&[gtk4::accessible::Property::Label(name)]);
                let mut child = spin.first_child();
                while let Some(widget) = child {
                    if widget.is::<gtk4::Text>() {
                        widget.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                        widget.update_property(&[gtk4::accessible::Property::Label(name)]);
                    }
                    child = widget.next_sibling();
                }
            }
        }
        (NodeKind::Entry, NodeState::Text(text)) => {
            // An unchanged text keeps the caret where the user left it.
            if row.property::<String>("text") != *text {
                row.set_property("text", text.as_str());
            }
            // The row is named by the declared name once (WCAG 4.1.2), not by its title
            // label too; the text field carries the name itself, as the spin button of a
            // number row does.
            row.reset_relation(gtk4::AccessibleRelation::LabelledBy);
            row.update_property(&[gtk4::accessible::Property::Label(name)]);
            if let Some(field) = crate::preferences::widgets::find::<gtk4::Text>(row)
                .map(|text| text.upcast::<gtk4::Widget>())
                .or_else(|| {
                    crate::preferences::widgets::find::<gtk4::Entry>(row)
                        .map(|entry| entry.upcast::<gtk4::Widget>())
                })
            {
                field.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                field.update_property(&[gtk4::accessible::Property::Label(name)]);
            }
        }
        _ => {}
    }
    offset
}

/// Whether the combo row `row` lists `texts` already.
pub(super) fn lists(row: &gtk4::Widget, texts: &[&str]) -> bool {
    row.property::<Option<gtk4::StringList>>("model")
        .is_some_and(|list| {
            (0..list.n_items())
                .map(|at| list.string(at))
                .eq(texts.iter().map(|text| Some((*text).into())))
        })
}

/// The whole number the box of a number row shows: the values are whole numbers in
/// `0..=u32::MAX`, so the cast loses nothing.
pub(super) fn whole(value: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let value = value.round() as u32;
    value
}

/// Whether the choice `node` sits in the row of a list: the row of a list is a `GtkListBox`,
/// and a combo row has no place in it, so the pop-up of such a row is the plain drop-down.
pub(super) fn in_list_row(gtk: &GtkFactory, node: &ResolvedNode) -> bool {
    let mut current = node.parent.clone();
    while let Some(id) = current {
        let Some((kind, parent)) = gtk.placement_of(&id) else {
            return false;
        };
        if kind == NodeKind::ListRow {
            return parent
                .as_ref()
                .is_some_and(|list| matches!(gtk.placement_of(list), Some((NodeKind::List, _))));
        }
        current = parent;
    }
    false
}

/// Whether `node` is the `control` of a list row: the one control that row is titled for, which
/// libadwaita draws as the row itself. The other controls of a row are drawn where they sit.
pub(super) fn is_row_control(node: &ResolvedNode) -> bool {
    node.parent
        .as_ref()
        .is_some_and(|parent| parent.key("row").is_some() && parent.child("control") == node.id)
}

/// Whether `node` is the `value` of a list row: the fact a row states at the end of its line.
pub(super) fn is_row_value(node: &ResolvedNode) -> bool {
    node.parent
        .as_ref()
        .is_some_and(|parent| parent.key("row").is_some() && parent.child("value") == node.id)
}

/// Hides the plain `ListRow` title when an `Adw*Row` fills its control slot inside a `Card`
/// (`Slots::Flow`), so the title appears once while `below` keeps `Feedback` visible. The pictures of the row
/// (`link.prefixes`) stay: `Link::show` moves them into the prefix box of the libadwaita row.
pub(super) fn hide_row_chrome(list_row: &gtk4::Widget, link: &Link) {
    // The rule a ruled row prepends is not the line.
    let Some(line_box) =
        std::iter::successors(list_row.first_child(), |widget| widget.next_sibling())
            .find_map(|widget| widget.downcast::<gtk4::Box>().ok())
    else {
        return;
    };
    link.line.set(Some(line_box.upcast_ref()));
    let content = line_box.last_child();
    let mut child = line_box.first_child();
    while let Some(node) = child {
        let next = node.next_sibling();
        let picture = link
            .prefixes
            .borrow()
            .iter()
            .any(|prefix| prefix.upgrade().as_ref() == Some(&node));
        if Some(&node) != content.as_ref() && !picture {
            node.set_visible(false);
        }
        child = next;
    }
    if let Some(content) = content {
        content.set_hexpand(true);
        content.set_halign(gtk4::Align::Fill);
    }
}

/// Widens a libadwaita row to the card it sits in. The GTK `ListRow` keeps its control slot
/// end-aligned and at its natural width, so the row drawn there is a box inside the card
/// instead of the row of the card; the row, its list and the holders up to the card's line
/// fill instead. A row the card flows inline (an action row beside its note) keeps its flow
/// width.
pub(super) fn fill_card(row: &gtk4::Widget) {
    row.set_hexpand(true);
    row.set_halign(gtk4::Align::Fill);
    // The layout pass that runs after the peers end-aligns the slot again: the holders are
    // widened on the first frame, once the tree is final.
    if row.parent().is_some() {
        fill_holders(row);
    }
    row.add_tick_callback(|row, _| {
        fill_holders(row);
        glib::ControlFlow::Break
    });
}

/// The lists and boxes between a row and the line of its card fill the width of that line.
pub(super) fn fill_holders(row: &gtk4::Widget) {
    let mut chain = Vec::new();
    let mut above = row.parent();
    for _ in 0..3 {
        let Some(widget) = above else {
            break;
        };
        if widget.is::<gtk4::FlowBoxChild>() {
            return;
        }
        chain.push(widget.clone());
        above = widget.parent();
    }
    for widget in chain {
        widget.set_hexpand(true);
        widget.set_halign(gtk4::Align::Fill);
        pin_fill(&widget);
    }
}

/// Marks an enclosing `.tessera-drawn-card` as a row-hosted card so its padding and inner list
/// chrome collapse to the single `Adw*Row` inside it.
///
/// The card keeps the mark only while such a row is still in it: a row the tree removes leaves
/// the card as a fresh build of what remains would draw it.
pub(super) fn mark_row_card(row: &gtk4::Widget) {
    row.add_css_class(CARD_ROW_CLASS);
    let find_card = |row: &gtk4::Widget| -> bool {
        let mut above = row.parent();
        for _ in 0..8 {
            let Some(widget) = above else {
                break;
            };
            if widget.has_css_class("tessera-drawn-card") {
                widget.add_css_class("tessera-row-card");
                let card = widget.downgrade();
                row.connect_unrealize(move |_| {
                    let card = card.clone();
                    // The removed row is gone from the card once the removal has run.
                    glib::idle_add_local_once(move || {
                        if let Some(card) = card.upgrade()
                            && find_widget_where::<gtk4::Widget>(&card, &|held| {
                                held.has_css_class(CARD_ROW_CLASS) && held.root().is_some()
                            })
                            .is_none()
                        {
                            card.remove_css_class("tessera-row-card");
                        }
                    });
                });
                return true;
            }
            above = widget.parent();
        }
        false
    };
    if !find_card(row) {
        row.add_tick_callback(move |row, _| {
            let _ = find_card(row);
            glib::ControlFlow::Break
        });
    }
}

/// Shows the prefix box of a libadwaita row only while it holds a visible child: an empty visible
/// box still takes one header spacing, which pushes the title 12 px in from the card edge.
pub(super) fn fit_prefixes(row: &gtk4::Widget) {
    if let Some(prefixes) = find_widget_where::<gtk4::Box>(row, &|b| b.has_css_class("prefixes")) {
        let mut child = prefixes.first_child();
        let mut any = false;
        while let Some(current) = child {
            any |= current.get_visible();
            child = current.next_sibling();
        }
        prefixes.set_visible(any);
    }
}

/// Keeps `widget` filling its parent, with no margin: the libadwaita row pads itself. The layout
/// pass of the tree end-aligns the slot of a row and pads its line again each time it lays the
/// row out (a patch, a change of form), after the first frame widened and unpadded it.
pub(super) fn pin_fill(widget: &gtk4::Widget) {
    const PINNED: &str = "tessera-pinned-fill";
    const NONE: i32 = tessera_ui_tables::adwaita::Libadwaita::NO_MARGIN;
    widget.set_margin_top(NONE);
    widget.set_margin_bottom(NONE);
    widget.set_margin_start(NONE);
    widget.set_margin_end(NONE);
    if widget.has_css_class(PINNED) {
        return;
    }
    widget.add_css_class(PINNED);
    widget.connect_margin_top_notify(|widget| widget.set_margin_top(NONE));
    widget.connect_margin_bottom_notify(|widget| widget.set_margin_bottom(NONE));
    widget.connect_margin_start_notify(|widget| widget.set_margin_start(NONE));
    widget.connect_margin_end_notify(|widget| widget.set_margin_end(NONE));
    widget.connect_hexpand_notify(|widget| {
        if !widget.hexpands() {
            widget.set_hexpand(true);
        }
    });
    widget.connect_halign_notify(|widget| {
        if widget.halign() != gtk4::Align::Fill {
            widget.set_halign(gtk4::Align::Fill);
        }
    });
}

/// Hides the label a libadwaita row draws its title in: the row keeps the title property, and
/// the button that says the same words is the one drawn.
pub(super) fn hide_drawn_title(row: &gtk4::Widget) {
    if let Some(label) = row.downcast_ref::<gtk4::Label>()
        && label.has_css_class("title")
    {
        label.set_visible(false);
        return;
    }
    let mut child = row.first_child();
    while let Some(current) = child {
        hide_drawn_title(&current);
        child = current.next_sibling();
    }
}

/// What the core declares for the number row: the knob's width in the wide and in the compact
/// form. The box keeps its own width: the 180 px the core names for it (`value_width`) makes the
/// row ask for more than a 400 px window has.
#[derive(Clone, Copy)]
pub(super) struct NumberFit {
    pub(super) wide: Measure,
    pub(super) narrow: Measure,
}

impl NumberFit {
    pub(super) fn of(number: &NumberState) -> Self {
        Self {
            wide: number.knob_width(false),
            narrow: number.knob_width(true),
        }
    }
}

/// Puts the title over the knob and the box of a number row in the compact form, beside them
/// otherwise, and gives the knob the width the core names for the form.
pub(super) fn fit_number(row: &gtk4::Widget, fit: NumberFit, compact: bool) {
    let table = tessera_ui_tables::adwaita::Libadwaita;
    let px = |name| i32::try_from(table.metric(name)).unwrap_or(i32::MAX);
    if let Some(header) = row.first_child().and_downcast::<gtk4::Box>() {
        header.set_orientation(gtk_axis(fitted_row_axis(compact)));
    }
    if let Some(knob) = crate::preferences::widgets::find::<gtk4::Scale>(row) {
        knob.set_width_request(px(if compact { fit.narrow } else { fit.wide }));
    }
}

/// The CSS class of a combo row whose value sits under its title.
pub(super) const STACKED_CLASS: &str = "tessera-stacked";

/// A libadwaita row that marks the drawn card around it as row-hosted.
const CARD_ROW_CLASS: &str = "tessera-card-row";

/// Returns the first widget of type `T` at or below `widget` that matches `accept`.
pub(super) fn find_widget_where<T: IsA<gtk4::Widget>>(
    widget: &gtk4::Widget,
    accept: &impl Fn(&T) -> bool,
) -> Option<T> {
    if let Some(found) = widget.downcast_ref::<T>().filter(|found| accept(found)) {
        return Some(found.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find_widget_where(&current, accept) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}

/// Stacks a combo row value under its title when `compact` is true, or places it beside the
/// title when false.
pub(super) fn stack_combo_row(row: &gtk4::Widget, compact: bool) {
    let form = combo_row_form(compact);
    if let Some(header) = find_widget_where::<gtk4::Box>(row, &|b| b.has_css_class("header")) {
        header.set_orientation(gtk_axis(form.axis));
    }
    if compact {
        row.add_css_class(STACKED_CLASS);
    } else {
        row.remove_css_class(STACKED_CLASS);
    }
    if let Some(current) = crate::preferences::widgets::find::<gtk4::ListView>(row) {
        current.set_hexpand(form.expand_value);
    }
    if let Some(value) = find_widget_where::<gtk4::Label>(row, &|label| {
        label.has_css_class(crate::preferences::widgets::VALUE_CLASS)
    }) {
        value.set_xalign(form.value_anchor);
        value.set_hexpand(form.expand_value);
    }
}
