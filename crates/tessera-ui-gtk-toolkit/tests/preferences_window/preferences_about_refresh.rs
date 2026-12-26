// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page is the tree `tessera-ui` declares, realized by the peers of the look: the
//! Refresh button keeps the keyboard focus and the outcome is announced once per press
//! (WCAG 2.4.7, 4.1.3), the copy button puts the version and the environment on the
//! clipboard, and the anchors the search names are the ones the page mounts.
//!
//! Focus: the `gnome-wayland` live session runs `cargo test -p tessera-ui-gtk --test preferences_window preferences_about_refresh::`.
//! The announcement count needs the AT-SPI registry of the `all` live session; without
//! it that test prints `UNRUN`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::atspi::{Announcements, registry_or_unrun};
use crate::support::{each_look, find_named, wait_until};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui_gtk_toolkit::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

fn model() -> PreferencesModel {
    PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    )
}

/// A model whose session holds a snapshot: refresh says the snapshot is missing without one.
fn snapshot_model() -> PreferencesModel {
    let mut model = model();
    model.debug.diagnostic_summary = Some(tessera_ui::preferences::DiagnosticSummary {
        layout: tessera_core::layout::LayoutId::Tall,
        scope: tessera_ui::ScopeChoice::AllOutputs,
        arrangement: tessera_ui::ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into()],
        window_count: 2,
        managed_window_count: 2,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    });
    model
}

fn open(
    style: &str,
    look: &dyn GtkLook,
) -> (gtk4::Application, gtk4::ApplicationWindow, gtk4::Button) {
    open_with(style, look, Rc::new(model))
}

fn open_with(
    style: &str,
    look: &dyn GtkLook,
    model: Rc<dyn Fn() -> PreferencesModel>,
) -> (gtk4::Application, gtk4::ApplicationWindow, gtk4::Button) {
    let app = support::application(format!("app.tesseratiling.test.aboutRefresh.{style}"));
    let services = PreferencesServices::new(model, Rc::new(|_| Ok(())));
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(&app, look, &services);
    window.present();
    let stack = support::section_stack(window.upcast_ref());
    stack.set_visible_child_name("about");
    assert!(
        wait_until(|| stack.is_mapped()),
        "{style}: the About page is on screen"
    );
    support::settle();
    let refresh = find_named(
        window.upcast_ref(),
        tessera_ui::preferences::pages::about::DEBUG_REFRESH,
    )
    .expect("the page offers refresh")
    .downcast::<gtk4::Button>()
    .expect("refresh is a button");
    (app, window, refresh)
}

/// The text the clipboard holds, read the way a paste would.
fn clipboard_text(widget: &gtk4::Widget) -> String {
    let clipboard = widget.clipboard();
    let read = Rc::new(RefCell::new(None));
    gtk4::glib::MainContext::default().spawn_local({
        let read = Rc::clone(&read);
        async move {
            *read.borrow_mut() = Some(clipboard.read_text_future().await);
        }
    });
    assert!(
        wait_until(|| read.borrow().is_some()),
        "the clipboard answers"
    );
    let text = read.borrow_mut().take().expect("answered");
    text.expect("the clipboard holds text")
        .expect("the clipboard holds a string")
        .to_string()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refresh_keeps_the_keyboard_focus_on_its_button() {
    each_look(|style, look| {
        let (_app, window, refresh) = open(style, look.as_ref());
        window.set_focus_visible(true);
        refresh.grab_focus();
        refresh.emit_clicked();
        support::settle();
        assert!(
            GtkWindowExt::focus(&window).as_ref() == Some(refresh.upcast_ref()),
            "{style}: the focus stays on Refresh, it is on {:?}",
            GtkWindowExt::focus(&window)
        );
        assert!(
            refresh
                .state_flags()
                .contains(gtk4::StateFlags::FOCUS_VISIBLE),
            "{style}: the focus ring is still drawn"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refresh_is_announced_once_per_press() {
    if !registry_or_unrun("refresh_is_announced_once_per_press") {
        return;
    }
    let refreshed = Localizer::with_locale("en").text("ui-debug-refreshed");
    each_look(move |style, look| {
        let (_app, window, refresh) = open_with(style, look.as_ref(), Rc::new(snapshot_model));
        let announcements = Announcements::listen();
        announcements.clear();
        refresh.emit_clicked();
        assert!(announcements.wait_for(&refreshed), "{style}: announced");
        support::settle_announcement();
        let count = announcements
            .all()
            .iter()
            .filter(|(text, _)| *text == refreshed)
            .count();
        assert_eq!(count, 1, "{style}: announced {count} times");
        window.destroy();
    });
}

/// The real keyboard path: Enter on the focused button, the first press included.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn first_enter_on_refresh_keeps_the_ring_and_announces_once() {
    if !registry_or_unrun("first_enter_on_refresh") {
        return;
    }
    let refreshed = Localizer::with_locale("en").text("ui-debug-refreshed");
    each_look(move |style, look| {
        let (_app, window, refresh) = open_with(style, look.as_ref(), Rc::new(snapshot_model));
        let announcements = Announcements::listen();
        window.set_focus_visible(true);
        refresh.grab_focus();
        announcements.clear();
        support::press_keys(&window, &["Return"]);
        assert!(announcements.wait_for(&refreshed), "{style}: announced");
        support::settle_announcement();
        let count = announcements
            .all()
            .iter()
            .filter(|(text, _)| *text == refreshed)
            .count();
        assert_eq!(count, 1, "{style}: announced {count} times");
        assert!(
            GtkWindowExt::focus(&window).as_ref() == Some(refresh.upcast_ref())
                && refresh
                    .state_flags()
                    .contains(gtk4::StateFlags::FOCUS_VISIBLE),
            "{style}: ring lost, focus is on {:?}",
            GtkWindowExt::focus(&window)
        );
        window.destroy();
    });
}

/// The other real keyboard path: Space on the focused button keeps the ring and says so once.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn space_on_refresh_keeps_the_ring_and_announces_once() {
    if !registry_or_unrun("space_on_refresh") {
        return;
    }
    let refreshed = Localizer::with_locale("en").text("ui-debug-refreshed");
    each_look(move |style, look| {
        let (_app, window, refresh) = open_with(style, look.as_ref(), Rc::new(snapshot_model));
        let announcements = Announcements::listen();
        window.set_focus_visible(true);
        refresh.grab_focus();
        announcements.clear();
        support::press_keys(&window, &["space"]);
        assert!(announcements.wait_for(&refreshed), "{style}: announced");
        support::settle_announcement();
        let count = announcements
            .all()
            .iter()
            .filter(|(text, _)| *text == refreshed)
            .count();
        assert_eq!(count, 1, "{style}: announced {count} times");
        assert!(
            GtkWindowExt::focus(&window).as_ref() == Some(refresh.upcast_ref())
                && refresh
                    .state_flags()
                    .contains(gtk4::StateFlags::FOCUS_VISIBLE),
            "{style}: ring lost, focus is on {:?}",
            GtkWindowExt::focus(&window)
        );
        window.destroy();
    });
}

/// The page is the tree the core declares, realized by the look: the card, the buttons and the
/// facts are the peers of its nodes, found by the anchors the search names.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_is_realized_from_the_core_tree() {
    each_look(|style, look| {
        let (_app, window, _refresh) = open(style, look.as_ref());
        assert!(
            find_named(window.upcast_ref(), "preferences/window/content/page:about").is_some(),
            "{style}: the page names its root by its node id"
        );
        assert!(
            find_named(window.upcast_ref(), "tessera-about-brand-card").is_some(),
            "{style}: the identity card keeps its name"
        );
        for anchor in [
            "about.copy",
            "about.version",
            "about.interface",
            "about.session",
            "about.window-manager",
            "about.language",
            "about.license",
            "about.license-view",
            tessera_ui::preferences::pages::about::DEBUG_REFRESH,
            tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
            "debug.recovery-relaunch",
            "debug.recovery-quit",
            tessera_ui::preferences::pages::about::DEBUG_COPY,
            "debug.show-info",
        ] {
            assert!(
                find_named(window.upcast_ref(), anchor).is_some(),
                "{style}: the page offers {anchor}"
            );
        }
        for anchor in [
            "about.copy",
            tessera_ui::preferences::pages::about::DEBUG_COPY,
            tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
        ] {
            assert!(
                find_named(window.upcast_ref(), anchor)
                    .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
                    .is_some(),
                "{style}: {anchor} is a button"
            );
        }
        window.destroy();
    });
}

/// Copying the identity says so on every press, and the focus stays on the button.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn copy_is_announced_on_every_press_and_keeps_the_focus() {
    if !registry_or_unrun("copy_is_announced_on_every_press_and_keeps_the_focus") {
        return;
    }
    let confirmed = Localizer::with_locale("en").text("ui-about-copy-confirmed");
    each_look(move |style, look| {
        let (_app, window, _refresh) = open(style, look.as_ref());
        let copy = find_named(window.upcast_ref(), "about.copy")
            .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
            .expect("the page offers copy");
        let announcements = Announcements::listen();
        copy.grab_focus();
        announcements.clear();
        for _ in 0..2 {
            copy.emit_clicked();
            support::settle_announcement();
        }
        let count = announcements
            .all()
            .iter()
            .filter(|(text, _)| *text == confirmed)
            .count();
        assert_eq!(count, 2, "{style}: announced {count} times for two presses");
        assert!(
            GtkWindowExt::focus(&window).as_ref() == Some(copy.upcast_ref()),
            "{style}: the focus stays on Copy"
        );
        window.destroy();
    });
}

/// The copy button puts the version and the environment on the clipboard: the text is the one
/// the core states, not a line the page writes of its own.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn copying_puts_the_version_and_the_environment_on_the_clipboard() {
    each_look(|style, look| {
        let (_app, window, _refresh) = open(style, look.as_ref());
        let copy = find_named(window.upcast_ref(), "about.copy")
            .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
            .expect("the page offers copy");
        copy.emit_clicked();
        support::settle();
        let text = clipboard_text(copy.upcast_ref());
        assert!(
            text.contains("Tessera") && text.contains("License"),
            "{style}: the clipboard holds the version and the license: {text:?}"
        );
        window.destroy();
    });
}

/// A copy the system does not keep is not reported as copied: when another client takes the
/// clipboard before the copy settles (as a compositor that cancels the offer does), the page says
/// the text was not kept and never says it was copied.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_copy_another_client_takes_over_is_reported_as_not_kept() {
    let english = Localizer::with_locale("en");
    let confirmed = english.text("ui-about-copy-confirmed");
    let not_kept = english.text(tessera_i18n::ids::ERROR_UI_CLIPBOARD_NOT_KEPT.as_str());
    each_look(move |style, look| {
        let (_app, window, _refresh) = open(style, look.as_ref());
        // Only X11 lets another client take the clipboard at will; a Wayland compositor gives
        // it to the focused client alone. Every harness of these tests gives a private X server.
        assert_eq!(
            WidgetExt::display(&window).type_().name(),
            "GdkX11Display",
            "{style}: the test needs the private X11 display of its harness"
        );
        let copy = find_named(window.upcast_ref(), "about.copy")
            .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
            .expect("the page offers copy");
        // Another client of the same display: taking the clipboard from it is what the system
        // does to Tessera's offer.
        let name = WidgetExt::display(&window).name();
        let other = gtk4::gdk::Display::open(Some(name.as_str())).expect("a second connection");
        copy.emit_clicked();
        other.clipboard().set_text("another client");
        let shows = |text: &str| {
            let mut texts = Vec::new();
            support::texts_under(window.upcast_ref(), &mut texts);
            texts.iter().any(|shown| shown == text)
        };
        assert!(
            wait_until(|| shows(&not_kept)),
            "{style}: the page says the text was not kept"
        );
        assert!(
            !shows(&confirmed),
            "{style}: the page never says it was copied"
        );
        other.close();
        window.destroy();
    });
}

/// The count of the shortcut conflicts is one line of the warnings banner, with the way to the
/// Shortcuts page under it: the core declares it as a note, so it reads as text, not as a
/// heading, and the button is the only control of the banner.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_conflict_count_is_a_note_line_of_the_warnings_banner() {
    each_look(move |style, look| {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", 1);
        let count = Localizer::with_locale("en").text_with("hud-problem-keys", &args);
        let conflicted = || {
            let mut model = model();
            model.shortcuts.collisions = vec![tessera_ui::preferences::ShortcutCollisionRow {
                command: "focus-main".to_owned(),
                accelerator: "<Alt>Return".to_owned(),
                owner: "xfce4-terminal".to_owned(),
            }];
            model
        };
        let (_app, window, _refresh) = open_with(style, look.as_ref(), Rc::new(conflicted));
        let line = support::widgets_under(window.upcast_ref())
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .find(|label| label.text() == count.as_str())
            .unwrap_or_else(|| panic!("{style}: the page says {count:?}"));
        assert_eq!(
            line.accessible_role(),
            gtk4::AccessibleRole::Label,
            "{style}: the count is a line of text, the banner is what warns"
        );
        let open_shortcuts = support::open_shortcuts_node();
        let see = find_named(window.upcast_ref(), &open_shortcuts)
            .and_then(|widget| widget.downcast::<gtk4::Button>().ok())
            .expect("the banner offers the way to Shortcuts");
        assert!(see.is_visible(), "{style}: the way to Shortcuts is shown");
        window.destroy();
    });
}

/// The Session card's rows are ruled apart as the core declares (`.list > .row + .row`): every
/// row but the first carries the divider class, so the card reads as a ruled list.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn session_rows_carry_the_divider_the_core_declares() {
    each_look(|style, look| {
        let (_app, window, _refresh) = open(style, look.as_ref());
        // The page before it stays mapped while the stack fades to this one.
        let about = support::section_stack(window.upcast_ref())
            .child_by_name("about")
            .expect("the window has the About page");
        let divided = crate::support::widgets_under(&about)
            .iter()
            .filter(|widget| widget.is_mapped() && widget.has_css_class("tessera-divided"))
            // The Help folds carry their own list's rules; only the session rows count here.
            .filter(|widget| {
                !crate::support::widgets_under(widget)
                    .iter()
                    .any(|inner| inner.has_css_class("tessera-fold"))
            })
            .count();
        assert_eq!(
            divided, 2,
            "{style}: three session rows, two rules between them"
        );
        window.destroy();
    });
}

/// The widget's box in the window, the one frame the edges of two widgets are compared in.
fn bounds_in(widget: &gtk4::Widget, window: &gtk4::ApplicationWindow) -> gtk4::graphene::Rect {
    widget
        .compute_bounds(window)
        .expect("a mapped widget has bounds")
}

/// The copy button is placed by the alignment the core declares for the identity row (centered
/// across the line) and the Refresh button by the one of its group (the end of its line).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_copy_is_centered_and_the_refresh_ends_its_line_as_the_core_declares() {
    each_look(|style, look| {
        let (_app, window, refresh) = open(style, look.as_ref());
        let widgets = crate::support::widgets_under(window.upcast_ref());
        let copy = find_named(window.upcast_ref(), "about.copy").expect("the page offers copy");
        let identity = widgets
            .iter()
            .find(|widget| widget.is_mapped() && widget.has_css_class("tessera-identity"))
            .expect("the identity card is on the page");
        let (copy_box, card_box) = (bounds_in(&copy, &window), bounds_in(identity, &window));
        let (copy_middle, card_middle) = (
            copy_box.y() + copy_box.height() / 2.0,
            card_box.y() + card_box.height() / 2.0,
        );
        assert!(
            (copy_middle - card_middle).abs() <= 2.0,
            "{style}: copy is centered on the identity row ({copy_middle} vs {card_middle})"
        );

        let row = widgets
            .iter()
            .find(|widget| widget.is_mapped() && widget.has_css_class("tessera-divided"))
            .expect("the Session card has divided rows");
        let mut card = row.parent();
        while let Some(parent) = card.clone()
            && !parent.has_css_class("tessera-drawn-card")
        {
            card = parent.parent();
        }
        let card_box = bounds_in(&card.expect("the rows stand in a card"), &window);
        let refresh_box = bounds_in(refresh.upcast_ref(), &window);
        assert!(
            (refresh_box.x() + refresh_box.width() - (card_box.x() + card_box.width())).abs()
                <= 1.0,
            "{style}: Refresh ends where the Session card ends"
        );
        window.destroy();
    });
}
