// SPDX-License-Identifier: GPL-3.0-or-later
//! Reload and reopen scenarios involving the rule editor and dialog lifetimes.

use super::*;

/// A reload (or a monitor plugged in or out, which runs the same action) while a dialog of the
/// window is open leaves the window and the dialog alone, so an unsaved rule in the rule editor
/// survives; the window is rebuilt once, from a fresh snapshot, when the dialog closes.
pub fn a_reload_waits_until_the_open_dialog_closes(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("dialog.{style}"), look);
    let window = open_rules(&provider, style);
    support::open_rule_form(&window);
    let draft = find_named_or_in_dialogs(window.upcast_ref(), "rules.editor.app")
        .and_downcast::<gtk4::Editable>()
        .expect("the editor has an application field");
    draft.set_text("Mousepad");
    settle();
    let editor = draft
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("the editor is a window");

    let before = provider.builds.get();
    let flipped = !provider.held.borrow().mouse.focus_follows_mouse;
    provider.held.borrow_mut().mouse.focus_follows_mouse = flipped;
    provider.reload();
    provider.reload();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: a reload replaced the window under the open editor"
    );
    assert!(
        editor.is_visible(),
        "{style}: a reload closed the open editor"
    );
    assert_eq!(
        draft.text(),
        "Mousepad",
        "{style}: a reload lost the draft of the open editor"
    );
    assert_eq!(
        provider.builds.get(),
        before,
        "{style}: a reload rebuilt the window under the open editor"
    );

    close_editor(&window);
    settle();
    support::settle_rebuild();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: closing the editor replaced the window"
    );
    assert!(
        window.is_visible(),
        "{style}: the window is not shown after the editor closed"
    );
    assert!(
        wait_until(|| window.is_active()),
        "{style}: the window did not get the focus back after the editor closed"
    );
    assert_eq!(
        shown_page(&window).as_deref(),
        Some(SectionId::Rules.id()),
        "{style}: the reload moved the window off its page"
    );
    support::section_stack(window.upcast_ref()).set_visible_child_name(SectionId::Mouse.id());
    settle();
    assert_eq!(
        switch_of(&window),
        flipped,
        "{style}: the window does not show the reloaded session"
    );
    window.destroy();
}

/// The Rules page, opened as the tray opens it.
fn open_rules(provider: &Provider, style: &str) -> gtk4::ApplicationWindow {
    provider
        .app
        .activate_action(&preferences_page_action(SectionId::Rules), None);
    assert!(
        wait_until(|| provider.window().is_some()),
        "{style}: no window opened"
    );
    settle();
    let window = provider.window().expect("the window is open");
    wait_active(&window, style);
    window
}

/// A switch of language after a reload already ran under the open editor waits for the editor
/// like the reload does: the window, the rule editor and its draft stay, and closing the editor
/// builds the window once, in the new language.
pub fn a_language_switch_under_a_waiting_reload_rebuilds_once(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("replaced.{style}"), look);
    let window = open_rules(&provider, style);
    let (editor, draft) = open_editor_with_draft(&window);
    provider.reload();

    let before = provider.builds.get();
    provider
        .app
        .activate_action(tessera_ui::SET_LANGUAGE_ACTION, Some(&"pt-BR".to_variant()));
    settle();
    support::settle_rebuild();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: a switch of language replaced the window under the open editor"
    );
    assert!(
        editor.is_visible() && draft.text() == "Mousepad",
        "{style}: a switch of language lost the open editor or its draft"
    );

    close_editor(&window);
    settle();
    support::settle_rebuild();
    assert_ne!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: closing the editor did not rebuild the window"
    );
    assert_eq!(
        provider.builds.get() - before,
        1,
        "{style}: the reload and the switch of language rebuilt the window more than once"
    );
    provider.assert_only_language_sent(style, "pt-BR");
    provider.window().expect("the window is open").destroy();
}

/// A switch of language (the tray's language menu) while the rule editor is open leaves the
/// window, the editor and its unsaved draft alone; closing the editor rebuilds the window once,
/// in the new language.
pub fn a_language_switch_waits_until_the_open_dialog_closes(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("language.{style}"), look);
    let window = open_rules(&provider, style);
    let (editor, draft) = open_editor_with_draft(&window);

    let before = provider.builds.get();
    provider
        .app
        .activate_action(tessera_ui::SET_LANGUAGE_ACTION, Some(&"pt-BR".to_variant()));
    settle();
    support::settle_rebuild();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: a switch of language replaced the window under the open editor"
    );
    assert!(
        editor.is_visible(),
        "{style}: a switch of language closed the open editor"
    );
    assert_eq!(
        draft.text(),
        "Mousepad",
        "{style}: a switch of language lost the draft of the open editor"
    );
    assert_eq!(
        provider.builds.get(),
        before,
        "{style}: a switch of language rebuilt the window under the open editor"
    );

    close_editor(&window);
    settle();
    support::settle_rebuild();
    let rebuilt = provider.window().expect("the window is still open");
    assert_ne!(
        rebuilt, window,
        "{style}: closing the editor did not rebuild the window in the new language"
    );
    assert_eq!(
        provider.builds.get() - before,
        1,
        "{style}: the switch of language rebuilt the window more than once"
    );
    assert_eq!(
        rebuilt.title().map(|title| title.to_string()),
        Some(tessera_i18n::Localizer::with_locale("pt-BR").text("ui-preferences-title")),
        "{style}: the window rebuilt after the editor closed is not in the new language"
    );
    provider.assert_only_language_sent(style, "pt-BR");
    rebuilt.destroy();
}

/// Closes the open editor the way the reader does: its Cancel (the editor is a layer of the
/// window or a dialog over it, so closing "its window" would close the Preferences window).
fn close_editor(window: &gtk4::ApplicationWindow) {
    find_named_or_in_dialogs(window.upcast_ref(), "rules.editor.cancel")
        .and_downcast::<gtk4::Button>()
        .expect("the editor can be cancelled")
        .emit_clicked();
}

/// Opens the rule editor of the Rules page and types an unsaved application into it.
fn open_editor_with_draft(window: &gtk4::ApplicationWindow) -> (gtk4::Window, gtk4::Editable) {
    support::open_rule_form(window);
    let draft = find_named_or_in_dialogs(window.upcast_ref(), "rules.editor.app")
        .and_downcast::<gtk4::Editable>()
        .expect("the editor has an application field");
    draft.set_text("Mousepad");
    settle();
    let editor = draft
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("the editor is a window");
    (editor, draft)
}

/// Only a modal dialog holds a reload back: a window that merely belongs to the preferences
/// window (as the HUD may) has no draft, and the reload shows at once.
pub fn a_reload_does_not_wait_for_a_window_that_is_not_a_dialog(
    style: &str,
    look: Rc<dyn GtkLook>,
) {
    let provider = Provider::new(&format!("transient.{style}"), look);
    let window = open_rules(&provider, style);
    let probe = gtk4::Window::builder()
        .title("Reload transient probe")
        .transient_for(&window)
        .build();
    probe.present();
    settle();

    let flipped = !provider.held.borrow().mouse.focus_follows_mouse;
    provider.held.borrow_mut().mouse.focus_follows_mouse = flipped;
    provider.reload();

    assert_eq!(provider.window().as_ref(), Some(&window));
    support::section_stack(window.upcast_ref()).set_visible_child_name(SectionId::Mouse.id());
    settle();
    assert_eq!(
        switch_of(&window),
        flipped,
        "{style}: a window that is not a dialog held the reload back"
    );
    probe.destroy();
    window.destroy();
}

/// The tray's "Preferences" on a window already on screen brings it forward as it is: the
/// window, the open rule editor and its unsaved draft stay.
pub fn opening_the_shown_window_keeps_the_open_editor(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("open.{style}"), look);
    let window = open_rules(&provider, style);
    let (editor, draft) = open_editor_with_draft(&window);

    provider.app.activate_action("preferences", None);
    settle();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: opening the preferences replaced the window on screen"
    );
    assert!(
        editor.is_visible(),
        "{style}: opening the preferences closed the open editor"
    );
    assert_eq!(
        draft.text(),
        "Mousepad",
        "{style}: opening the preferences lost the draft of the open editor"
    );
    editor.destroy();
    window.destroy();
}

/// The tray's "Preferences" on a window already on screen shows what changed outside it (the
/// tray's tiling toggle and layout menu, a shortcut), read from a fresh snapshot, and keeps the
/// open rule editor and its unsaved draft.
pub fn opening_the_shown_window_shows_what_changed_outside_it(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("open.follow.{style}"), look);
    // A session that lists no area names no place a layout is in use per area, so the gallery
    // marks the layout the session holds for every workspace.
    provider.held.borrow_mut().per_workspace_layouts = false;
    let window = open_rules(&provider, style);
    let tiling = !provider.held.borrow().tiling_enabled;
    let (layout, position) = {
        let held = provider.held.borrow();
        let cycle = held.layouts.active_cycle.clone();
        let position = cycle
            .iter()
            .position(|id| *id != held.selected_layout)
            .expect("the default cycle has a second layout");
        (cycle[position], position)
    };
    assert_ne!(
        in_use_position(&provider, &window, None),
        Some(position),
        "{style}: the gallery already marks the layout the test switches to"
    );
    // Opened after the gallery was read: showing a page closes the editor over the window.
    let (editor, draft) = open_editor_with_draft(&window);
    {
        let mut held = provider.held.borrow_mut();
        held.tiling_enabled = tiling;
        held.selected_layout = layout;
    }

    provider.app.activate_action("preferences", None);
    settle();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: opening the preferences replaced the window on screen"
    );
    assert_eq!(
        find_named(window.upcast_ref(), "application.tiling")
            .expect("the header has the tiling switch")
            .property::<bool>("active"),
        tiling,
        "{style}: the shown window kept the tiling state it was built with"
    );
    assert!(
        editor.is_visible(),
        "{style}: following the session closed the open editor"
    );
    assert_eq!(
        draft.text(),
        "Mousepad",
        "{style}: following the session lost the draft of the open editor"
    );
    // The gallery is shown last: showing a page closes the editor over the window.
    assert_eq!(
        in_use_position(&provider, &window, Some(position)),
        Some(position),
        "{style}: the shown window kept the layout in use it was built with"
    );
    editor.destroy();
    window.destroy();
}

/// The card of the Layouts gallery that says where its layout is in use, by position: the
/// card shows the text the neutral model words for that layout (`0346db0d`). The gallery is
/// not the page on screen, so it is shown first; with `until`, it is given the second its
/// page takes to read the session again to show that position.
fn in_use_position(
    provider: &Provider,
    window: &gtk4::ApplicationWindow,
    until: Option<usize>,
) -> Option<usize> {
    let localizer = provider.held.borrow().localizer();
    let held = provider.held.borrow();
    let root = window.upcast_ref::<gtk4::Widget>();
    let stack = support::section_stack(root);
    let shown = stack.visible_child_name().map(|name| name.to_string());
    stack.set_visible_child_name("layouts");
    support::settle();
    // The mark of the tree: the row of the layout in use says where it is in use.
    let mark =
        tessera_ui::toolkit::component::TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN)
            .arg(
                "areas",
                tessera_ui::toolkit::component::TextArg::Data(
                    localizer.text("ui-layouts-all-areas-inline"),
                ),
            )
            .resolve(&localizer);
    let read = || {
        let page =
            support::find_named(root, "layouts.page").expect("the window has the layouts page");
        // The rows of the cycle are `GtkListBoxRow`s in the gallery, in the order of the cycle.
        let gallery = support::find_named(&page, "layouts.gallery").expect("the cycle gallery");
        support::widgets_under(gallery.upcast_ref())
            .into_iter()
            .filter(|widget| widget.is::<gtk4::ListBoxRow>())
            .zip(&held.layouts.active_cycle)
            .position(|(row, _layout)| shows_label(row.upcast_ref(), &mark))
    };
    if until.is_some() {
        wait_until_within(Duration::from_secs(3), || read() == until);
    }
    let position = read();
    if let Some(shown) = shown {
        stack.set_visible_child_name(&shown);
    }
    position
}

/// Whether a visible label under `widget` reads `text`.
fn shows_label(widget: &gtk4::Widget, text: &str) -> bool {
    if let Some(label) = widget.downcast_ref::<gtk4::Label>()
        && label.is_visible()
        && label.text() == text
    {
        return true;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if shows_label(&current, text) {
            return true;
        }
        child = current.next_sibling();
    }
    false
}
