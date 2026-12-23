// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Widget-level proof of the Debug (Diagnostics) section of the preferences
//! window in `en` and `pt-BR`.
//!
//! Navigating to the section exposes the report and its actions with
//! localized labels, the actions work, and a language switch relabels the
//! whole section deterministically. Each test runs once per compiled look (the
//! desktop GTK look, plus libadwaita in a build that loads it). The section
//! lives in a GTK stack, so the tests need a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test debug_section_parity -- --test-threads=1`.
//!
//! The section has no Export control: its action is Copy, and the page reads the
//! session again each time it is shown.

use crate::support;

use support::{
    find_named, find_stack_with, find_typed, for_each_look_locale, looks, looks_like_message_id,
    sections_list, sidebar_rows, texts_under,
};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;

use tessera_ui::preferences::{
    DiagnosticSummary, REPORT_LOCALE_PREFIX, REPORT_TILING_ENABLED_FIELD, REPORT_WINDOWS_FIELD,
    ShortcutCollisionRow,
};
use tessera_ui::tray::TRAY_ACTIONS_MIN_COUNT;
use tessera_ui::{
    ArrangementChoice, PreferencesChange, PreferencesModel, ScopeChoice, SectionId, ShortcutAction,
    TrayAction, TrayMenuItem,
};
use tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME;
use tessera_ui_gtk_toolkit::preferences::{CONSENT_DIALOG_NAME, GtkLook};

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// Every catalog id whose text the Debug section shows while a snapshot exists.
const SECTION_IDS: &[&str] = &[
    "ui-section-debug-advanced",
    "ui-section-debug-summary",
    "ui-debug-snapshot-collected",
    "ui-section-debug-problems",
    "ui-section-debug-details",
    "ui-section-debug-recovery",
    "ui-debug-recovery-hint",
    "ui-button-copy-debug-info",
];

type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

/// What the Diagnostics section shows: its page.
fn debug_texts(session: &Session) -> Vec<String> {
    texts_of(&session.debug_page())
}

fn texts_of(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    texts_under(root, &mut texts);

    texts
}

use support::{settle, settle_until};

fn application(id: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.test.debug_section_parity.{id}"))
}

fn session_snapshot(window_count: usize) -> DiagnosticSummary {
    DiagnosticSummary {
        layout: LayoutId::Tall,
        scope: ScopeChoice::AllOutputs,
        arrangement: ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["HDMI-1".into()],
        window_count,
        managed_window_count: window_count,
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

/// The command actions the Debug page triggers on the application.
const PAGE_ACTIONS: [&str; 2] = ["toggle-tiling", "relaunch-controller"];

/// A snapshot in `locale`'s catalog carrying the shared session snapshot.
fn model_in(locale: &str, windows: usize) -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.debug.diagnostic_summary = Some(session_snapshot(windows));

    model
}

/// One running application: the live window count the refresh reads, the session state the
/// page shows, every change the window reported and every command action the page ran.
struct Session {
    app: gtk4::Application,
    changes: Changes,
    windows: Rc<Cell<usize>>,
    /// Whether the session still reports a snapshot.
    snapshot: Rc<Cell<bool>>,
    actions: Rc<RefCell<Vec<String>>>,
}

impl Session {
    fn start(id: &str, look: &Rc<dyn GtkLook>, locale: &'static str) -> Self {
        Self::start_with(id, look, locale, |_| {})
    }

    /// Like [`Session::start`]; `tweak` edits every model the session reports.
    fn start_with(
        id: &str,
        look: &Rc<dyn GtkLook>,
        locale: &'static str,
        tweak: impl Fn(&mut PreferencesModel) + 'static,
    ) -> Self {
        let language = Rc::new(Cell::new(locale));
        let app = application(id);
        let changes: Changes = Rc::new(RefCell::new(Vec::new()));
        let windows = Rc::new(Cell::new(1));
        let snapshot_available = Rc::new(Cell::new(true));
        let tiling = Rc::new(Cell::new(true));
        let actions: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        for name in PAGE_ACTIONS {
            let action = gtk4::gio::SimpleAction::new(name, None);
            let actions = Rc::clone(&actions);
            let tiling = Rc::clone(&tiling);
            action.connect_activate(move |_, _| {
                actions.borrow_mut().push(name.to_owned());
                if name == "toggle-tiling" {
                    tiling.set(!tiling.get());
                }
            });
            app.add_action(&action);
        }
        let snapshot = {
            let windows = Rc::clone(&windows);
            let snapshot_available = Rc::clone(&snapshot_available);
            let tiling = Rc::clone(&tiling);
            let language = Rc::clone(&language);
            move || {
                let mut model = model_in(language.get(), windows.get());
                // The header switch and the Diagnostics card show the same session fact.
                model.tiling_enabled = tiling.get();
                if let Some(summary) = model.debug.diagnostic_summary.as_mut() {
                    summary.tiling_enabled = tiling.get();
                }
                if !snapshot_available.get() {
                    model.debug.diagnostic_summary = None;
                }
                tweak(&mut model);
                model
            }
        };
        crate::support::configure_with_snapshot(&app, Rc::clone(look), snapshot(), snapshot, {
            let changes = Rc::clone(&changes);
            let language = Rc::clone(&language);
            move |change| {
                if let PreferencesChange::SetLanguage(choice) = &change {
                    language.set(Localizer::with_locale(choice.unwrap_or("en")).locale());
                }
                changes.borrow_mut().push(change);
                Ok(())
            }
        });
        app.activate_action("preferences", None);
        settle();

        Self {
            app,
            changes,
            windows,
            snapshot: snapshot_available,
            actions,
        }
    }

    fn window(&self) -> gtk4::Window {
        let windows = self.app.windows();
        assert_eq!(windows.len(), 1, "exactly one preferences window is open");

        windows[0].clone()
    }

    fn root(&self) -> gtk4::Widget {
        self.window().upcast()
    }

    fn stack(&self) -> gtk4::Stack {
        find_stack_with(&self.root(), "about").expect("the section stack is present")
    }

    /// Clicks the navigation button of `section`, named in `locale`.
    fn navigate(&self, section: SectionId, locale: &str) {
        let title = section.title(&Localizer::with_locale(locale));
        let list = sections_list(&self.root()).expect("the navigation list is present");
        let row = sidebar_rows(&list)
            .into_iter()
            .find(|row| {
                find_typed::<gtk4::Label>(row.upcast_ref())
                    .is_some_and(|label| label.text() == title)
            })
            .unwrap_or_else(|| panic!("no navigation row reads {title:?}"));
        row.emit_activate();
        settle();
        assert_eq!(
            self.stack().visible_child_name().as_deref(),
            Some(section.id())
        );
        // The report, the recovery buttons and the log switch sit in closed folds: a reader
        // opens them, because the page has no widget for a closed body.
        if section == SectionId::About {
            support::open_folds(&self.root());
        }
    }

    fn debug_page(&self) -> gtk4::Widget {
        self.stack()
            .child_by_name("about")
            .expect("the About page exists")
    }

    fn named<T: IsA<gtk4::Widget>>(&self, name: &str) -> T {
        find_named(&self.root(), name)
            .unwrap_or_else(|| panic!("no widget named {name}"))
            .downcast::<T>()
            .unwrap_or_else(|_| panic!("{name} has another type"))
    }

    /// The widget that holds the on/off value of the control `name` names: the control itself,
    /// or the switch inside the row it names.
    fn toggle(&self, name: &str) -> gtk4::Widget {
        toggle_in(&self.named::<gtk4::Widget>(name))
            .unwrap_or_else(|| panic!("{name} holds no switch"))
    }

    /// The accessible name of `control`, as a reader composes it: the `Label` property of its
    /// own, else the text of the label that names it through `LabelledBy`.
    fn accessible_name(&self, control: &gtk4::Widget) -> Option<String> {
        if let Some(name) =
            support::accessible_property_text(control, gtk4::AccessibleProperty::Label)
        {
            return Some(name);
        }
        let targets =
            support::accessible_relation_targets(control, gtk4::AccessibleRelation::LabelledBy)?;
        support::widgets_under(&self.root())
            .into_iter()
            .filter(|widget| targets.contains(&(widget.as_ptr() as usize)))
            .find_map(|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .map(|label| label.text().to_string())
            })
    }

    /// The text of the report: the label the core's tree puts in the fold of the report, the
    /// last line of text before the button that copies it.
    fn report(&self) -> String {
        let mut last = String::new();
        let mut copy_reached = false;
        support::walk(&self.debug_page(), &mut |widget| {
            if copy_reached {
                return;
            }
            if widget.widget_name() == tessera_ui::preferences::pages::about::DEBUG_COPY {
                copy_reached = true;
            } else if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                last = label.text().to_string();
            }
        });
        last
    }

    /// Leaves the About page and comes back: the page is mapped again and reads the session.
    fn show_the_page_again(&self, locale: &str) {
        self.navigate(SectionId::Application, locale);
        self.navigate(SectionId::About, locale);
    }

    fn close(&self) {
        for window in self.app.windows() {
            window.destroy();
        }
    }
}

/// `widget` when it has an `active` state, else the first widget under it that has one.
fn toggle_in(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
    if widget.find_property("active").is_some() {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = toggle_in(&next) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}

/// The report's windows entry: the report is the technical one, so the count is a field.
fn windows_line(count: usize) -> String {
    format!("{REPORT_WINDOWS_FIELD}{count}")
}

fn button_text(button: &gtk4::Button) -> String {
    if let Some(label) = button.label()
        && !label.is_empty()
    {
        return label.to_string();
    }

    find_typed::<gtk4::Label>(button.upcast_ref())
        .map(|label| label.text().to_string())
        .unwrap_or_default()
}

fn assert_localized(texts: &[String], locale: &str, context: &str) {
    let localizer = Localizer::with_locale(locale);
    for id in SECTION_IDS {
        let expected = localizer.text(id);
        assert_ne!(expected, *id, "{locale}: the catalog has no text for {id}");
        assert!(
            texts.contains(&expected),
            "{context}: {locale}: {id} should read {expected:?}, labels were {texts:?}"
        );
    }
    for text in texts {
        assert!(
            !looks_like_message_id(text),
            "{context}: {locale}: raw message id {text:?} on screen"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_debug_section_exposes_report_and_actions_localized_in_en_and_pt_br() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("exposes.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);
            let context = style;

            // The header follows the opened section.
            let all = texts_of(&session.root());
            for id in ["ui-tab-about-diagnostics", "ui-header-desc-about"] {
                assert!(
                    all.contains(&localizer.text(id)),
                    "{context}: {locale}: the header lacks {id}"
                );
            }

            assert_localized(&debug_texts(&session), locale, context);

            let copy: gtk4::Button =
                session.named(tessera_ui::preferences::pages::about::DEBUG_COPY);
            assert_eq!(
                button_text(&copy),
                localizer.text("ui-button-copy-debug-info")
            );
            assert!(
                find_named(
                    &session.root(),
                    tessera_ui::preferences::pages::about::DEBUG_REFRESH
                )
                .is_some(),
                "{context}: {locale}: the page offers refresh"
            );
            // The switch of the advanced log is named by the words of its setting.
            let switch = session.toggle("debug.show-info");
            assert_eq!(
                session.accessible_name(&switch).as_deref(),
                Some(localizer.text("ui-label-show-debug-info").as_str()),
                "{context}: {locale}: the switch is named"
            );

            // The page shows the technical report, in the language of the session.
            let report = session.report();
            assert!(
                report.contains(&windows_line(1))
                    && report.contains(&format!("{REPORT_LOCALE_PREFIX}{locale}")),
                "{context}: {locale}: report was\n{report}"
            );
            assert!(
                report.contains(&localizer.text("ui-tab-about-diagnostics")),
                "{context}: {locale}: the report is titled in the language of the session\n{report}"
            );
            assert!(
                !report.contains("ui-"),
                "{context}: {locale}: unresolved id in\n{report}"
            );

            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_debug_actions_dispatch_cleanly_in_en_and_pt_br() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("actions.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);

            // The layout-information switch reports its change.
            let switch = session.toggle("debug.show-info");
            switch.set_property("active", true);
            settle();
            assert_eq!(
                *session.changes.borrow(),
                [PreferencesChange::SetDebugLayoutInfo(true)],
                "{style}: {locale}: toggling the switch"
            );

            // The page also reads the live snapshot again when it is shown.
            session.windows.set(2);
            session.navigate(SectionId::Application, locale);
            session.navigate(SectionId::About, locale);
            let report = session.report();
            assert!(
                report.contains(&windows_line(2)),
                "{style}: {locale}: {report}"
            );

            // Copy puts the technical report on the clipboard; the window announces it.
            let copy: gtk4::Button =
                session.named(tessera_ui::preferences::pages::about::DEBUG_COPY);
            copy.emit_clicked();
            settle();
            let pasted: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
            let clipboard = copy.clipboard();
            gtk4::glib::spawn_future_local({
                let pasted = Rc::clone(&pasted);
                async move {
                    let text = clipboard
                        .read_text_future()
                        .await
                        .expect("the clipboard is readable")
                        .map(|text| text.to_string());
                    *pasted.borrow_mut() = Some(text.unwrap_or_default());
                }
            });
            settle_until("the clipboard text", || pasted.borrow().is_some());
            let technical = pasted.borrow().clone().unwrap_or_default();
            assert!(
                technical.contains(&format!("{REPORT_LOCALE_PREFIX}{locale}"))
                    && technical.contains(&format!("{REPORT_WINDOWS_FIELD}2")),
                "{style}: {locale}: the clipboard holds the technical report: {technical}"
            );
            assert_eq!(
                technical, report,
                "{style}: {locale}: the page shows the report the button copies"
            );

            // No action raised an unexpected change.
            assert_eq!(
                session.changes.borrow().len(),
                1,
                "{style}: {locale}: only the switch reports a change"
            );
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn switching_language_relabels_the_debug_section_deterministically() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let session = Session::start(&format!("switch.{style}"), &look, "en");
            let position = |tag: &str| {
                u32::try_from(
                    shipped_locales()
                        .iter()
                        .position(|locale| *locale == tag)
                        .unwrap_or_else(|| panic!("{tag} is shipped"))
                        + 1,
                )
                .unwrap()
            };
            let choose = |session: &Session, from: &str, tag: &str| {
                session.navigate(SectionId::Application, from);
                let selector = find_named(&session.root(), "application.language")
                    .expect("the language selector is in Application");
                selector.set_property("selected", position(tag));
                settle();
            };

            let assert_sidebar = |session: &Session, locale: &str| {
                let localizer = Localizer::with_locale(locale);
                let list = sections_list(&session.root()).expect("the navigation list");
                let rows = sidebar_rows(&list);
                // The sidebar lists only the sections the model offers.
                let preferences = model_in(locale, 0);
                for section in SectionId::all()
                    .iter()
                    .copied()
                    .filter(|section| section.offered(&preferences))
                {
                    let title = section.title(&localizer);
                    assert!(
                        rows.iter().any(|row| {
                            find_typed::<gtk4::Label>(row.upcast_ref())
                                .is_some_and(|label| label.text() == title)
                        }),
                        "{style}: {locale}: no sidebar row reads {title:?}"
                    );
                }
            };

            session.navigate(SectionId::About, "en");
            assert_sidebar(&session, "en");
            let en_labels = debug_texts(&session);
            let en_report = session.report();
            assert_localized(&en_labels, "en", style);

            // The selector lives in General, and the rebuilt window opens
            // there: the reader goes back to Debug in the new language.
            choose(&session, "en", "pt-BR");
            let pt_window = session.window();
            session.navigate(SectionId::About, "pt-BR");
            assert_sidebar(&session, "pt-BR");
            let pt_labels = debug_texts(&session);
            let pt_report = session.report();
            assert_localized(&pt_labels, "pt-BR", style);
            assert_ne!(en_labels, pt_labels, "{style}: the labels changed");
            for id in SECTION_IDS {
                assert!(
                    !pt_labels.contains(&crate::support::en(id)),
                    "{style}: the English text of {id} survives in pt-BR"
                );
            }
            assert!(
                pt_report.contains(&format!("{REPORT_LOCALE_PREFIX}pt-BR")),
                "{pt_report}"
            );
            assert_ne!(en_report, pt_report);

            // Back to English: the same labels and the same report as the
            // first time, so nothing of pt-BR lingers.
            choose(&session, "pt-BR", "en");
            assert_ne!(session.window(), pt_window, "{style}: window rebuilt");
            session.navigate(SectionId::About, "en");
            assert_sidebar(&session, "en");
            assert_eq!(debug_texts(&session), en_labels, "{style}");
            assert_eq!(session.report(), en_report, "{style}");

            assert_eq!(
                *session.changes.borrow(),
                [
                    PreferencesChange::SetLanguage(Some("pt-BR")),
                    PreferencesChange::SetLanguage(Some("en")),
                ],
                "{style}: the language changes"
            );
            session.close();
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_groups_follow_the_planned_order() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("order.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);
            let texts = texts_of(&session.debug_page());

            // Session, Warnings, Report, Recovery and Advanced log.
            let planned = [
                "ui-section-debug-summary",
                "ui-section-debug-problems",
                "ui-section-debug-details",
                "ui-section-debug-recovery",
                "ui-section-debug-advanced",
            ];
            let positions: Vec<usize> = planned
                .iter()
                .map(|id| {
                    texts
                        .iter()
                        .position(|text| *text == localizer.text(id))
                        .unwrap_or_else(|| panic!("{style}: {locale}: no {id} in {texts:?}"))
                })
                .collect();
            assert!(
                positions.windows(2).all(|pair| pair[0] < pair[1]),
                "{style}: {locale}: groups out of order {planned:?} at {positions:?}: {texts:?}"
            );
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_report_follows_the_state_after_the_header_switch_flips() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("toggle.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            assert!(
                session
                    .report()
                    .contains(&format!("{REPORT_TILING_ENABLED_FIELD}true"))
            );

            let header: gtk4::Switch = session.named("application.tiling");
            header.set_active(false);
            settle();

            let report = session.report();
            assert!(
                report.contains(&format!("{REPORT_TILING_ENABLED_FIELD}false"))
                    && !report.contains(&format!("{REPORT_TILING_ENABLED_FIELD}true")),
                "{style}: {locale}: the report follows the header switch: {report}"
            );
            assert!(
                find_named(&session.root(), "debug.status")
                    .is_none_or(|status| !status.is_visible()),
                "{style}: {locale}: nothing was refreshed, so the status says nothing"
            );
            session.close();
        });
    })
}

/// A page shown while the session has no snapshot says so in the Session group; there is no
/// refresh to fail.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_missing_snapshot_is_said_when_the_page_is_shown() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("missing.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);

            session.snapshot.set(false);
            session.show_the_page_again(locale);

            let texts = texts_of(&session.debug_page());
            assert!(
                texts.contains(&localizer.text("ui-debug-snapshot-missing")),
                "{style}: {locale}: the group says there is no snapshot in {texts:?}"
            );
            assert!(
                !texts.contains(&localizer.text("ui-debug-snapshot-collected")),
                "{style}: {locale}: a missing snapshot is never confirmed"
            );
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn warnings_list_conflicts_and_write_failures() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start_with(
                &format!("warnings.{style}.{locale}"),
                &look,
                locale,
                |model| {
                    model.shortcuts.collisions = vec![ShortcutCollisionRow {
                        command: ShortcutAction::FocusMain.action_id().into(),
                        accelerator: "<Alt>Return".to_owned(),
                        owner: "xfce4-terminal".to_owned(),
                    }];
                    model.debug.last_write_failure =
                        Some("config.yaml: Permission denied (os error 13)".to_owned());
                },
            );
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);

            // One row says how many shortcuts the system kept, what it means and the way to the
            // Shortcuts page; the collisions themselves are listed there.
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("count", 1);
            let count = localizer.text_with("hud-problem-keys", &args);
            let texts = texts_of(&session.debug_page());
            for expected in [
                count,
                localizer.text("hud-problem-held"),
                localizer.text("ui-button-debug-open-shortcuts"),
            ] {
                assert!(
                    texts.contains(&expected),
                    "{style}: {locale}: warnings lack {expected:?} in {texts:?}"
                );
            }
            for expected in [
                localizer.text("ui-about-warning-save-failed-title"),
                "config.yaml: Permission denied (os error 13)".to_owned(),
            ] {
                assert!(
                    texts.contains(&expected),
                    "{style}: {locale}: warnings lack {expected:?} in {texts:?}"
                );
            }
            assert!(
                !texts.contains(&localizer.text("ui-debug-no-warnings")),
                "{style}: {locale}: a conflict is a warning"
            );
            let see: gtk4::Button = session.named(&support::open_shortcuts_node());
            assert_eq!(
                button_text(&see),
                localizer.text("ui-button-debug-open-shortcuts")
            );
            see.emit_clicked();
            settle();
            assert_eq!(
                session.stack().visible_child_name().as_deref(),
                Some(SectionId::Shortcuts.id()),
                "{style}: {locale}: the button opens the Shortcuts page"
            );
            session.close();
        });
    })
}

/// The group of what the system does not offer: one row per hidden control,
/// its title and reason visible, and the "nothing hidden" sentence when none is.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn diagnostics_lists_what_the_system_does_not_offer() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let hide = |model: &mut PreferencesModel| {
                let unavailable = &mut model.general.unavailable;
                unavailable.insert("workspaces.assignments".into(), "Cannot move".into());
                unavailable.insert("rules.click-picker".into(), "No click pick".into());
            };
            let localizer = Localizer::with_locale(locale);
            let mut model = model_in(locale, 1);
            hide(&mut model);
            let rows = tessera_ui::preferences::hidden_controls(&model, &localizer);
            assert_eq!(rows.len(), 2, "{style}: {locale}: one row per reason");

            let session =
                Session::start_with(&format!("hidden.{style}.{locale}"), &look, locale, hide);
            session.navigate(SectionId::About, locale);
            let texts = texts_of(&session.debug_page());
            assert!(
                texts.contains(&localizer.text("ui-about-hidden-title")),
                "{style}: {locale}: the group has its title in {texts:?}"
            );
            for row in &rows {
                assert!(
                    texts.contains(&row.title) && texts.contains(&row.reason),
                    "{style}: {locale}: {row:?} is shown in {texts:?}"
                );
            }
            assert!(
                !texts.contains(&localizer.text("ui-about-hidden-none")),
                "{style}: {locale}: something is hidden"
            );
            session.close();

            let session =
                Session::start(&format!("nothing-hidden.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let texts = texts_of(&session.debug_page());
            assert!(
                texts.contains(&localizer.text("ui-about-hidden-none")),
                "{style}: {locale}: nothing is hidden in {texts:?}"
            );
            session.close();
        });
    })
}

/// "Session" lists the layout, the monitors and the windows of the snapshot as
/// lines, and says so only while a snapshot exists.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_session_group_lists_layout_monitors_and_windows() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session =
                Session::start_with(&format!("rows.{style}.{locale}"), &look, locale, |model| {
                    if let Some(summary) = model.debug.diagnostic_summary.as_mut() {
                        summary.window_count = 5;
                        summary.managed_window_count = 3;
                    }
                });
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);
            let layout = tessera_ui::layout_label(LayoutId::Tall, &localizer);
            let windows_text = 3.to_string();
            let texts = texts_of(&session.debug_page());
            for expected in [
                localizer.text("ui-section-debug-summary"),
                localizer.text("ui-debug-session-row-layout"),
                layout,
                localizer.text("ui-section-general-monitors"),
                "HDMI-1".to_owned(),
                localizer.text("ui-debug-session-row-windows"),
                windows_text,
            ] {
                assert!(
                    texts.contains(&expected),
                    "{style}: {locale}: the Session group lacks {expected:?} in {texts:?}"
                );
            }
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_report_is_a_titled_fold_of_the_page_with_one_scroll_area() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("collapsed.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let page = session.debug_page();
            let localizer = Localizer::with_locale(locale);

            assert!(
                texts_of(&page).contains(&localizer.text("ui-section-debug-details")),
                "{style}: {locale}: the fold is titled"
            );
            assert!(
                session
                    .report()
                    .contains(&format!("{REPORT_LOCALE_PREFIX}{locale}")),
                "{style}: {locale}: the fold holds the report"
            );
            support::walk(&page, &mut |leaf| {
                if leaf.first_child().is_some() {
                    return;
                }
                let mut scroll_ancestors = 0;
                let mut cursor = Some(leaf.clone());
                while let Some(widget) = cursor {
                    scroll_ancestors += usize::from(widget.is::<gtk4::ScrolledWindow>());
                    if widget == page {
                        break;
                    }
                    cursor = widget.parent();
                }
                assert!(
                    scroll_ancestors <= 1,
                    "{style}: {locale}: scrolling is nested on path from {leaf:?}"
                );
            });
            let mut ancestor_scrolled = 0;
            let mut cursor = page.parent();
            while let Some(widget) = cursor {
                ancestor_scrolled += usize::from(widget.is::<gtk4::ScrolledWindow>());
                cursor = widget.parent();
            }
            assert_eq!(
                ancestor_scrolled, 1,
                "{style}: {locale}: the section has one scroll area"
            );
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn copying_keeps_the_focus_and_the_outcome_is_announced_not_written() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("focus.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);

            let copy: gtk4::Button =
                session.named(tessera_ui::preferences::pages::about::DEBUG_COPY);
            copy.grab_focus();
            copy.emit_clicked();
            settle();

            assert_eq!(
                gtk4::prelude::GtkWindowExt::focus(&session.window()),
                Some(copy.clone().upcast()),
                "{style}: {locale}: the copy button keeps the focus"
            );
            // The core's tree has no line for the outcome: the window announces it
            // (`a11y::announced_outcomes` listens for the announcement).
            assert!(
                find_named(&session.root(), "debug.copy-status").is_none(),
                "{style}: {locale}: the outcome is not written on the page"
            );
            session.close();
        });
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn recovery_explains_what_each_action_keeps() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("recovery.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let localizer = Localizer::with_locale(locale);
            let texts = texts_of(&session.debug_page());

            assert!(texts.contains(&localizer.text("ui-section-debug-recovery")));
            let (anchor, keeps) = ("debug.recovery-relaunch", "ui-debug-recovery-hint");
            assert!(
                texts.contains(&localizer.text(keeps)),
                "{style}: {locale}: no subtitle {keeps}"
            );
            let button: gtk4::Button = session.named(anchor);
            button.emit_clicked();
            settle();
            // The relaunch is the one the tray asks for: the window reports it as a change.
            assert_eq!(
                *session.changes.borrow(),
                [PreferencesChange::Relaunch],
                "{style}: {locale}: {anchor} reports the relaunch"
            );
            assert!(
                session.actions.borrow().is_empty(),
                "{style}: {locale}: {anchor} runs no application action"
            );
            session.close();
        });
    })
}

/// "Quit Tessera" is the one way out of a session without a tray icon: the button reports the
/// quit change at once, with no confirmation.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_quit_button_reports_the_quit_change() {
    crate::support::synced(|| {
        for_each_look_locale(&LOCALES, |style, locale, look| {
            let session = Session::start(&format!("quit.{style}.{locale}"), &look, locale);
            session.navigate(SectionId::About, locale);
            let button: gtk4::Button = session.named("debug.recovery-quit");
            assert_eq!(
                button.label().as_deref(),
                Some(Localizer::with_locale(locale).text("ui-tray-quit").as_str()),
                "{style}: {locale}"
            );
            button.emit_clicked();
            settle();
            assert_eq!(
                session.changes.borrow().last(),
                Some(&PreferencesChange::Quit),
                "{style}: {locale}"
            );
            assert!(session.actions.borrow().is_empty());
            session.changes.borrow_mut().clear();
            session.close();
        });
    })
}

/// Where the window answers a tray action.
enum Route {
    /// A control of a page, the command action it runs when clicked and the change it reports
    /// (`None`: the control is only looked up, because clicking it has an effect outside the
    /// window).
    Control {
        page: SectionId,
        anchor: &'static str,
        command: Option<&'static str>,
        change: Option<PreferencesChange>,
    },
    /// A page the window opens on its own: the item brings the reader to it.
    Page(SectionId),
    /// An action the window has no control for, and why.
    Exempt(&'static str),
}

/// The window's answer to `action`. The match is exhaustive: a new `TrayAction` fails to
/// compile here until its route, or its exemption, is written down.
fn route(action: TrayAction) -> Route {
    match action {
        TrayAction::ToggleTiling => {
            Route::Exempt("the window header's switch owns it, not the Diagnostics page")
        }
        TrayAction::RestoreWindowPositions
        | TrayAction::ShowShortcuts
        | TrayAction::ArrangeAgain
        | TrayAction::Reevaluate => {
            Route::Exempt("the Diagnostics page does not repeat it; the tray menu owns it")
        }
        TrayAction::NewVersionNotes(_) => Route::Exempt("only a release notice sends this action"),
        TrayAction::Relaunch => Route::Control {
            page: SectionId::About,
            anchor: "debug.recovery-relaunch",
            command: None,
            change: None,
        },
        TrayAction::CopyReport => Route::Control {
            page: SectionId::About,
            anchor: tessera_ui::preferences::pages::about::DEBUG_COPY,
            command: None,
            change: None,
        },
        TrayAction::SelectLayout(_) => Route::Control {
            page: SectionId::Layouts,
            anchor: "tiling.layout",
            command: None,
            change: None,
        },
        TrayAction::SelectCustomLayout(_) => {
            Route::Exempt("the Layouts page has no list of discovered scripts; the tray owns it")
        }
        TrayAction::UseProfile(_) => Route::Exempt(
            "the Profiles page owns the choice; the Diagnostics page does not repeat it",
        ),
        TrayAction::OpenConfigFile | TrayAction::OpenPreferences => {
            Route::Exempt("it opens this window")
        }
        TrayAction::OpenWelcome => Route::Exempt("it opens the welcome window"),
        TrayAction::OpenPermissions => {
            Route::Exempt("it opens this window on its permissions page")
        }
        TrayAction::OpenPage(section) => Route::Page(section),
        TrayAction::SessionCard(_) | TrayAction::RestoreSession(_) => {
            Route::Exempt("the Window sessions page is contributed by Pro, not the core window")
        }
        TrayAction::Quit => Route::Control {
            page: SectionId::About,
            anchor: "debug.recovery-quit",
            command: None,
            change: None,
        },
        TrayAction::ResetLayouts => Route::Control {
            page: SectionId::About,
            anchor: tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
            command: None,
            change: Some(PreferencesChange::ResetLayouts),
        },
    }
}

/// Every action the tray menu offers, in menu order, the layout choices included.
fn tray_actions(items: &[TrayMenuItem], found: &mut Vec<TrayAction>) {
    for item in items {
        found.extend(item.action.clone());
        tray_actions(item.children(), found);
    }
}

/// The consent question while it is open: the `AdwAlertDialog` layer inside the window of the
/// libadwaita look, the alert window of the plain look.
fn open_consent_dialog(session: &Session) -> Option<gtk4::Widget> {
    find_named(&session.root(), SHEET_LAYER_NAME)
        .filter(|sheet| sheet.is_mapped())
        .or_else(|| {
            gtk4::Window::list_toplevels()
                .into_iter()
                .find(|top| top.widget_name() == CONSENT_DIALOG_NAME && top.is_mapped())
        })
}

/// Presses `label` in the consent question a control opened for the window of `session` (the
/// only way a restore reaches the session).
fn press_in_consent_dialog(session: &Session, label: &str) {
    support::wait_until(|| open_consent_dialog(session).is_some());
    let dialog = open_consent_dialog(session).expect("the control opened its confirmation");
    support::widgets_under(&dialog)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .find(|button| button.label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no {label} button in the confirmation"))
        .emit_clicked();
    support::wait_until(|| open_consent_dialog(session).is_none());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_tray_action_has_a_route_in_the_window() {
    let localizer = crate::support::en_localizer();
    let cycle = [LayoutId::Tall, LayoutId::Wide];
    let menu = tessera_ui::toolkit::tray::tray_items(
        &tessera_ui::toolkit::tray::tray_menu(&tessera_ui::tray::TrayMenuModel::new(
            true,
            LayoutId::Tall,
            cycle,
        )),
        &localizer,
    );
    let mut actions = Vec::new();
    tray_actions(&menu, &mut actions);
    assert!(
        actions.len() >= TRAY_ACTIONS_MIN_COUNT,
        "the menu walk missed actions: {actions:?}"
    );

    crate::support::synced(move || {
        for (style, look) in looks() {
            let session = Session::start(&format!("tray-routes.{style}"), &look, "en");
            for action in &actions {
                match route(action.clone()) {
                    Route::Exempt(reason) => assert!(!reason.is_empty()),
                    Route::Page(section) => session.navigate(section, "en"),
                    Route::Control {
                        page,
                        anchor,
                        command,
                        change,
                    } => {
                        session.navigate(page, "en");
                        let control: gtk4::Widget = session.named(anchor);
                        assert!(
                            control.is_sensitive(),
                            "{style}: {action:?}: {anchor} is not usable"
                        );
                        if let Some(command) = command {
                            let button: gtk4::Button = session.named(anchor);
                            let before = session.actions.borrow().len();
                            button.emit_clicked();
                            settle();
                            assert_eq!(
                                session.actions.borrow().get(before).map(String::as_str),
                                Some(command),
                                "{style}: {action:?}: {anchor} does not run {command}"
                            );
                        }
                        if let Some(change) = change {
                            let button: gtk4::Button = session.named(anchor);
                            button.emit_clicked();
                            settle();
                            assert!(
                                session.changes.borrow().is_empty(),
                                "{style}: {action:?}: {anchor} reports {change:?} before the confirmation"
                            );
                            press_in_consent_dialog(
                                &session,
                                &crate::support::en("ui-reset-layouts-confirm"),
                            );
                            assert_eq!(
                                session.changes.borrow().last(),
                                Some(&change),
                                "{style}: {action:?}: {anchor} does not report {change:?} once confirmed"
                            );
                            session.changes.borrow_mut().clear();
                        }
                    }
                }
            }
            assert!(session.changes.borrow().is_empty());
            session.close();
        }
    })
}
