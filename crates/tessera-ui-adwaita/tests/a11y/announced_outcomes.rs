// SPDX-License-Identifier: GPL-3.0-or-later
//! The outcome of a button that works somewhere else on screen is spoken, not only drawn: a
//! Status label that changes in place is not read by GTK, a text that does not change
//! (the same copy confirmed twice) produces no event at all, and while a pick waits the
//! keyboard is not on the button the status describes. Only `gtk_accessible_announce`
//! asks a screen reader to speak (WCAG 4.1.3). The tests listen for the AT-SPI
//! `Announcement` events of the process; Orca itself is not exercised.
//!
//! Needs the registry of the `all` live session; without it each test prints `UNRUN`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::atspi::{Announcements, registry_or_unrun};
use crate::support::{
    ScriptedPicker, each_look, en, en_localizer, en_with, find_named_or_in_dialogs, find_widget,
    wait_until,
};
use gtk4::prelude::*;
use tessera_ui::preferences::{ClickPickOutcome, PreferencesModel};
use tessera_ui_gtk_toolkit::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

fn model() -> PreferencesModel {
    PreferencesModel::from_config(tessera_settings::Settings::default(), &en_localizer())
}

/// Presents the window with `services` on offer and the `page` section shown.
fn present(
    style: &str,
    look: &dyn GtkLook,
    id: &str,
    page: &str,
    services: &PreferencesServices,
) -> (gtk4::Application, gtk4::ApplicationWindow, Announcements) {
    let (app, window) = present_unwalked(style, look, id, page, services);
    // Reads the tree once, as a screen reader does on start, so GTK has connected the
    // widgets and an announcement reaches the bus.
    let announcements = Announcements::listen();
    (app, window, announcements)
}

/// [`present`] without the tree walk: nothing but the window is realized for a screen reader.
fn present_unwalked(
    style: &str,
    look: &dyn GtkLook,
    id: &str,
    page: &str,
    services: &PreferencesServices,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let app = support::application(format!(
        "app.tesseratiling.test.a11y_announced_outcomes.{style}.{id}"
    ));
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(&app, look, services);
    window.present();
    let stack = support::section_stack(window.upcast_ref());
    stack.set_visible_child_name(page);
    assert!(
        wait_until(|| window.is_active() && stack.is_mapped()),
        "the {page} section is on screen"
    );
    support::settle();
    (app, window)
}

fn named<T: IsA<gtk4::Widget>>(window: &gtk4::ApplicationWindow, name: &str) -> T {
    find_named_or_in_dialogs(window.upcast_ref(), name)
        .unwrap_or_else(|| panic!("no control named {name}"))
        .downcast()
        .expect("the control has the expected type")
}

fn services(snapshot: impl Fn() -> PreferencesModel + 'static) -> PreferencesServices {
    PreferencesServices::new(Rc::new(snapshot), Rc::new(|_| Ok(())))
}

fn assert_announced(announcements: &Announcements, text: &str, what: &str) {
    assert!(
        announcements.wait_for(text),
        "{what}: {text:?} was never announced; announced: {:?}",
        announcements.all()
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn about_copy_is_announced_on_every_press_even_when_the_text_repeats() {
    if !registry_or_unrun("about_copy_is_announced_on_every_press") {
        return;
    }
    each_look(|style, look| {
        let (_app, window, announcements) =
            present(style, look.as_ref(), "about", "about", &services(model));
        let copy: gtk4::Button = named(&window, "about.copy");
        let confirmed = en("ui-about-copy-confirmed");
        for press in ["first", "second"] {
            announcements.clear();
            copy.emit_clicked();
            assert_announced(&announcements, &confirmed, &format!("the {press} copy"));
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn click_pick_outcomes_are_announced_while_the_focus_is_in_the_field() {
    if !registry_or_unrun("click_pick_outcomes_are_announced") {
        return;
    }
    each_look(|style, look| {
        let picker = Rc::new(ScriptedPicker::default());
        let services = services(model).with_click_picker(picker.clone());
        let (_app, window, announcements) =
            present(style, look.as_ref(), "click-pick", "rules", &services);
        support::open_rule_form(&window);
        // The pick button of the editor: the one that reads "Click a window".
        // The editor is a dialog of its own: a toplevel beside the window.
        let editor = support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
            .expect("the editor is open");
        let button = support::button_labelled(&editor, &en("ui-button-pick-by-click"));

        announcements.clear();
        button.emit_clicked();
        assert_announced(
            &announcements,
            &en("ui-click-pick-waiting"),
            "the pick waits",
        );

        picker.finish(ClickPickOutcome::Cancelled);
        assert_announced(
            &announcements,
            &en("ui-click-pick-cancelled"),
            "the pick is cancelled",
        );

        button.emit_clicked();
        picker.finish(ClickPickOutcome::Failed("no pointer".to_owned()));
        let failed = en_with("ui-click-pick-failed", &[("detail", "no pointer")]);
        assert_announced(&announcements, &failed, "the pick fails");
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_copy_is_announced_on_every_press() {
    if !registry_or_unrun("debug_copy_is_announced") {
        return;
    }
    each_look(|style, look| {
        let (_app, window, announcements) =
            present(style, look.as_ref(), "about", "about", &services(model));
        // The core's page has no status line for the copy: the window announces the outcome.
        let copy: gtk4::Button = named(&window, tessera_ui::preferences::pages::about::DEBUG_COPY);
        let copied = en("ui-debug-copy-confirmed");
        for press in ["first", "second"] {
            announcements.clear();
            copy.emit_clicked();
            assert_announced(&announcements, &copied, &format!("the {press} copy"));
        }
        window.destroy();
    });
}

/// The tests above read the whole tree first, as a screen reader does on start, which
/// realizes every AT context. GTK drops an announcement from an unrealized one, and the
/// status lines start hidden, so the first outcome must be told from the window: here only
/// the button is focused before the action, as a keyboard user does.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_first_outcomes_are_announced_without_the_screen_reader_having_read_the_tree() {
    if !registry_or_unrun("the_first_outcomes_are_announced_without_the_tree_read") {
        return;
    }
    each_look(|style, look| {
        let (_app, window) = present_unwalked(
            style,
            look.as_ref(),
            "unwalked-about",
            "about",
            &services(model),
        );
        let announcements = Announcements::subscribe();
        let copy: gtk4::Button = named(&window, "about.copy");
        copy.grab_focus();
        assert!(wait_until(|| copy.has_focus()), "{style}: Copy is focused");
        copy.emit_clicked();
        let confirmed = en("ui-about-copy-confirmed");
        assert!(
            announcements.wait_for(&confirmed),
            "{style}: the first copy was not announced; announced: {:?}",
            announcements.all()
        );
        window.destroy();
    });
}

/// The search result count is spoken from the window, so it is delivered even while the
/// tree is unrealized: no screen reader has read it here, and the status line itself would
/// drop the announcement (WCAG 4.1.3).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_result_count_is_announced_without_the_screen_reader_having_read_the_tree() {
    if !registry_or_unrun("the_search_result_count_is_announced_without_the_tree_read") {
        return;
    }
    each_look(|style, look| {
        let (_app, window) = present_unwalked(
            style,
            look.as_ref(),
            "unwalked-search-count",
            "spacing",
            &services(model),
        );
        let announcements = Announcements::subscribe();
        // The window holds other search fields, and the choice popovers carry their own: the
        // field of the results list is the one named "navigation-search".
        let search: gtk4::SearchEntry = named(&window, "navigation-search");
        let search_widget: gtk4::Widget = search.clone().upcast();
        search.grab_focus();
        assert!(
            wait_until(|| {
                gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                    focus == search_widget || focus.is_ancestor(&search_widget)
                })
            }),
            "{style}: the search field holds the focus"
        );
        search.set_text("windows");
        let mut shown = None;
        support::settle_until_within(
            &format!("{style}: the result count is shown in a Status label"),
            Duration::from_secs(30),
            || {
                shown = None;
                support::walk(window.upcast_ref(), &mut |w| {
                    if let Some(label) = w.downcast_ref::<gtk4::Label>()
                        && w.accessible_role() == gtk4::AccessibleRole::Status
                        && label.text().contains("result")
                    {
                        shown = Some(label.text().to_string());
                    }
                });
                shown.is_some()
            },
        );
        let shown = shown.expect("the result count is shown in a Status label");
        assert!(
            announcements.wait_for(&shown),
            "{style}: the count {shown:?} was shown but never announced without the tree read; announced: {:?}",
            announcements.all()
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shortcuts_filter_matching_nothing_is_announced() {
    if !registry_or_unrun("shortcuts_filter_matching_nothing_is_announced") {
        return;
    }
    each_look(|style, look| {
        let (_app, window, announcements) = present(
            style,
            look.as_ref(),
            "shortcuts",
            "shortcuts",
            &services(model),
        );
        // The filter is the text field the core's tree names by its title: it has no anchor.
        let title = en("ui-shortcuts-filter");
        let filter: gtk4::Entry = find_widget(window.upcast_ref(), &|widget| {
            widget.is::<gtk4::Entry>()
                && support::accessible_property_text(widget, gtk4::AccessibleProperty::Label)
                    .is_some_and(|name| name == title)
        })
        .and_downcast()
        .expect("the shortcuts page has its filter field");
        announcements.clear();
        filter.set_text("no such shortcut command exists");
        let none = format!(
            "{}. {}",
            en("ui-shortcuts-empty-title"),
            en("ui-shortcuts-empty-hint")
        );
        assert_announced(&announcements, &none, "the empty shortcuts filter");
        window.destroy();
    });
}

/// Putting the layout shown in use is spoken: the page draws no notice for it, the core's state
/// announces the layout and the place it was sent to.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn using_a_layout_is_announced_with_its_place() {
    if !registry_or_unrun("using_a_layout_is_announced") {
        return;
    }
    each_look(|style, look| {
        let (_app, window, announcements) =
            present(style, look.as_ref(), "layouts", "layouts", &services(model));
        let gallery = named::<gtk4::Widget>(&window, "layouts.gallery");
        // A row of the cycle names the places its layout is in use in; the one that names none
        // is not in use.
        let in_use = en_with("ui-layouts-in-use-in", &[("areas", "")]);
        let row = support::widgets_under(&gallery)
            .into_iter()
            .filter(|widget| widget.has_css_class("tessera-cycle-row"))
            .find(|row| {
                support::find_by(row, |label: &gtk4::Label| label.text().starts_with(&in_use))
                    .is_none()
            })
            .expect("a layout of the cycle is not in use");
        support::press_card(&row);
        support::settle();
        // The first label of a row that is not its number is the name of its layout; the detail card beside the gallery
        // then shows it, with the button that puts it in use.
        let layout = support::widgets_under(&row)
            .iter()
            .find_map(|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .map(|label| label.text())
                    // A row starts with its place in the cycle: the name is the first words.
                    .filter(|text| text.parse::<u32>().is_err())
            })
            .unwrap_or_else(|| panic!("{style}: the row has no name"))
            .to_string();
        let prefix = en_with("ui-layouts-use-in", &[("place", "")]);
        let button = support::find_by(window.upcast_ref(), |button: &gtk4::Button| {
            support::button_label(button).is_some_and(|label| label.starts_with(&prefix))
        })
        .expect("the shown card offers the use button");
        announcements.clear();
        button.emit_clicked();
        let told = en_with(
            "ui-layouts-used-notice",
            &[("layout", &layout), ("place", &en("ui-layouts-all-areas"))],
        );
        assert_announced(&announcements, &told, "using the layout");
        window.destroy();
    });
}
