// SPDX-License-Identifier: GPL-3.0-or-later
//! Finders and actions for controls in the preferences window.

use super::*;

/// Presses the Retry of the not-saved line under `root`: the button of the
/// plain look, the banner button of the libadwaita look.
pub fn press_retry(root: &gtk4::Widget) {
    let label = Localizer::with_locale("en").text("ui-feedback-retry");
    if let Some(button) = find_widget(root, &|widget| {
        widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
            super::super::button_label(button).as_deref() == Some(label.as_str())
        })
    })
    .and_downcast::<gtk4::Button>()
    {
        button.emit_clicked();
    } else {
        assert!(
            super::super::press_banner_button(root),
            "the not-saved line shows its Retry"
        );
    }
    super::super::settle();
}

/// The control called `name` of the rule editor: a window of its own over `root`, so it is
/// under no widget of the preferences window; its toplevel is found by name.
pub fn editor_widget(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    super::super::find_named_or_in_dialogs(root, name)
}

/// Opens the rule editor of the Rules section (one dialog, one screen) and
/// waits until the form is on screen.
pub fn open_rule_form(window: &gtk4::ApplicationWindow) {
    let root = window.upcast_ref::<gtk4::Widget>();
    let new = find_named(root, &rules_node(&["new"]))
        .and_downcast::<gtk4::Button>()
        .expect("the Rules section has its add button");
    new.emit_clicked();
    super::super::wait_until(|| editor_widget(root, "rules.editor.save").is_some());
    let form = editor_widget(root, "rules.editor.save").expect("the editor has a save");
    assert!(
        super::super::wait_until(|| form.is_mapped()),
        "the form is on screen"
    );
}

/// The list of sections of the preferences sidebar, which stays visible while a search runs.
pub fn sections_list(root: &gtk4::Widget) -> Option<gtk4::ListBox> {
    find_widget(root, &|widget| {
        widget.is::<gtk4::ListBox>() && widget.has_css_class("navigation-sidebar")
    })
    .and_downcast()
}

/// [`sections_list`] that fails the test when the window has none.
pub fn sidebar(root: &gtk4::Widget) -> gtk4::ListBox {
    sections_list(root).expect("the window has its navigation sidebar")
}

/// The row of each section in `list`, in order: a row is the one focus stop and the
/// activation target of its section.
pub fn sidebar_rows(list: &gtk4::ListBox) -> Vec<gtk4::ListBoxRow> {
    children(list.upcast_ref())
        .filter_map(|widget| widget.downcast::<gtk4::ListBoxRow>().ok())
        .collect()
}

/// The list the search fills with its results (`widget_name` `search-results`).
pub fn search_results_list(root: &gtk4::Widget) -> Option<gtk4::ListBox> {
    find_widget(root, &|widget| {
        widget.is::<gtk4::ListBox>() && widget.widget_name() == "search-results"
    })
    .and_downcast()
}

/// The first `Stack` under `root` holding a child called `child_name`.
pub fn find_stack_with(root: &gtk4::Widget, child_name: &str) -> Option<gtk4::Stack> {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name(child_name).is_some())
    })
    .and_downcast()
}

/// The stack that holds the preferences sections: the one with an `appearance` child.
pub fn find_stack(root: &gtk4::Widget) -> Option<gtk4::Stack> {
    find_stack_with(root, "spacing")
}

/// [`find_stack`] that fails the test when the window has none.
pub fn section_stack(root: &gtk4::Widget) -> gtk4::Stack {
    find_stack(root).expect("the window has its section stack")
}

/// The field the navigation owns: the popovers of the choice rows carry their own search
/// entries, so it is picked by its name and its `placeholder`.
pub fn navigation_search(root: &gtk4::Widget, placeholder: &str) -> gtk4::SearchEntry {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::SearchEntry>()
            .is_some_and(|entry| {
                entry.widget_name() == "navigation-search"
                    && entry.placeholder_text().as_deref() == Some(placeholder)
            })
    })
    .and_downcast()
    .expect("the window has the navigation search entry")
}

/// The first button of each row of `list` (a section row is its own stop and holds none), in
/// order: the interactive buttons of a navigation list that shows search results.
pub fn nav_buttons(list: &gtk4::ListBox) -> Vec<gtk4::Button> {
    children(list.upcast_ref())
        .filter_map(|widget| {
            let row = widget.downcast_ref::<gtk4::ListBoxRow>()?;
            let target = row.child().unwrap_or_else(|| widget.clone());
            find_typed::<gtk4::Button>(&target)
        })
        .collect()
}

/// Opens the collapsed group named `name` (a toggle over a revealer), so the
/// controls inside can take the focus and be activated.
pub fn open_group(root: &gtk4::Widget, name: &str) {
    let group = find_named(root, name).unwrap_or_else(|| panic!("no group {name}"));
    let toggle = find_typed::<gtk4::ToggleButton>(&group).expect("the group has a toggle");
    toggle.set_active(true);
}

/// Opens the fold that holds `control`, as a reader does: presses its header, and the page
/// follows the state the core answers. A control already on screen needs nothing.
pub fn open_fold_of(control: &impl IsA<gtk4::Widget>) {
    let control = control.upcast_ref::<gtk4::Widget>();
    if super::super::is_shown(control) {
        return;
    }
    let body = ancestors(control)
        .find(|ancestor| ancestor.has_css_class("tessera-fold-body"))
        .expect("a hidden control sits in a closed fold");
    body.prev_sibling()
        .and_downcast::<gtk4::ToggleButton>()
        .expect("the header of a fold is its toggle")
        .emit_clicked();
    settle();
    assert!(
        super::super::is_shown(control),
        "the fold opened on its header"
    );
}

/// The boxes of the modifiers of the Shortcuts page, as the tree names them
/// (`shortcuts.modifier-group.<group>.<key>`): the page declares the groups and the keys it
/// shows, the test reads them.
pub(super) fn modifier_boxes(root: &gtk4::Widget) -> Vec<String> {
    let prefix = "shortcuts.modifier-group.";
    let mut boxes: Vec<String> = widgets_under(root)
        .into_iter()
        .map(|widget| widget.widget_name().to_string())
        .filter(|name| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.split('.').count() == 2)
        })
        .collect();
    boxes.sort();
    boxes
}
