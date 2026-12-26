// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The About page in a real preferences window, once per compiled look: the page shows what the
//! core tree declares (`tessera_ui::preferences::pages::about::page`), in its order and in every
//! language, the controls of the tree answer to their search anchors, the copy keeps the
//! keyboard focus, the action that reads the snapshot again announces itself, and no link is
//! drawn.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences -- about:: --test-threads=1`.

use crate::support;

mod environment_chips;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use support::{find_named, find_stack_with, find_typed, looks, settle, wait_until};
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about::page;
use tessera_ui::preferences::{
    AboutPaneModel, AboutState, DiagnosticRow, DiagnosticSummary, SessionKind, WindowManagerId,
};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::present_preferences;

/// The width of the tight form, where the chrome gives up what the compact form kept.
const NARROW_WIDTH: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.tight_width() as i32;

struct Open {
    _app: gtk4::Application,
    window: gtk4::ApplicationWindow,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
}

impl Open {
    fn about(id: &str, look: &Rc<dyn GtkLook>, about: AboutPaneModel, locale: &str) -> Self {
        let mut model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
        model.about = about;
        Self::with_model(id, look, model)
    }

    /// The window of `model`, opened on the About section.
    fn with_model(id: &str, look: &Rc<dyn GtkLook>, mut model: PreferencesModel) -> Self {
        gtk4::init().expect("GTK display is available");
        let app = support::application(format!("app.tesseratiling.test.preferencesAbout.{id}"));

        model.active_tab = SectionId::About;
        let changes = Rc::new(RefCell::new(Vec::new()));
        let window = present_preferences(&app, &**look, &model, {
            let changes = Rc::clone(&changes);
            Rc::new(move |change| changes.borrow_mut().push(change))
        });
        window.present();
        settle();

        Self {
            _app: app,
            window,
            changes,
        }
    }

    fn root(&self) -> gtk4::Widget {
        self.window.clone().upcast()
    }

    fn named(&self, name: &str) -> gtk4::Widget {
        find_named(&self.root(), name).unwrap_or_else(|| panic!("no widget named {name}"))
    }
}

fn environment() -> AboutPaneModel {
    AboutPaneModel {
        ui_provider: "GTK 4".into(),
        toolkit_version: String::new(),
        session: SessionKind::desktop(None, Some("x11")),
        window_manager: WindowManagerId::Named("xfwm4 4.20".into()),
        language: "Português (Brasil)".into(),
    }
}

/// Every widget under `root` named `name`.
fn widgets_named(root: &gtk4::Widget, name: &str) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    support::walk(root, &mut |widget| {
        if widget.widget_name() == name {
            found.push(widget.clone());
        }
    });
    found
}

/// A snapshot of a session with `windows` managed windows on two monitors.
fn summary(windows: usize) -> DiagnosticSummary {
    DiagnosticSummary {
        layout: tessera_core::layout::LayoutId::Tall,
        scope: tessera_ui::ScopeChoice::AllOutputs,
        arrangement: tessera_ui::ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into(), "DP-2".into()],
        window_count: windows,
        managed_window_count: windows,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    }
}

/// A session that reported every fact and a snapshot with nothing wrong.
fn quiet(locale: &str) -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.about = environment();
    model.debug.diagnostic_summary = Some(summary(4));
    model
}

/// A session with something to warn about: a diagnostic the session mapped and a save that
/// failed.
fn troubled(locale: &str) -> PreferencesModel {
    let mut model = quiet(locale);
    model
        .debug
        .diagnostic_summary
        .as_mut()
        .expect("a snapshot")
        .config_warnings = vec![DiagnosticRow {
        message_id: tessera_i18n::ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE,
        args: vec![("index", "7".to_owned())],
    }];
    model.debug.last_write_failure = Some("read-only file system".to_owned());
    model
}

/// What the core declares for `model`: the page tree of the About section.
fn declared(model: &PreferencesModel, locale: &str) -> TreeNode {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let english = Rc::new(Localizer::with_locale(locale));
    let mut model = model.clone();
    model.debug.runtime = model.debug.runtime.clone().with_host_fact(
        "gtk",
        &format!(
            "{}.{}.{}",
            gtk4::major_version(),
            gtk4::minor_version(),
            gtk4::micro_version()
        ),
    );
    page(&content, &AboutState::new(model.clone(), english), &model)
}

/// The texts a node and its descendants show, in the order the tree declares them. A card is
/// named for assistive technology only (its heading is its own node), as is a switch (the title
/// of its row, an earlier node, draws that name), and a fact the session reported shows its own
/// text, not the catalog words that name it.
fn declared_texts(node: &TreeNode, localizer: &Localizer, out: &mut Vec<String>) {
    match (node.kind, &node.state) {
        (NodeKind::Card | NodeKind::Switch, _) => {}
        (NodeKind::Info | NodeKind::Chip, NodeState::Text(data)) => out.push(data.clone()),
        _ => out.extend(node.text.iter().map(|text| text.resolve(localizer))),
    }
    for child in &node.children {
        declared_texts(child, localizer, out);
    }
}

/// The first of `expected` that the page shows before a text declared ahead of it: the texts
/// the page lacks are the business of another test, so only those it shows are compared.
fn first_out_of_order(expected: &[String], shown: &[String]) -> Option<String> {
    let mut from = 0;
    for text in expected.iter().filter(|text| shown.contains(text)) {
        match shown[from..].iter().position(|candidate| candidate == text) {
            Some(place) => from += place + 1,
            None => return Some(text.clone()),
        }
    }
    None
}

/// Every scene the page is checked against: what the session reported, in two languages.
fn scenes() -> Vec<(&'static str, &'static str, PreferencesModel)> {
    let mut scenes = Vec::new();
    for locale in ["en", "pt-BR"] {
        scenes.push(("quiet", locale, quiet(locale)));
        scenes.push(("troubled", locale, troubled(locale)));
    }
    // A session with no snapshot: the page says so.
    for locale in ["en", "pt-BR"] {
        let mut model = quiet(locale);
        model.debug.diagnostic_summary = None;
        scenes.push(("blank", locale, model));
    }
    scenes
}

/// The About page is the tree of the core: every text it declares is on the page, and the
/// texts it shows keep the order the tree declares them in. Both looks are checked before the
/// test fails, so a failure names every look that departs from the tree.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_shows_the_core_tree_in_its_order() {
    crate::support::synced(|| {
        let mut departures = Vec::new();
        for (style, look) in looks() {
            for (scene, locale, model) in scenes() {
                let open = Open::with_model(
                    &format!("texts.{scene}.{locale}.{style}"),
                    &look,
                    model.clone(),
                );
                let mut expected = Vec::new();
                declared_texts(
                    &declared(&model, locale),
                    &Localizer::with_locale(locale),
                    &mut expected,
                );
                let shown = page_texts(&open);
                let missing: Vec<&String> = expected
                    .iter()
                    .filter(|text| !shown.contains(text))
                    .collect();
                if !missing.is_empty() {
                    departures.push(format!(
                        "{style} {scene} {locale}: the page lacks {missing:?}"
                    ));
                }
                if let Some(text) = first_out_of_order(&expected, &shown) {
                    departures.push(format!(
                        "{style} {scene} {locale}: {text:?} is out of the tree's order"
                    ));
                }
                open.window.destroy();
            }
        }
        assert!(
            departures.is_empty(),
            "the page departs from the core tree:\n{}",
            departures.join("\n")
        );
    })
}

/// Whether the page shows the fact `title` with the value `value` right after it: the Session
/// card draws a row's label and its value one after the other, so a stray `value` elsewhere on
/// the page does not count.
fn shows_row(texts: &[String], title: &str, value: &str) -> bool {
    texts
        .windows(2)
        .any(|pair| pair[0] == title && pair[1] == value)
}

/// The controls the tree declares are the ones the search jumps to: each answers to its
/// anchor, once, with the control the tree declares (a button stays a button).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tree_controls_answer_to_their_search_anchors() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(&format!("anchors.{style}"), &look, environment(), "en");
            support::open_folds(&open.root());
            for anchor in [
                "about.copy",
                tessera_ui::preferences::pages::about::DEBUG_REFRESH,
                tessera_ui::preferences::pages::about::DEBUG_COPY,
                tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
                "debug.recovery-relaunch",
                "debug.recovery-quit",
                "about.license-view",
            ] {
                let widgets = widgets_named(&open.root(), anchor);
                assert_eq!(widgets.len(), 1, "{style}: {anchor} names one widget");
                assert!(
                    widgets[0].is::<gtk4::Button>()
                        || find_typed::<gtk4::Button>(&widgets[0]).is_some(),
                    "{style}: {anchor} is a button"
                );
            }
            for anchor in [
                "about.version",
                "about.license",
                "about.interface",
                "about.session",
                "about.window-manager",
                "about.language",
            ] {
                assert_eq!(
                    widgets_named(&open.root(), anchor).len(),
                    1,
                    "{style}: {anchor} names one widget"
                );
            }
        }
    })
}

/// The license is a note and a button that opens the whole text on the site: no dialog, no
/// inline text, no link.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_license_is_a_note_and_a_button_to_the_full_text() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(&format!("license.{style}"), &look, environment(), "en");
            support::open_folds(&open.root());
            let texts = page_texts(&open);
            assert!(
                !texts
                    .iter()
                    .any(|text| text.contains("Permission is hereby granted")),
                "{style}: the full text is not inline: {texts:?}"
            );
            let view = open
                .named("about.license-view")
                .downcast::<gtk4::Button>()
                .expect("the view button");
            assert!(
                !view.is::<gtk4::LinkButton>() && license_dialog().is_none(),
                "{style}: a plain button, and no dialog is built for the text"
            );
            let page = find_stack_with(&open.root(), "about")
                .expect("the section stack")
                .child_by_name("about")
                .expect("the About page");
            assert!(
                find_typed::<gtk4::LinkButton>(&page).is_none(),
                "{style}: the About page draws no link"
            );
        }
    })
}

/// The license dialog of the old card, found among the toplevels: it no longer exists.
fn license_dialog() -> Option<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|window| window.downcast::<gtk4::Window>().ok())
        .find(|window| window.widget_name() == "license-dialog")
}

/// The texts of the About page, in reading order.
fn page_texts(open: &Open) -> Vec<String> {
    let stack = find_stack_with(&open.root(), "about").expect("the section stack");
    let page = stack.child_by_name("about").expect("the About page");
    // What a closed fold holds has no widget yet: the page shows it once the folds are open.
    support::open_folds(&page);
    let mut texts = Vec::new();
    support::texts_under(&page, &mut texts);

    texts
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_portuguese_copy_button_stays_on_one_line_at_full_width() {
    if !crate::support::test_env::require_profile(
        "the_portuguese_copy_button_stays_on_one_line_at_full_width",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(
                &format!("copyWidth.{style}"),
                &look,
                AboutPaneModel {
                    ui_provider: "libadwaita 1.10.0".into(),
                    toolkit_version: String::new(),
                    session: SessionKind::desktop(Some("GNOME"), Some("wayland")),
                    window_manager: WindowManagerId::GnomeShell,
                    language: "Português (Brasil)".into(),
                },
                "pt-BR",
            );
            // GTK counts the window's own margin in its default size, around the content.
            let (margin, _) = open.window.surface_transform();
            let margin = 2 * margin as i32;
            open.window.set_default_size(
                tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32 + margin,
                780 + margin,
            );
            settle();
            let copy = open.named("about.copy");
            let label = find_typed::<gtk4::Label>(&copy).expect("copy has a label");
            assert_eq!(
                label.layout().line_count(),
                1,
                "{style}: copy fits one line"
            );
            // The width asked for is the surface's without a compositor and the window's
            // beside the client-side shadow with one.
            let wanted = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32;
            assert!(
                [
                    support::surface_size(&open.window).0,
                    open.window.width(),
                    open.window.width() - margin,
                ]
                .contains(&wanted),
                "{style}: no wider window"
            );
            // The minimum comes down first: a default under the held minimum is lifted back to
            // it, and the window never shrinks. GTK counts the margin in the default size.
            tessera_ui_gtk_toolkit::preferences::hold_width(&open.window, NARROW_WIDTH);
            open.window
                .set_default_size(NARROW_WIDTH + margin, 780 + margin);
            // The window's width counts the margin or not, by the GTK version.
            support::settle_until("narrow window fits", || {
                open.window.width() <= NARROW_WIDTH + margin
            });
            let page = find_stack_with(&open.root(), "about")
                .expect("the section stack")
                .child_by_name("about")
                .expect("the About page");
            let bounds = copy.compute_bounds(&page).expect("copy is inside the page");
            assert!(
                bounds.x() >= 0.0 && bounds.x() + bounds.width() <= page.width() as f32,
                "{style}: narrow copy stays inside the page"
            );
            assert!(
                open.window.width() <= NARROW_WIDTH + margin,
                "{style}: narrow window remains narrow"
            );
        }
    })
}

/// Refresh belongs to the session, not the window header, and reads the injected snapshot.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refreshing_diagnostics_updates_the_session_and_report_without_editing_preferences() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let app = support::application(format!(
                "app.tesseratiling.test.preferencesAbout.refresh.{style}"
            ));
            let windows = Rc::new(Cell::new(1));
            let snapshot = {
                let windows = Rc::clone(&windows);
                move || {
                    let mut model = PreferencesModel::from_config(
                        Settings::default(),
                        &crate::support::en_localizer(),
                    );
                    model.active_tab = SectionId::About;
                    model.debug.diagnostic_summary = Some(summary(windows.get()));
                    model.debug.last_write_failure =
                        Some(format!("write failure {}", windows.get()));
                    model
                }
            };
            let changes = Rc::new(RefCell::new(Vec::new()));
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let changes = Rc::clone(&changes);
                    move |change| {
                        changes.borrow_mut().push(change);
                        Ok(())
                    }
                },
            );
            app.activate_action("preferences", None);
            settle();
            let window = app.windows()[0].clone();
            let root = window.clone().upcast::<gtk4::Widget>();
            let refresh = find_named(&root, tessera_ui::preferences::pages::about::DEBUG_REFRESH)
                .expect("the session offers refresh")
                .downcast::<gtk4::Button>()
                .expect("refresh is a native button");
            let english = crate::support::en_localizer();
            assert_eq!(
                refresh.label().as_deref(),
                Some(english.text("ui-debug-refresh").as_str())
            );
            let page = find_stack_with(&root, "about")
                .expect("the page stack")
                .child_by_name("about")
                .expect("the About page");
            assert!(
                refresh.is_ancestor(&page),
                "{style}: refresh is in the page"
            );
            windows.set(7);
            refresh.emit_clicked();
            settle();
            support::open_folds(&page);
            let mut texts = Vec::new();
            support::texts_under(&page, &mut texts);
            let windows_text = 7.to_string();
            assert!(
                shows_row(
                    &texts,
                    &english.text("ui-debug-session-row-windows"),
                    &windows_text,
                ),
                "{style}: fresh session count: {texts:?}"
            );
            assert!(
                texts.iter().any(|text| text.contains("write failure 7")),
                "{style}: fresh warnings"
            );
            assert!(
                !texts.iter().any(|text| text.contains("write failure 1")),
                "{style}: old warning removed"
            );
            find_named(&root, tessera_ui::preferences::pages::about::DEBUG_COPY)
                .unwrap()
                .downcast::<gtk4::Button>()
                .unwrap()
                .emit_clicked();
            let technical = clipboard_text(&refresh.clone().upcast());
            assert!(
                technical.contains("windows=7;")
                    && technical.contains("write_failure: write%20failure%207"),
                "{style}: fresh technical report: {technical}"
            );
            assert_eq!(
                *changes.borrow(),
                [PreferencesChange::ReloadConfiguration],
                "{style}: refresh reads the file again and writes no preference"
            );
            window.destroy();
        }
    })
}

/// Recovery is one paragraph and, under it, the three buttons side by side.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_recovery_fold_has_one_paragraph_and_three_buttons_side_by_side() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(&format!("recovery.{style}"), &look, environment(), "en");
            support::open_folds(&open.root());
            let english = crate::support::en_localizer();
            let texts = page_texts(&open);
            let hint = english.text("ui-debug-recovery-hint");
            assert_eq!(
                texts.iter().filter(|text| **text == hint).count(),
                1,
                "{style}: one paragraph in {texts:?}"
            );
            for label in [
                english.text("ui-button-reset-layouts"),
                english.text("ui-tray-relaunch"),
                english.text("ui-tray-quit"),
            ] {
                assert!(texts.contains(&label), "{style}: no {label:?} in {texts:?}");
            }
            let reset = open.named(tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS);
            let relaunch = open.named("debug.recovery-relaunch");
            let quit = open.named("debug.recovery-quit");
            let row = reset
                .parent()
                .and_then(|child| child.parent())
                .expect("the buttons share a row");
            assert_eq!(
                relaunch.parent().and_then(|child| child.parent()).as_ref(),
                Some(&row),
                "{style}"
            );
            assert_eq!(
                quit.parent().and_then(|child| child.parent()).as_ref(),
                Some(&row),
                "{style}"
            );
            let row = row
                .downcast::<gtk4::FlowBox>()
                .expect("the row is a flow box");
            assert_eq!(row.orientation(), gtk4::Orientation::Horizontal, "{style}");
        }
    })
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
fn copying_the_environment_keeps_focus() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(&format!("copy.{style}"), &look, environment(), "en");
            // A Wayland compositor keeps a selection only from the client that holds the keyboard
            // focus and cancels any other: a reader's click focuses the window first, so the
            // copy waits for that focus.
            assert!(
                wait_until(|| open.window.is_active()),
                "{style}: the window takes the keyboard focus"
            );
            let copy = open
                .named("about.copy")
                .downcast::<gtk4::Button>()
                .expect("copy is a button");
            copy.grab_focus();
            copy.emit_clicked();
            settle();

            let text = clipboard_text(copy.upcast_ref());
            assert!(
                text.starts_with(&format!("Tessera {}", env!("CARGO_PKG_VERSION"))),
                "{style}: {text:?}"
            );
            let english = crate::support::en_localizer();
            for (label, value) in [
                ("ui-label-about-interface", "GTK 4"),
                ("ui-label-about-session", "X11"),
                ("ui-label-about-window-manager", "xfwm4 4.20"),
                ("ui-label-about-language", "Português (Brasil)"),
            ] {
                let line = format!("{}: {value}", english.text(label));
                assert!(text.contains(&line), "{style}: {line} in {text:?}");
            }
            assert_eq!(
                gtk4::prelude::GtkWindowExt::focus(&open.window).as_ref(),
                Some(copy.upcast_ref()),
                "{style}: the focus stays on the copy button"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: reports no change"
            );
        }
    })
}

/// Refreshing rewrites the page's data in place: the button that was activated is still the
/// same widget, keeps the keyboard focus and keeps its focus ring.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refreshing_keeps_the_same_button_focused_with_its_ring() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::about(
                &format!("refresh-focus.{style}"),
                &look,
                environment(),
                "en",
            );
            let refresh = open
                .named(tessera_ui::preferences::pages::about::DEBUG_REFRESH)
                .downcast::<gtk4::Button>()
                .expect("refresh is a button");
            open.window.set_focus_visible(true);
            refresh.grab_focus();
            settle();
            for activation in ["first", "second"] {
                refresh.emit_clicked();
                settle();
                let after = open
                    .named(tessera_ui::preferences::pages::about::DEBUG_REFRESH)
                    .downcast::<gtk4::Button>()
                    .expect("refresh is a button");
                assert_eq!(after, refresh, "{style}: {activation}: same widget");
                assert_eq!(
                    gtk4::prelude::GtkWindowExt::focus(&open.window).as_ref(),
                    Some(refresh.upcast_ref()),
                    "{style}: {activation}: the window focus stays on refresh"
                );
                assert!(refresh.has_focus(), "{style}: {activation}: has focus");
                assert!(
                    refresh
                        .state_flags()
                        .contains(gtk4::StateFlags::FOCUS_VISIBLE),
                    "{style}: {activation}: the focus ring is visible"
                );
            }
        }
    })
}

/// One activation of refresh is spoken once, the first one included, even before a screen
/// reader has read the tree. Needs the registry of the `all` live session.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refreshing_announces_the_outcome_once_per_activation() {
    if !support::atspi::registry_or_unrun("refreshing_announces_the_outcome_once") {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            // The session holds a snapshot: without one, refresh says the snapshot is missing.
            let mut model =
                PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
            model.about = environment();
            model.debug.diagnostic_summary = Some(summary(4));
            let open = Open::with_model(&format!("refresh-announce.{style}"), &look, model);
            let announcements = support::atspi::Announcements::subscribe();
            let refresh = open
                .named(tessera_ui::preferences::pages::about::DEBUG_REFRESH)
                .downcast::<gtk4::Button>()
                .expect("refresh is a button");
            refresh.grab_focus();
            settle();
            let refreshed = crate::support::en("ui-debug-refreshed");
            for activation in ["first", "second", "third"] {
                announcements.clear();
                refresh.emit_clicked();
                assert!(
                    announcements.wait_for(&refreshed),
                    "{style}: {activation}: never announced"
                );
                support::pump_for(std::time::Duration::from_millis(1000));
                let times = announcements
                    .all()
                    .iter()
                    .filter(|(text, _)| *text == refreshed)
                    .count();
                assert_eq!(times, 1, "{style}: {activation}: announced {times} times");
            }
        }
    })
}

/// The section the window shows: the stack child, the header title and the
/// navigation entry all name it.
fn shown_section(window: &gtk4::Window) -> (Option<String>, String, Option<String>) {
    let root: gtk4::Widget = window.clone().upcast();
    let stack = find_stack_with(&root, "about").expect("the section stack");
    // The page title is the page's level-1 heading; the sidebar's group headers are
    // headings too, of a lower level, and come first in tree order.
    let title = support::find_widget(&root, &|widget| {
        widget.is::<gtk4::Label>()
            && widget.accessible_role() == gtk4::AccessibleRole::Heading
            && support::accessible_level_is(widget, 1)
    })
    .and_downcast::<gtk4::Label>()
    .expect("the header title");
    // The section list is the one list box whose selected row is a section.
    let selected = support::find_widget(&root, &|widget| {
        widget.downcast_ref::<gtk4::ListBox>().is_some_and(|list| {
            list.selected_row().is_some_and(|row| {
                SectionId::all()
                    .iter()
                    .any(|section| section.id() == row.widget_name())
            })
        })
    })
    .and_downcast::<gtk4::ListBox>()
    .and_then(|list| list.selected_row())
    .map(|row| row.widget_name().to_string());

    (
        stack.visible_child_name().map(|name| name.to_string()),
        title.text().to_string(),
        selected,
    )
}

/// Opening Diagnostics from About and then rebuilding the window (a language
/// switch): the new window shows, in the new language, the one section the
/// carried anchor names (General), with the stack and the header agreeing,
/// and the About page is still built.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_rebuilt_after_open_diagnostics_shows_one_consistent_section() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app = support::application(format!(
                "app.tesseratiling.test.preferencesAbout.rebuild.{style}"
            ));

            let language = Rc::new(Cell::new("en"));
            let snapshot = {
                let language = Rc::clone(&language);
                move || {
                    let mut model = PreferencesModel::from_config(
                        Settings::default(),
                        &Localizer::with_locale(language.get()),
                    );
                    model.active_tab = SectionId::About;
                    model.about = environment();
                    model
                }
            };
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot.clone(),
                move |change| {
                    if let PreferencesChange::SetLanguage(choice) = change {
                        language.set(Localizer::with_locale(choice.unwrap_or("en")).locale());
                    }
                    Ok(())
                },
            );

            let english = crate::support::en_localizer();
            let portuguese = Localizer::with_locale("pt-BR");
            app.activate_action("preferences", None);
            settle();
            let opened = app.windows()[0].clone();
            let about_title = (
                Some("about".to_owned()),
                tessera_ui::preferences::sections::section_header_title(SectionId::About, &english),
                Some("about".to_owned()),
            );
            assert_eq!(
                shown_section(&opened),
                about_title,
                "{style}: opens on About"
            );

            let root: gtk4::Widget = opened.clone().upcast();
            let stack = find_stack_with(&root, "application").expect("the section stack");
            stack.set_visible_child_name(SectionId::Application.id());
            settle();

            let position = tessera_i18n::shipped_locales()
                .iter()
                .position(|locale| *locale == "pt-BR")
                .expect("pt-BR is shipped")
                + 1;
            find_named(&root, "application.language")
                .expect("the language selector")
                .set_property("selected", u32::try_from(position).unwrap());
            settle();

            let rebuilt = app.windows()[0].clone();
            assert_ne!(
                rebuilt, opened,
                "{style}: the language switch rebuilt the window"
            );
            // The rebuilt window goes to the section holding the control that
            // asked for it (the carried anchor), not to the snapshot's
            // `active_tab`; the stack and the header must agree on it.
            assert_eq!(
                shown_section(&rebuilt),
                (
                    Some("application".to_owned()),
                    tessera_ui::preferences::sections::section_header_title(
                        SectionId::Application,
                        &portuguese,
                    ),
                    Some("application".to_owned()),
                ),
                "{style}: the rebuilt window shows the section of the language selector, in the new language"
            );
            let rebuilt_root: gtk4::Widget = rebuilt.clone().upcast();
            let rebuilt_stack =
                find_stack_with(&rebuilt_root, "about").expect("the rebuilt section stack");
            rebuilt_stack.set_visible_child_name(SectionId::About.id());
            settle();
            assert!(
                find_named(&rebuilt_root, "about.copy").is_some(),
                "{style}: the About page is the one built"
            );

            for window in app.windows() {
                window.destroy();
            }
        }
    })
}
