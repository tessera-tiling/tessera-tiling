// SPDX-License-Identifier: GPL-3.0-or-later
//! Widget-tree walkers and finders, shared by the GTK, libadwaita and composition-root widget
//! tests. The libadwaita and app test binaries include them through `support/mod.rs` with
//! `#[path]`; do not copy these into a test file.

use gtk4::prelude::*;

/// The child a collapsed `GtkExpander` holds but does not list among its
/// children, so the walkers below still reach the content it hides.
fn hidden_expander_child(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
    let child = widget.downcast_ref::<gtk4::Expander>()?.child()?;
    (child.parent().as_ref() != Some(widget)).then_some(child)
}

/// Every widget under `root`, `root` included, in tree order.
pub fn walk(root: &gtk4::Widget, visit: &mut impl FnMut(&gtk4::Widget)) {
    visit(root);
    let mut child = root.first_child();
    while let Some(widget) = child {
        walk(&widget, visit);
        child = widget.next_sibling();
    }
    if let Some(hidden) = hidden_expander_child(root) {
        walk(&hidden, visit);
    }
}

/// `root` and what `first_child` reaches from it, in tree order: unlike [`walk`] it does not add
/// the hidden child of an expander a second time while it is expanded.
pub fn descendants(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

/// The first widget under `root` (depth first, `root` included) the predicate accepts.
pub fn find_widget(
    root: &gtk4::Widget,
    predicate: &impl Fn(&gtk4::Widget) -> bool,
) -> Option<gtk4::Widget> {
    if predicate(root) {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(widget) = child {
        if let Some(found) = find_widget(&widget, predicate) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    hidden_expander_child(root).and_then(|hidden| find_widget(&hidden, predicate))
}

/// The first widget of type `T` under `root`.
pub fn find_typed<T: IsA<gtk4::Widget>>(root: &gtk4::Widget) -> Option<T> {
    find_widget(root, &|widget| widget.is::<T>()).and_downcast()
}

/// [`find_named`] under `root`, else under a toplevel transient for the window of `root`: the
/// rule editor is a window of its own over the window that opens it, so it is under no widget of
/// that window. Another window's dialogs are not searched.
pub fn find_named_or_in_dialogs(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    let owner = root.root().map(|owner| owner.upcast::<gtk4::Widget>());
    find_named(root, name).or_else(|| {
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter(|window| {
                owner.is_none()
                    || window
                        .downcast_ref::<gtk4::Window>()
                        .and_then(|window| window.transient_for())
                        .map(|parent| parent.upcast::<gtk4::Widget>())
                        == owner
            })
            .find_map(|window| find_named(&window, name))
    })
}

/// Opens every fold under `root`, the way a reader does to reach the controls a page keeps in a
/// closed fold: presses each closed header and lets the page follow the state the core answers,
/// until no closed fold is left (a fold opened may hold folds of its own). A closed fold has
/// no peer for its body, so a control inside one exists only after this.
pub fn open_folds(root: &impl IsA<gtk4::Widget>) {
    fn closed(widget: &gtk4::Widget, found: &mut Vec<gtk4::ToggleButton>) {
        if let Some(toggle) = widget.downcast_ref::<gtk4::ToggleButton>()
            && !toggle.is_active()
            && toggle
                .next_sibling()
                .is_some_and(|body| body.has_css_class("tessera-fold-body"))
        {
            found.push(toggle.clone());
        }
        let mut child = widget.first_child();
        while let Some(next) = child {
            closed(&next, found);
            child = next.next_sibling();
        }
    }
    for _ in 0..8 {
        let mut found = Vec::new();
        closed(root.upcast_ref(), &mut found);
        if found.is_empty() {
            return;
        }
        for toggle in found {
            toggle.emit_clicked();
        }
        super::settle();
    }
}

/// The first widget under `root` whose `widget_name()` equals `name` (or the control id it maps
/// to), as the window is now: no fold is opened. Absence checks use this one.
pub fn find_present(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    // The widget named as asked; else the one the page names by the control id the anchor maps to.
    find_widget(root, &|widget| widget.widget_name() == name).or_else(|| {
        let control = tessera_ui::preferences::navigation::control_of_key(name)?.id();
        find_widget(root, &|widget| widget.widget_name() == control)
    })
}

/// [`find_present`], and when the control is not there, once more after the folds open: a
/// control inside a closed fold has no peer until the reader opens it.
pub fn find_named(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    find_present(root, name).or_else(|| {
        open_folds(root);
        find_present(root, name)
    })
}

/// [`find_named_or_in_dialogs`] downcast to `T`; panics when there is no such control or it is another type.
pub fn named<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, name: &str) -> T {
    find_named_or_in_dialogs(root, name)
        .unwrap_or_else(|| panic!("no control named {name}"))
        .downcast()
        .expect("the control has the expected type")
}

/// [`find_named`] downcast to `T`; `None` when the named widget is another type.
pub fn find_named_as<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, name: &str) -> Option<T> {
    find_named(root, name).and_downcast()
}

/// The text a `GtkButton` shows, whether held directly in `label()` or in a `Label` inside its
/// custom child (such as a glyph-and-label box).
pub fn button_label(button: &gtk4::Button) -> Option<String> {
    button.label().map(Into::into).or_else(|| {
        button
            .child()
            .and_then(|child| find_typed::<gtk4::Label>(&child))
            .map(|label| label.text().into())
    })
}
/// Every `Label` under `root`, in tree order.
pub fn collect_labels(root: &gtk4::Widget, labels: &mut Vec<gtk4::Label>) {
    walk(root, &mut |widget| {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            labels.push(label.clone());
        }
    });
}

/// The text of every `Label` under `root`, in tree order.
pub fn texts_under(root: &gtk4::Widget, texts: &mut Vec<String>) {
    walk(root, &mut |widget| {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            texts.push(label.text().to_string());
        }
    });
}

/// Whether `control` is named by its row's visible title: a `Label` under
/// `root` with the text `expected` is the control's mnemonic target, and the
/// control's `LabelledBy` relation names exactly that label. The row title is the control's one name; the control
/// carries no `Label` property besides it.
pub fn named_by_visible_title(root: &gtk4::Widget, control: &gtk4::Widget, expected: &str) -> bool {
    let mut labels = Vec::new();
    collect_labels(root, &mut labels);
    let Some(title) = labels.into_iter().find(|label| {
        label.text().as_str() == expected && label.mnemonic_widget().as_ref() == Some(control)
    }) else {
        return false;
    };
    super::accessible_relation_is(
        control,
        gtk4::AccessibleRelation::LabelledBy,
        &[title.upcast_ref()],
    )
}

/// The children of `widget`, first to last.
pub fn children(widget: &gtk4::Widget) -> impl Iterator<Item = gtk4::Widget> {
    std::iter::successors(widget.first_child(), |child| child.next_sibling())
}

/// The ancestors of `widget`, nearest first; `widget` itself is not one of them.
pub fn ancestors(widget: &gtk4::Widget) -> impl Iterator<Item = gtk4::Widget> {
    std::iter::successors(widget.parent(), |parent| parent.parent())
}

/// The card of the rule editor `form` sits in: the nearest ancestor that holds the Save button
/// the dialog pins under the scrolled form too. `form` itself when no footer is pinned.
pub fn with_footer(form: gtk4::Widget) -> gtk4::Widget {
    let save = tessera_i18n::Localizer::with_locale("en").text("ui-rule-editor-save");
    let has_save = |ancestor: &gtk4::Widget| {
        find_widget(ancestor, &|widget| {
            widget
                .downcast_ref::<gtk4::Button>()
                .is_some_and(|button| button_label(button).as_deref() == Some(save.as_str()))
        })
        .is_some()
    };
    let card = ancestors(&form).find(has_save);
    card.unwrap_or(form)
}

/// Whether the widget and every ancestor are visible: what a reader sees.
pub fn is_shown(widget: &gtk4::Widget) -> bool {
    widget.is_visible() && ancestors(widget).all(|ancestor| ancestor.is_visible())
}

/// A text that is a bare catalog id (`ui-…`, `error-ui-…`) or a Fluent
/// placeholder, never a sentence a reader should see.
pub fn looks_like_message_id(text: &str) -> bool {
    let bare = !text.is_empty()
        && !text.contains(char::is_whitespace)
        && (text.starts_with("ui-") || text.starts_with("error-ui-"));

    bare || text.contains("{$") || text.contains("{ $")
}

/// Where `widget` stands in `window`, in whole logical pixels.
pub fn bounds_in(widget: &gtk4::Widget, window: &gtk4::Widget) -> tessera_core::geometry::Rect {
    let at = widget.compute_bounds(window).expect("one window");
    tessera_core::geometry::Rect::new(
        at.x().round() as i32,
        at.y().round() as i32,
        at.width().round() as u32,
        at.height().round() as u32,
    )
    .expect("a widget with a size")
}
