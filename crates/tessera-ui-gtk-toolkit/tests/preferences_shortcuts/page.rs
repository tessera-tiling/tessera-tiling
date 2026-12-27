// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page in English and Brazilian Portuguese, through a real preferences window.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shortcuts::{active_bases_summary, page};
use tessera_ui::preferences::sections::{describe_command_shortcuts, describe_shortcuts};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::ShortcutsState;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use crate::support::{self, settle};

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// Changes the preferences window sent, in order.
type Changes = Rc<RefCell<Vec<PreferencesChange>>>;

/// The preferences window in `locale` on the Shortcuts section; `on_change` answers every change.
fn open(
    locale: &str,
    on_change: impl Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure> + 'static,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    open_with(Rc::new(PlainLook), locale, on_change)
}

/// [`open`] in the look `look`.
fn open_with(
    look: Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    locale: &str,
    on_change: impl Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure> + 'static,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_shortcuts.{}",
        locale.replace('-', "")
    ));
    let snapshot_locale = locale.to_owned();
    support::configure_with_snapshot(
        &app,
        look,
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale)),
        move || {
            PreferencesModel::from_config(
                Settings::default(),
                &Localizer::with_locale(&snapshot_locale),
            )
        },
        on_change,
    );
    app.activate_action("preferences", None);
    support::settle_layout();
    let window = app
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
        .expect("the preferences window is open");
    let root = window.child().expect("the window has a root");
    support::section_stack(&root).set_visible_child_name(SectionId::Shortcuts.id());
    support::settle_layout();
    (app, window)
}

/// The recorder button of the command row `command`.
fn recorder(root: &gtk4::Widget, command: &str) -> gtk4::Button {
    support::named(root, &format!("shortcuts.{command}"))
}
/// The text the recorder `button` displays: its label while recording or disabled, or its
/// `.keycap` labels joined with `+` when showing a combination.
fn recorder_text(button: &gtk4::Button) -> Option<String> {
    if let Some(label) = button.label() {
        return Some(label.to_string());
    }
    let row = button.child()?.downcast::<gtk4::Box>().ok()?;
    let mut keys = Vec::new();
    let mut child = row.first_child();
    while let Some(widget) = child {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>()
            && label.has_css_class("keycap")
        {
            keys.push(label.text().to_string());
        }
        child = widget.next_sibling();
    }
    (!keys.is_empty()).then(|| keys.join("+"))
}

/// The prompt the core tree declares for the recorder of `command`, in the words of `localizer`:
/// the id comes from the node, never from a literal catalog key.
fn recorder_prompt(localizer: &Localizer, command: &str) -> String {
    let model = PreferencesModel::from_config(Settings::default(), localizer);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = page(
        &content,
        &model,
        &describe_command_shortcuts(localizer, &model),
        &ShortcutsState::default(),
    );
    let tree = Tree::new(page).expect("the page is a tree");
    let recorder = tree
        .nodes()
        .find(|node| {
            node.kind == NodeKind::ShortcutRecorder && node.id.to_string().contains(command)
        })
        .expect("the page declares the recorder of the command");
    recorder
        .text
        .as_ref()
        .expect("the recorder declares its prompt")
        .resolve(localizer)
}

/// The text of every label under `root` that a reader can see: a closed fold hides its body.
fn texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    support::walk(root, &mut |widget| {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>()
            && support::is_shown(widget)
        {
            texts.push(label.text().to_string());
        }
    });
    texts
}

/// The closed base fold note for the configuration the page renders.
fn bases_summary(localizer: &Localizer) -> String {
    let model = PreferencesModel::from_config(Settings::default(), localizer);
    active_bases_summary(&model).unwrap_or_else(|| localizer.text("ui-shortcuts-bases-summary"))
}

/// Presses `key` on the recorder `button` the way GTK delivers it.
fn press(button: &gtk4::Button, key: Key, state: ModifierType) -> usize {
    let handled = support::press_key(button, key, state);
    settle();
    handled
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_names_the_controls_the_search_lands_on() {
    gtk4::test_synced(|| {
        for locale in LOCALES {
            let localizer = Localizer::with_locale(locale);
            let (_app, window) = open(locale, |_| Ok(()));
            let root = window.child().expect("the window has a root");

            assert!(
                support::find_named(&root, "shortcuts.command").is_some(),
                "{locale}: the filter that stands for every command is named"
            );
            assert!(
                support::find_named_as::<gtk4::ToggleButton>(&root, "shortcuts.modifier-group")
                    .is_some(),
                "{locale}: the toggle of the base combinations is named"
            );
            let first = &describe_shortcuts(&localizer)[0];
            let row = support::find_named(&root, &first.key).unwrap_or_else(|| {
                panic!("{locale}: the main command {} has its recorder", first.key)
            });
            assert!(
                row.is::<gtk4::Button>(),
                "{locale}: the recorder is a button"
            );
            window.destroy();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn change_buttons_keep_their_caption_on_one_line() {
    gtk4::test_synced(|| {
        let (_app, window) = open("pt-BR", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let buttons: Vec<_> = support::descendants(&root)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
            .filter(|button| button.label().as_deref() == Some("Alterar"))
            .collect();
        assert!(!buttons.is_empty(), "the page has change buttons");
        for button in buttons {
            let label = button
                .child()
                .and_downcast::<gtk4::Label>()
                .expect("button caption");
            assert_eq!(label.layout().line_count(), 1, "Alterar fits on one line");
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_combinations_are_closed_and_open_on_their_toggle_only() {
    gtk4::test_synced(|| {
        for locale in LOCALES {
            let localizer = Localizer::with_locale(locale);
            let (_app, window) = open(locale, |_| Ok(()));
            let root = window.child().expect("the window has a root");
            let toggle: gtk4::ToggleButton =
                support::find_named_as(&root, "shortcuts.modifier-group")
                    .expect("the base combinations have a toggle");
            let summary = bases_summary(&localizer);
            let hint = localizer.text("ui-shortcuts-bases-hint");

            assert!(!toggle.is_active(), "{locale}: the card opens closed");
            assert!(
                texts(&root).contains(&summary),
                "{locale}: the closed card says what is inside"
            );
            assert!(
                !texts(&root).contains(&hint),
                "{locale}: the base combinations are not listed while closed"
            );

            toggle.emit_clicked();
            settle();
            assert!(
                texts(&root).contains(&hint),
                "{locale}: the toggle opens the base combinations"
            );
            toggle.emit_clicked();
            settle();
            assert!(
                !texts(&root).contains(&hint),
                "{locale}: the toggle closes them again"
            );
            window.destroy();
        }
    });
}

/// The closed base fold names the combinations it holds: the active summary while shut.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_combinations_fold_has_a_summary() {
    gtk4::test_synced(|| {
        for locale in LOCALES {
            let localizer = Localizer::with_locale(locale);
            let (_app, window) = open(locale, |_| Ok(()));
            let root = window.child().expect("the window has a root");
            let summary = bases_summary(&localizer);
            assert!(
                texts(&root).contains(&summary),
                "{locale}: the closed fold names its bases"
            );
            window.destroy();
        }
    });
}

/// A chord leaves the recorder as one change; the session's refusal is shown in the window's
/// feedback band and the recorder goes back to the confirmed combination.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_recorded_chord_is_one_change_and_a_refused_one_shows_its_reason() {
    let state = ModifierType::CONTROL_MASK | ModifierType::ALT_MASK;
    let messages = gtk4::test_synced(move || {
        let mut messages = Vec::new();
        for locale in LOCALES {
            let localizer = Localizer::with_locale(locale);
            let rows = describe_shortcuts(&localizer);
            let (edited, other) = (&rows[0], &rows[1]);
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("chord", "<Control><Alt>F12");
            args.set("command", other.label.clone());
            let conflict = localizer.text_with("log-warning-shortcut-collision-occupied", &args);
            let changes: Changes = Rc::default();
            let (_app, window) = open(locale, {
                let changes = Rc::clone(&changes);
                let conflict = conflict.clone();
                move |change| {
                    let refused = matches!(
                        &change,
                        PreferencesChange::SetShortcut { accelerator, .. } if accelerator.contains("F12")
                    );
                    changes.borrow_mut().push(change);
                    if refused {
                        Err(tessera_ui::ChangeFailure::Rejected(conflict.clone()))
                    } else {
                        Ok(())
                    }
                }
            });
            let root = window.child().expect("the window has a root");
            let command = edited.key.trim_start_matches("shortcuts.");
            let change = recorder(&root, command);
            let prompt = recorder_prompt(&localizer, command);
            let confirmed = recorder_text(&change).expect("the button shows a combination");

            // A key while nothing records is no combination: the button does not claim it.
            assert_eq!(press(&change, Key::F11, state), 0, "{locale}");
            assert!(changes.borrow().is_empty(), "{locale}");

            // Accepted: the chord leaves as one change to the action that owns the row.
            change.emit_clicked();
            settle();
            assert_eq!(
                recorder_text(&change).as_deref(),
                Some(prompt.as_str()),
                "{locale}: the button asks for the keys"
            );
            assert!(press(&change, Key::F11, state) > 0, "{locale}");
            assert_eq!(changes.borrow().len(), 1, "{locale}");
            let PreferencesChange::SetShortcut {
                shortcut,
                accelerator,
            } = changes.borrow()[0].clone()
            else {
                panic!("{locale}: expected SetShortcut");
            };
            assert_eq!(shortcut, edited.action, "{locale}");
            assert_eq!(accelerator, "<Control><Alt>F11", "{locale}");
            // The button shows what the tree holds, which is what the session confirmed: the
            // session here keeps its model, so the chord is not shown until it confirms it.
            assert_eq!(
                recorder_text(&change).as_deref(),
                Some(confirmed.as_str()),
                "{locale}: the button shows the combination of the tree, not the recorded chord"
            );

            // Refused by the session: its reason goes to the feedback band of the window (the
            // band the refused-change tests read), never under the row, and the confirmed
            // combination stays. Core: `pages_shortcuts_announce.rs` (a session refusal stays
            // out of the row, commit 967e2ea1).
            change.emit_clicked();
            settle();
            press(&change, Key::F12, state);
            assert_eq!(changes.borrow().len(), 2, "{locale}: the conflict was sent");
            assert!(
                support::wait_until(|| support::error_banner::banner(&window)
                    .is_some_and(|banner| banner.is_mapped())),
                "{locale}: the refusal shows the feedback band"
            );
            let banner = support::error_banner::banner(&window).expect("the band shows");
            let mut in_band = Vec::new();
            support::texts_under(&banner, &mut in_band);
            let said = |lines: &[String]| lines.iter().filter(|t| t.contains(&conflict)).count();
            assert!(
                said(&in_band) > 0,
                "{locale}: the band {in_band:?} lacks {conflict:?}"
            );
            assert_eq!(
                said(&texts(&root)),
                said(&in_band),
                "{locale}: the reason is said in the band only, not under the row"
            );
            assert_eq!(
                recorder_text(&change).as_deref(),
                Some(confirmed.as_str()),
                "{locale}: the confirmed combination returns"
            );
            assert!(window.is_visible(), "{locale}");
            messages.push(conflict);
            window.destroy();
        }
        messages
    });
    assert_ne!(
        messages[0], messages[1],
        "the conflict message differs between en and pt-BR"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_key_stays_with_the_shortcut_recorder() {
    gtk4::test_synced(|| {
        let changes: Changes = Rc::default();
        let (_app, window) = open("en", {
            let changes = Rc::clone(&changes);
            move |change| {
                changes.borrow_mut().push(change);
                Ok(())
            }
        });
        let root = window.child().expect("the window has a root");
        let first = &describe_shortcuts(&Localizer::with_locale("en"))[0];
        let change = recorder(&root, first.key.trim_start_matches("shortcuts."));
        let search: gtk4::SearchEntry = support::find_typed(&root).expect("the search field");
        change.emit_clicked();
        settle();
        support::allow_shortcut_inhibition(&window);
        support::KeyboardInput::new(&window).press_held(&["ctrl"], "k");

        assert_eq!(
            *changes.borrow(),
            [PreferencesChange::SetShortcut {
                shortcut: first.action.clone(),
                accelerator: "<Control>k".to_owned(),
            }]
        );
        assert!(!support::focus_is_inside(&window, &search));
        window.destroy();
    });
}

/// A bare key leaves as the text the core refuses, so no change reaches the session and the
/// refusal is the core's node under the row; Escape ends a recording with nothing sent.
/// Core: `pages_shortcuts_state.rs` the_recorder_sends_the_combination_and_an_empty_one_turns_the_command_off.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_bare_key_is_refused_by_the_core_and_escape_ends_the_recording() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let changes: Changes = Rc::default();
        let (_app, window) = open("en", {
            let changes = Rc::clone(&changes);
            move |change| {
                changes.borrow_mut().push(change);
                Ok(())
            }
        });
        let root = window.child().expect("the window has a root");
        let first = describe_shortcuts(&localizer)[0].key.clone();
        let change = recorder(&root, first.trim_start_matches("shortcuts."));
        let confirmed = recorder_text(&change).expect("the button shows a combination");

        change.emit_clicked();
        settle();
        // A recording asks to inhibit the system shortcuts; GNOME's prompt takes the activation
        // the keys below need until it is answered.
        support::allow_shortcut_inhibition(&window);
        assert!(press(&change, Key::a, ModifierType::empty()) > 0);
        assert!(changes.borrow().is_empty(), "the session is not asked");
        assert!(
            texts(&root).contains(
                &tessera_ui::preferences::pages::recorder::modifier_hint(Default::default())
                    .resolve(&localizer)
            ),
            "the core's refusal is shown under the row: {:?}",
            texts(&root)
        );

        // The key goes through the window as a keyboard sends it: the recorder lets Escape go
        // on and the page answers it from what the core was told: the recorder stops, and the
        // reason under its row goes with it.
        support::press_keys(&window, &["Escape"]);
        settle();
        assert_eq!(
            recorder_text(&change).as_deref(),
            Some(confirmed.as_str()),
            "Escape ends the recording with the confirmed combination"
        );
        assert!(
            !texts(&root).contains(
                &tessera_ui::preferences::pages::recorder::modifier_hint(Default::default())
                    .resolve(&localizer)
            ),
            "the core drops the refusal with the recording: {:?}",
            texts(&root)
        );
        assert!(window.is_visible(), "the page took the first Escape");
        assert!(changes.borrow().is_empty(), "Escape sends nothing");

        support::press_keys(&window, &["Escape"]);
        settle();
        assert!(
            !window.is_visible(),
            "with nothing left to drop the Escape closes the window"
        );
        window.destroy();
    });
}

/// The row that records wears the accent tint and the row that stops recording loses it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_row_that_records_wears_the_recording_tint_until_it_stops() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let (_app, window) = open("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let first = describe_shortcuts(&localizer)[0].key.clone();
        let change = recorder(&root, first.trim_start_matches("shortcuts."));
        let row = || {
            let mut widget = change.parent();
            while let Some(candidate) = widget {
                if candidate.has_css_class("tessera-shortcut-row") {
                    return candidate;
                }
                widget = candidate.parent();
            }
            panic!("the recorder sits in a shortcut row");
        };
        assert!(!row().has_css_class("tessera-recording-row"));

        change.emit_clicked();
        settle();
        // The recording's shortcut-inhibition prompt holds the activation Escape needs.
        support::allow_shortcut_inhibition(&window);
        assert!(row().has_css_class("tessera-recording-row"));

        support::press_keys(&window, &["Escape"]);
        settle();
        assert!(!row().has_css_class("tessera-recording-row"));
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_filter_narrows_the_listed_commands_to_the_query() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let (_app, window) = open("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let all = describe_shortcuts(&localizer);
        let (kept, dropped) = (&all[1], &all[0]);
        assert!(support::find_named(&root, &dropped.key).is_some());

        let anchor = support::find_named(&root, "shortcuts.command").expect("the filter is there");
        let search: gtk4::Editable = support::find_typed::<gtk4::Text>(&anchor)
            .map(|entry| entry.upcast())
            .expect("the filter holds a text");
        search.set_text(&kept.label);
        settle();
        assert!(
            support::find_named(&root, &kept.key).is_some(),
            "the command the query names stays listed"
        );
        assert!(
            support::find_present(&root, &dropped.key).is_none(),
            "a command the query does not name is not listed"
        );
        window.destroy();
    });
}

/// The chevron icon names inside `toggle`, in tree order.
fn chevrons(toggle: &gtk4::Widget) -> Vec<String> {
    let mut names = Vec::new();
    support::walk(toggle, &mut |widget| {
        if let Some(image) = widget.downcast_ref::<gtk4::Image>() {
            names.extend(image.icon_name().map(Into::into));
        }
    });
    names
}

/// The fold header is one line (title, its note at the right, a chevron down) and the chevron
/// turns up while the card is open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_card_header_is_one_line_with_a_chevron_that_turns_up_when_open() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let (_app, window) = open("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let toggle: gtk4::ToggleButton =
            support::find_named_as(&root, "shortcuts.modifier-group").expect("the base toggle");
        let summary = bases_summary(&localizer);
        let line = toggle.child().expect("the header line");
        let mut shown = Vec::new();
        support::walk(&line, &mut |widget| {
            if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                shown.push((
                    label.text().to_string(),
                    label.compute_bounds(&line).map_or(0.0, |bounds| bounds.y()),
                ));
            }
        });
        let note = shown
            .iter()
            .find(|(text, _)| *text == summary)
            .expect("the note");
        let title = shown
            .iter()
            .find(|(text, _)| text != &summary && !text.is_empty());
        assert!(
            title.is_none_or(|(_, y)| *y == note.1),
            "title and note share one line"
        );
        assert_eq!(
            chevrons(&line),
            ["pan-down-symbolic"],
            "closed: chevron down"
        );
        toggle.emit_clicked();
        settle();
        assert_eq!(chevrons(&line), ["pan-up-symbolic"], "open: chevron up");
        window.destroy();
    });
}

/// Recording says so in the row (the button asks for the keys) and keeps the focus on it; the
/// chord that is recorded floats the saved notice over the window, and the focus is still on the
/// row's recorder.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn recording_is_announced_in_the_row_and_a_toast_and_keeps_the_focus() {
    let state = ModifierType::CONTROL_MASK | ModifierType::ALT_MASK;
    gtk4::test_synced(move || {
        let localizer = Localizer::with_locale("en");
        let (_app, window) = open("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let command = describe_shortcuts(&localizer)[0]
            .key
            .trim_start_matches("shortcuts.")
            .to_owned();
        let focused = || {
            let button = recorder(&root, &command);
            let focus = gtk4::prelude::GtkWindowExt::focus(&window);
            focus.is_some_and(|focus| focus == button || focus.is_ancestor(&button))
        };
        let change = recorder(&root, &command);
        change.grab_focus();
        settle();

        change.emit_clicked();
        settle();
        assert_eq!(
            recorder_text(&change).as_deref(),
            Some(recorder_prompt(&localizer, &command).as_str()),
            "the row says it records"
        );
        assert!(focused(), "recording keeps the focus on the recorder");

        assert!(press(&change, Key::F11, state) > 0);
        let saved = {
            let window_id = NodeId::root(Surface::Preferences);
            let mut notices = tessera_ui::preferences::pages::notices::state::NoticesState::new(
                window_id.clone(),
                window_id.child("content"),
                true,
                false,
            );
            notices.record(
                &PreferencesChange::SetShortcut {
                    shortcut: describe_shortcuts(&localizer)[0].action,
                    accelerator: "<Control><Alt>F11".to_owned(),
                },
                &Ok(()),
                tessera_ui::preferences::SessionTerms::default(),
            );
            notices
                .toast()
                .and_then(|toast| toast.text)
                .map(|text| text.resolve(&localizer))
        };
        let saved = saved.expect("a recorded chord is a saved preference that floats a notice");
        assert!(
            support::wait_until(|| support::widgets_under(window.upcast_ref()).iter().any(
                |widget| widget.is_mapped()
                    && widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text() == saved.as_str())
            )),
            "the toast says {saved:?}"
        );
        assert!(focused(), "the focus stays on the recorder of the row");
        window.destroy();
    });
}

/// The hint of the open base combinations stands inside the card, as the combinations under it
/// do: its text is inset from the card edge, not on it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hint_of_the_open_base_combinations_is_inset_from_the_card_edge() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let (_app, window) = open_with(Rc::new(PlainLook::xfce()), "en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let toggle: gtk4::ToggleButton = support::find_named_as(&root, "shortcuts.modifier-group")
            .expect("the base combinations have a toggle");
        toggle.emit_clicked();
        settle();
        let hint_text = localizer.text("ui-shortcuts-bases-hint");
        let mut hint = None;
        support::walk(&root, &mut |widget| {
            if let Some(label) = widget.downcast_ref::<gtk4::Label>()
                && label.text() == hint_text
                && support::is_shown(widget)
            {
                hint = Some(label.clone());
            }
        });
        let hint = hint.expect("the open card shows its hint");
        let edge = toggle
            .compute_bounds(&window)
            .expect("the toggle is laid out")
            .x();
        let at = hint
            .compute_bounds(&window)
            .expect("the hint is laid out")
            .x();
        assert!(
            at - edge >= 8.0,
            "the hint is {} px from the card edge",
            at - edge
        );
        window.destroy();
    });
}

/// The "More actions" chooser of a shortcut row is the table's selector width (+-1) and no smaller
/// than its minimum target; the rows keep one pitch (+-1) and no two choosers overlap.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_more_chooser_follows_the_table_and_the_rows_keep_one_pitch() {
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    let want_w = f64::from(tessera_ui_tables::gtk::GnomeHig.metric(Measure::SelectorWidth));
    let least = tessera_ui_tables::gtk::GnomeHig.metric(Measure::MinTarget) as i32;
    gtk4::test_synced(move || {
        let (_app, window) = open("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let mut buttons: Vec<gtk4::MenuButton> = support::descendants(&root)
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::MenuButton>().ok())
            .filter(|b| b.is_mapped() && b.height() > 0)
            .collect();
        assert!(buttons.len() >= 3, "the page shows several More choosers");
        let top = |b: &gtk4::MenuButton| b.compute_bounds(&root).expect("bounds").y();
        buttons.sort_by(|a, b| top(a).total_cmp(&top(b)));
        for b in &buttons {
            assert!(
                (f64::from(b.width()) - want_w).abs() <= 1.0 && b.height() >= least,
                "a More chooser is {}x{}, the table says {want_w} wide and at least {least} high",
                b.width(),
                b.height()
            );
        }
        let first = f64::from(top(&buttons[1]) - top(&buttons[0]));
        for pair in buttons.windows(2) {
            let pitch = f64::from(top(&pair[1]) - top(&pair[0]));
            assert!(
                (pitch - first).abs() <= 1.0,
                "the rows are {pitch} px apart, the first two {first}"
            );
            assert!(
                top(&pair[1]) >= top(&pair[0]) + pair[0].height() as f32,
                "two More choosers overlap"
            );
        }
        window.destroy();
    });
}
