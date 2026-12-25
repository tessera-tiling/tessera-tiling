// SPDX-License-Identifier: GPL-3.0-or-later
//! TextSink: where the text of a node goes, and the fold parts, list and tab stops of a row.

use super::*;

/// Where a peer shows the text of its node.
pub(super) enum TextSink {
    Label(gtk4::Label),
    /// The title of a row, beside the control it names.
    Row(gtk4::Label, gtk4::Widget),
    /// A title that is also the accessible name of the container holding it (the row of a list).
    Titled(gtk4::Label, gtk4::Widget),
    Button(gtk4::Button),
    Toggle(gtk4::ToggleButton),
    Check(gtk4::CheckButton),
    Title(gtk4::Window),
    /// The accessible name of a container with no text of its own.
    Name(gtk4::Widget),
    /// The accessible name and the tooltip of a control with no title beside it (the switch of
    /// the window header).
    Tooltip(gtk4::Widget),
    /// The tooltip of a control the title of its row names by a relation (the row of a group):
    /// the accessible name is the title's, so it is never set twice.
    Related(gtk4::Widget),
    Entry(gtk4::Entry),
    Search(gtk4::SearchEntry),
    /// The header of a fold: its title and note, the toggle that opens it, the body it hides
    /// and the arrow that shows the state.
    Fold(FoldParts),
    /// A widget its owner built and names itself ([`GtkFactory::adopt`]): the tree places it.
    Kept,
}

/// The widgets of a fold: the header the reader presses and the body it shows or hides.
#[derive(Clone)]
pub(super) struct FoldParts {
    pub(super) title: gtk4::Label,
    pub(super) summary: gtk4::Label,
    pub(super) toggle: gtk4::ToggleButton,
    pub(super) body: gtk4::Box,
    pub(super) arrow: gtk4::Image,
}

impl FoldParts {
    /// Shows the open state the node holds: the toggle, the arrow and the body.
    pub(super) fn show(&self, node: &ResolvedNode) {
        self.summary
            .set_text(node.summary.as_deref().unwrap_or_default());
        self.summary.set_visible(node.summary.is_some());
        if let Some(summary) = node.summary.as_deref() {
            self.toggle
                .update_property(&[gtk4::accessible::Property::Description(summary)]);
        }
        let open = matches!(node.state, NodeState::Checked(true));
        self.toggle.set_active(open);
        self.toggle
            .update_state(&[gtk4::accessible::State::Expanded(Some(open))]);
        self.arrow.set_icon_name(Some(if open {
            "pan-up-symbolic"
        } else {
            "pan-down-symbolic"
        }));
        self.body.set_visible(open);
    }
}

/// Whether a list of rows sits somewhere inside `widget`.
pub(super) fn holds_list(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::ListBox>() || {
        let mut child = widget.first_child();
        let mut found = false;
        while let Some(inner) = child {
            found |= holds_list(&inner);
            child = inner.next_sibling();
        }
        found
    }
}

/// Whether Tab can land on a control inside `widget`: a focusable widget that takes input (a
/// card is a box that is focusable itself and holds no control of its own).
pub(super) fn takes_tab(widget: &gtk4::Widget) -> bool {
    // An owner sheet temporarily disables the whole page. Only sensitivity
    // inside this cell determines its Tab stop when the sheet goes away.
    if !widget.get_sensitive() {
        return false;
    }
    if widget.is_focusable() && !widget.is::<gtk4::Box>() {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(inner) = child {
        if takes_tab(&inner) {
            return true;
        }
        child = inner.next_sibling();
    }
    false
}

/// Whether `widget` holds a control, whether or not it takes input now.
fn holds_control(widget: &gtk4::Widget) -> bool {
    (widget.is_focusable() && !widget.is::<gtk4::Box>() && !widget.is::<gtk4::ListBoxRow>())
        || std::iter::successors(widget.first_child(), gtk4::Widget::next_sibling)
            .any(|child| holds_control(&child))
}

/// Makes the row of `control` a Tab stop when nothing in it takes Tab. A list box moves Tab
/// into the row it enters with and on to the next one only when that row takes the focus: a
/// row of disabled controls would keep Tab out of every row after it.
pub(super) fn mind_row_stop(control: &gtk4::Widget) {
    // A wrapping box answers Tab the same way a list box does: a child of disabled controls
    // would keep Tab out of every control after it.
    let Some(row) = control
        .ancestor(gtk4::ListBoxRow::static_type())
        .into_iter()
        .chain(control.ancestor(gtk4::FlowBoxChild::static_type()))
        .min_by_key(|ancestor| ancestor_depth(control, ancestor))
    else {
        return;
    };
    mind_stop(&row);
}

/// The one owner of whether `row` is a Tab stop: a flow child is a stop while nothing in it
/// takes Tab, and a list row is a stop when its list holds a control that takes none.
pub(super) fn mind_stop(row: &gtk4::Widget) {
    const FALLBACK: &str = "tessera-fallback-stop";

    // Only reconsider a stop we added. Text and actionable rows keep their own.
    if row.is_focusable() && !row.has_css_class(FALLBACK) {
        return;
    }
    let child = if let Some(row) = row.downcast_ref::<gtk4::ListBoxRow>() {
        row.child()
    } else {
        row.downcast_ref::<gtk4::FlowBoxChild>()
            .and_then(gtk4::FlowBoxChild::child)
    };
    let Some(child) = child else {
        return;
    };
    if holds_list(&child) {
        return;
    }
    let fallback = !takes_tab(&child)
        && (row.is::<gtk4::FlowBoxChild>() || row.parent().as_ref().is_some_and(holds_control));
    if fallback {
        row.add_css_class(FALLBACK);
    } else {
        row.remove_css_class(FALLBACK);
    }
    row.set_focusable(fallback);
}

/// How many parents up `ancestor` sits from `widget`.
pub(super) fn ancestor_depth(widget: &gtk4::Widget, ancestor: &gtk4::Widget) -> usize {
    std::iter::successors(widget.parent(), gtk4::Widget::parent)
        .take_while(|parent| parent != ancestor)
        .count()
}

impl TextSink {
    /// An untitled group shows no heading and its list names no heading: a heading label that
    /// sits over a framed list is the title of that list.
    pub(super) fn label_group(label: &gtk4::Label) {
        if label.accessible_role() != gtk4::AccessibleRole::Heading {
            return;
        }
        let Some(list) = label
            .next_sibling()
            .and_downcast::<gtk4::Frame>()
            .and_then(|frame| frame.child())
        else {
            return;
        };
        let titled = !label.text().is_empty();
        label.set_visible(titled);
        if titled {
            list.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[label.upcast_ref()],
            )]);
        } else {
            list.reset_relation(gtk4::AccessibleRelation::LabelledBy);
        }
    }

    pub(super) fn set(&self, text: &str) {
        match self {
            Self::Label(label) => {
                label.set_text(text);
                Self::label_group(label);
            }
            Self::Row(label, control) => {
                label.set_text(text);
                // A title with no text names nothing: it is no mnemonic target, and a reader
                // that follows the relation would hear an empty name.
                if text.is_empty() {
                    label.set_mnemonic_widget(None::<&gtk4::Widget>);
                } else {
                    label.set_mnemonic_widget(Some(control));
                }
                // The title is the one name: the relation, never a `Label` property beside it.
                // A colour picker's inner button is the focus stop, so it carries the relation too.
                let inner = crate::preferences::widgets::colour_button(control);
                for named in
                    std::iter::once(control.upcast_ref::<gtk4::Widget>()).chain(inner.as_ref())
                {
                    named.reset_property(gtk4::AccessibleProperty::Label);
                    if text.is_empty() {
                        named.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                    } else {
                        named.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                            label.upcast_ref()
                        ])]);
                    }
                }
            }
            Self::Fold(fold) => {
                fold.title.set_text(text);
                // The header is named by the title alone: the summary describes it.
                fold.toggle
                    .update_property(&[gtk4::accessible::Property::Label(text)]);
            }
            Self::Titled(label, root) => {
                label.set_text(text);
                label.set_visible(!text.is_empty());
                name_control(root, text);
            }
            Self::Button(button) => {
                // A link keeps its caption in a box with the arrow after it;
                // a glyph button puts the glyph before the caption.
                let caption = match button.child().and_downcast::<gtk4::Box>() {
                    Some(content) => content
                        .first_child()
                        .and_downcast::<gtk4::Label>()
                        .or_else(|| content.last_child().and_downcast::<gtk4::Label>()),
                    None => None,
                };
                // A button that draws a glyph of its own keeps it: an empty text shows nothing.
                let glyph = text.is_empty()
                    && button.child().is_some_and(|child| {
                        !child.is::<gtk4::Label>() && !child.is::<gtk4::Box>()
                    });
                if let Some(label) = &caption {
                    label.set_text(text);
                } else if !glyph {
                    button.set_label(text);
                    if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                        label.set_wrap_mode(gtk4::pango::WrapMode::Word);
                    }
                }
                // The label of a plain button keeps the wrap the factory gave it, so a long
                // caption never sets the window's minimum width; a glyph caption stays on a line.
                if let Some(label) = caption {
                    label.set_wrap(false);
                }
            }
            Self::Toggle(button) => {
                if let Some(content) = button.child().and_downcast::<gtk4::Box>() {
                    if let Some(label) = content.first_child().and_downcast::<gtk4::Label>() {
                        label.set_text(text);
                    }
                } else {
                    button.set_label(text);
                    if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                        label.set_wrap(false);
                    }
                }
            }
            Self::Check(check) => {
                check.set_label(Some(text));
                // The text of a radio breaks at a word, so a narrow window never has to grow for it.
                if let Some(label) = check.last_child().and_downcast::<gtk4::Label>() {
                    label.set_wrap(true);
                    label.set_wrap_mode(gtk4::pango::WrapMode::Word);
                }
            }
            Self::Title(window) => window.set_title(Some(text)),
            Self::Name(widget) => name_control(widget, text),
            Self::Tooltip(widget) => {
                widget.set_tooltip_text(Some(text));
                name_control(widget, text);
            }
            Self::Related(widget) => widget.set_tooltip_text(Some(text)),
            Self::Entry(entry) => {
                entry.set_placeholder_text(Some(text));
                // The field is as wide as its placeholder, which is its only title.
                entry.set_width_chars(i32::try_from(text.chars().count()).unwrap_or(-1));
                name_control(entry, text);
            }
            Self::Search(search) => {
                search.set_placeholder_text(Some(text));
                name_control(search, text);
            }
            Self::Kept => {}
        }
    }

    /// The widget that carries the style class of the text role, when the text is a line of its own.
    pub(super) fn styled(&self) -> Option<gtk4::Widget> {
        match self {
            Self::Label(label) | Self::Row(label, _) | Self::Titled(label, _) => {
                Some(label.clone().upcast())
            }
            Self::Button(button) => Some(button.clone().upcast()),
            Self::Toggle(button) => Some(button.clone().upcast()),
            Self::Check(check) => Some(check.clone().upcast()),
            Self::Title(_)
            | Self::Fold(_)
            | Self::Name(_)
            | Self::Tooltip(_)
            | Self::Related(_)
            | Self::Entry(_)
            | Self::Search(_)
            | Self::Kept => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow_child(content: &gtk4::Widget) -> gtk4::FlowBoxChild {
        let flow = gtk4::FlowBox::new();
        let item = gtk4::FlowBoxChild::builder()
            .focusable(false)
            .child(content)
            .build();
        flow.insert(&item, -1);
        item
    }

    /// A wrapping box owns its Tab stops: its child is a stop only while nothing in it takes
    /// Tab, whether the control is there when the child is placed or arrives later.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_flow_child_is_a_tab_stop_only_until_it_holds_a_control() {
        if !crate::preferences::display_available(
            "a_flow_child_is_a_tab_stop_only_until_it_holds_a_control",
        ) {
            return;
        }
        gtk4::test_synced(|| {
            let late = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            late.append(&gtk4::Label::new(Some("text")));
            let late_item = flow_child(late.upcast_ref());
            mind_stop(late_item.upcast_ref::<gtk4::Widget>());
            assert!(
                late_item.is_focusable(),
                "a line of text is the stop of its child"
            );
            let control = gtk4::Button::with_label("control");
            late.append(&control);
            mind_row_stop(control.upcast_ref::<gtk4::Widget>());
            assert!(
                !late_item.is_focusable(),
                "a control that arrives later is the stop"
            );

            let early = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            let control = gtk4::Button::with_label("control");
            early.append(&control);
            let early_item = flow_child(early.upcast_ref());
            mind_stop(early_item.upcast_ref::<gtk4::Widget>());
            assert!(
                !early_item.is_focusable(),
                "a control that is there first is the stop"
            );
        });
    }
}
