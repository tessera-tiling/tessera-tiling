// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The recorder button of the first command, with the command and its action name.
fn first(page: &gtk4::Widget) -> (gtk4::Button, String, String) {
    let (command, action) = first_command();
    (recorder(page, &command), command, action)
}

/// Starts the recording the way a click on the button does.
fn start(button: &gtk4::Button) {
    button.emit_clicked();
    settle();
}

/// The button is named by the action it changes, and its text is the combination, which the
/// recording replaces by the prompt and a refusal by its reason; Escape gives the combination back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn recording_happens_in_the_button_and_escape_restores_the_combination() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, action) = first(&page);
            let shown = combo_of(&button).expect("the button shows the combination");

            assert!(
                support::accessible_label_is(
                    &button,
                    &en_with("ui-shortcut-change-for", &[("action", action.as_str())])
                ),
                "{style}: the button names the action"
            );
            // Until the reader asks, no key is a shortcut.
            assert_eq!(
                claims(&button, Key::j, 0, ModifierType::CONTROL_MASK),
                0,
                "{style}"
            );

            start(&button);
            assert!(button.has_css_class("recording"), "{style}");
            assert_eq!(
                combo_of(&button).as_deref(),
                Some(recorder_prompt(&command).as_str()),
                "{style}: the button asks for the keys"
            );

            // Escape is the page's question: the recorder stops listening and leaves the key
            // to travel on, so the core answers it (a claim here would hide it from the page).
            assert_eq!(
                claims(&button, Key::Escape, 0, ModifierType::empty()),
                0,
                "{style}: the recorder leaves Escape to the page"
            );
            assert!(!button.has_css_class("recording"), "{style}");
            assert_eq!(
                combo_of(&button).as_deref(),
                Some(shown.as_str()),
                "{style}"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: Escape sends nothing"
            );
        }
    });
}

/// The button of the row of `command` whose text is the catalog's `id` ("Change", "Cancel").
fn row_button(page: &gtk4::Widget, command: &str, id: &str) -> Option<gtk4::Button> {
    let row = recorder(page, command).ancestor(gtk4::ListBoxRow::static_type())?;
    let label = en(id);
    support::widgets_under(&row)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .find(|button| button.label().as_deref() == Some(label.as_str()))
}

/// "Change" starts the recording in the recorder of the row, and Escape cancels the recording
/// only: the key goes the way a keyboard's does (X event, GDK, the recorder, the toast overlay,
/// the window), the row keeps its combination and gets "Change" back, nothing is sent and the
/// window stays open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_while_change_records_cancels_only_the_recording() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, _) = first(&page);
            let shown = combo_of(&button).expect("the button shows the combination");

            row_button(&page, &command, "ui-shortcut-change")
                .expect("the row offers Change")
                .emit_clicked();
            settle();
            assert!(
                support::wait_until(|| row_button(&page, &command, "ui-shortcut-cancel").is_some()),
                "{style}: Change starts the recording"
            );

            let listening = recorder(&page, &command);
            assert!(
                listening.has_css_class("recording"),
                "{style}: the recorder listens"
            );
            assert_eq!(
                combo_of(&listening).as_deref(),
                Some(recorder_prompt(&command).as_str()),
                "{style}: the recorder asks for the keys"
            );

            // On GNOME the shell asks to allow the recording's shortcut inhibition and holds the
            // activation: answered first, else Escape goes to that prompt.
            support::allow_shortcut_inhibition(&open.window);
            // The window shows the core's "Recording" toast now: Escape is still the page's.
            support::press_keys(&open.window, &["Escape"]);
            assert!(
                support::wait_until(|| row_button(&page, &command, "ui-shortcut-change").is_some()),
                "{style}: Escape gives the row its Change button back"
            );
            settle();
            assert!(open.window.is_visible(), "{style}: the window stays open");
            let button = recorder(&page, &command);
            assert!(!button.has_css_class("recording"), "{style}");
            assert_eq!(
                combo_of(&button).as_deref(),
                Some(shown.as_str()),
                "{style}: the row keeps its combination"
            );
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: Escape sends nothing"
            );
        }
    });
}

/// Tab, Shift+Tab and the keypad Tab leave the recording and still move the focus: a recorder
/// that claims them traps a reader on the keyboard (WCAG 2.1.2).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_and_shift_tab_leave_the_recording() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, ..) = first(&page);

            for (key, state) in [
                (Key::Tab, ModifierType::empty()),
                (Key::ISO_Left_Tab, ModifierType::SHIFT_MASK),
                (Key::KP_Tab, ModifierType::empty()),
                (Key::Tab, ModifierType::CONTROL_MASK),
            ] {
                start(&button);
                assert!(button.has_css_class("recording"), "{style}");
                assert_eq!(
                    claims(&button, key, 0, state),
                    0,
                    "{style}: {key:?} is not claimed"
                );
                assert!(
                    !button.has_css_class("recording"),
                    "{style}: {key:?} ends the recording"
                );
            }
            assert!(open.changes.borrow().is_empty(), "{style}");
        }
    });
}

/// A chord leaves as one change to the command that owns the row; Ctrl+A and Ctrl+K, which the
/// text fields and the search of the window use, are recorded and not spent there.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_chord_is_one_change_to_the_command_of_the_row() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, _) = first(&page);

            let control = ChordMods {
                control: true,
                ..ChordMods::default()
            };
            for (key, char_key) in [(Key::a, 'a'), (Key::k, 'k')] {
                let accelerator =
                    accelerator_of(control, ChordKey::Char(char_key)).expect("a letter has a name");
                start(&button);
                assert_eq!(
                    claims(&button, key, 0, ModifierType::CONTROL_MASK),
                    1,
                    "{style}"
                );
                settle();
                assert_eq!(
                    open.changes.borrow().last(),
                    Some(&changed(&command, &accelerator)),
                    "{style}"
                );
                assert!(
                    !button.has_css_class("recording"),
                    "{style}: a chord ends the recording"
                );
            }
            assert_eq!(open.changes.borrow().len(), 2, "{style}");
        }
    });
}

/// A letter typed with Shift, the symbol of a key and a bare key are text, no combination: the
/// core says why under the row, nothing is sent and the recording goes on. A lone modifier is no
/// chord at all: the recording goes on too. The keys that write nothing (Home, the arrows) are
/// combinations with Shift, as the core's key table says.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_key_that_is_no_combination_is_refused_by_the_core_and_a_lone_modifier_goes_on() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let reason =
                tessera_ui::preferences::pages::recorder::modifier_hint(Default::default())
                    .resolve(&tessera_i18n::Localizer::with_locale("en"));
            // The symbol that arrives, the key it sits on, the modifiers held: `<` is Shift+comma.
            for (key, base, state) in [
                (Key::a, Key::a, ModifierType::SHIFT_MASK),
                (Key::less, Key::comma, ModifierType::SHIFT_MASK),
                (Key::a, Key::a, ModifierType::empty()),
            ] {
                // A window of its own: the refusal stays on the page until the next edit.
                let (open, page) = open(style, Rc::clone(&look), None);
                let (button, ..) = first(&page);
                start(&button);
                support::allow_shortcut_inhibition(&open.window);
                assert!(
                    !texts(&page).contains(&reason),
                    "{style}: the page opens without a refusal"
                );
                assert_eq!(
                    claims(&button, key, keycode_of(base), state),
                    1,
                    "{style}: {key:?} is claimed to be refused"
                );
                settle();
                assert!(
                    texts(&page).contains(&reason),
                    "{style}: {key:?} with {state:?} is refused under the row with the core's words"
                );
                // The core says a key without Ctrl, Alt or Super goes on recording.
                assert!(
                    first(&page).0.has_css_class("recording"),
                    "{style}: a refused key leaves the recording on"
                );
                assert!(open.changes.borrow().is_empty(), "{style}: nothing is sent");
            }

            let (session, page) = open(style, Rc::clone(&look), None);
            let (button, command, _) = first(&page);
            for (key, name) in [(Key::F5, "<Shift>F5"), (Key::F6, "<Shift>F6")] {
                start(&button);
                support::allow_shortcut_inhibition(&session.window);
                assert_eq!(
                    claims(&button, key, 0, ModifierType::SHIFT_MASK),
                    1,
                    "{style}: {key:?}"
                );
                settle();
                assert_eq!(
                    session.changes.borrow().last(),
                    Some(&changed(&command, name)),
                    "{style}: Shift with a key that writes nothing is a combination"
                );
            }

            let (session, page) = open(style, look, None);
            let (button, ..) = first(&page);
            start(&button);
            support::allow_shortcut_inhibition(&session.window);
            for (key, state) in [
                (Key::Control_L, ModifierType::CONTROL_MASK),
                (Key::Shift_L, ModifierType::SHIFT_MASK),
            ] {
                assert_eq!(
                    claims(&button, key, 0, state),
                    0,
                    "{style}: {key:?} is no chord"
                );
            }
            assert!(
                button.has_css_class("recording"),
                "{style}: the recording waits for a chord"
            );
            assert!(
                session.changes.borrow().is_empty(),
                "{style}: nothing is sent"
            );
        }
    });
}

/// A key that writes nothing still names a shortcut with Shift alone, and a chord over a key whose
/// symbol is the shifted level names the key itself (Ctrl+Shift+1, not `exclam`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_shift_only_function_key_and_an_unshifted_keycode_are_recorded() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, _) = first(&page);
            let (keycode, base, shifted) = shifted_keycode();
            let state = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK;

            start(&button);
            assert_eq!(
                claims(&button, Key::F5, 0, ModifierType::SHIFT_MASK),
                1,
                "{style}"
            );
            start(&button);
            assert_eq!(claims(&button, shifted, keycode, state), 1, "{style}");
            settle();

            assert_eq!(
                *open.changes.borrow(),
                [
                    changed(
                        &command,
                        &accelerator_of(
                            ChordMods {
                                shift: true,
                                ..ChordMods::default()
                            },
                            ChordKey::Function(5)
                        )
                        .expect("F5 has a name")
                    ),
                    changed(
                        &command,
                        &accelerator_of(
                            ChordMods {
                                control: true,
                                shift: true,
                                ..ChordMods::default()
                            },
                            ChordKey::Char(
                                base.to_unicode()
                                    .expect("the key types a character")
                                    .to_ascii_lowercase()
                            )
                        )
                        .expect("the key is named")
                    ),
                ],
                "{style}"
            );
        }
    });
}

/// A chord the session refuses is a refusal of the session: the feedback band of the window says
/// why, no node of the row repeats it, and the recorder goes back to the combination the tree
/// holds.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_chord_is_said_in_the_feedback_band_and_keeps_the_confirmed_combination() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let reason = "Ctrl+Alt+F12 is held by another command".to_owned();
            let (open, page) = open(style, look, Some(ChangeFailure::Rejected(reason.clone())));
            let (button, command, _) = first(&page);
            let confirmed = combo_of(&button).expect("the button shows the combination");

            start(&button);
            assert_eq!(
                claims(
                    &button,
                    Key::F12,
                    0,
                    ModifierType::CONTROL_MASK | ModifierType::ALT_MASK
                ),
                1,
                "{style}"
            );
            settle();

            assert_eq!(
                *open.changes.borrow(),
                [changed(
                    &command,
                    &accelerator_of(
                        ChordMods {
                            control: true,
                            alt: true,
                            ..ChordMods::default()
                        },
                        ChordKey::Function(12)
                    )
                    .expect("F12 has a name")
                )],
                "{style}: the chord was sent"
            );
            assert!(
                wait_for_feedback(&open.window, &reason),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            let row = support::named::<gtk4::Widget>(&page, &format!("shortcuts.{command}"))
                .ancestor(gtk4::ListBoxRow::static_type())
                .expect("the recorder is in the row of its command");
            assert!(
                !texts(&row).contains(&reason),
                "{style}: a refusal of the session is not a line under the row"
            );
            assert_eq!(
                combo_of(&button).as_deref(),
                Some(confirmed.as_str()),
                "{style}: the recorder keeps the confirmed combination"
            );
            assert!(open.window.is_visible(), "{style}");
        }
    });
}

/// A combination another client holds on the root window is recorded all the same, also when the
/// recording starts again after Escape: a recorder that waits for the key press never gets it from
/// the X server unless the grab is lifted. The key press is sent with xdotool, so the X server
/// decides who receives it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_combination_held_on_the_root_window_is_recorded_after_a_restart() {
    const TEST: &str = "a_combination_held_on_the_root_window_is_recorded_after_a_restart";
    // The grab is taken on the X root window from a second X connection: only an X server has one.
    if !crate::support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"]) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, _) = first(&page);
            let _grab = RootGrab::take(Key::k, ModifierType::CONTROL_MASK | ModifierType::ALT_MASK);

            start(&button);
            support::press_keys(&open.window, &["Escape"]);
            assert!(
                support::wait_until(|| !button.has_css_class("recording")),
                "{style}"
            );
            start(&button);
            assert!(button.has_css_class("recording"), "{style}");
            support::press_keys(&open.window, &["ctrl+alt+k"]);
            assert!(
                support::wait_until(|| !button.has_css_class("recording")),
                "{style}: the key press reaches the recorder through the root grab"
            );

            assert_eq!(
                *open.changes.borrow(),
                [changed(&command, "<Control><Alt>k")],
                "{style}"
            );
        }
    });
}

/// Whether the window's keyboard focus is `widget` or inside it.
fn focus_is_within(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> bool {
    gtk4::prelude::RootExt::focus(window)
        .is_some_and(|focus| focus == *widget || focus.is_ancestor(widget))
}

/// While recording, Ctrl+K is a combination like any other, in the narrow layout too, where the
/// window's own Ctrl+K brings the hidden sidebar over the page and moves the focus to the search
/// field: the key goes the way a keyboard's does (X event, GDK, the window's controllers, the
/// button's), so no window-level accelerator may spend it. Outside the recording the same key
/// still reaches the search field.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn control_k_is_recorded_not_spent_on_the_search_field() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (button, command, _) = first(&page);
            // A monitor 400 px wide holds the window in the compact form. The window shrinks from
            // the side-by-side form, whose own minimum is wider than 400 px, so its surface stops
            // at that minimum, still inside the compact range.
            tessera_ui_gtk_toolkit::preferences::hold_width(&open.window, 400);
            assert!(
                support::wait_until(|| {
                    open.window.surface().is_some_and(|surface| {
                        surface.width()
                            <= tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width()
                                as i32
                    })
                }),
                "{style}: window surface reaches the compact width, now {:?}",
                open.window.surface().map(|surface| surface.width())
            );
            settle();
            let placeholder = en("ui-nav-search-placeholder");
            let search = support::widgets_under(open.window.upcast_ref())
                .into_iter()
                .find(|widget| {
                    widget
                        .downcast_ref::<gtk4::SearchEntry>()
                        .is_some_and(|entry| {
                            entry.widget_name() == "navigation-search"
                                && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
                        })
                })
                .unwrap_or_else(|| panic!("{style}: the window has the search field"));

            button.grab_focus();
            start(&button);
            assert!(button.has_css_class("recording"), "{style}");
            assert!(
                focus_is_within(&open.window, button.upcast_ref()),
                "{style}: the recording keeps the focus on the recorder"
            );
            support::allow_shortcut_inhibition(&open.window);
            support::press_keys(&open.window, &["ctrl+k"]);
            settle();

            assert_eq!(
                *open.changes.borrow(),
                [changed(&command, "<Control>k")],
                "{style}: Ctrl+K is recorded as the row's shortcut"
            );
            assert!(
                !focus_is_within(&open.window, search.upcast_ref()),
                "{style}: the recording does not lose the focus to the search field"
            );

            // Outside the recording the window's Ctrl+K still opens the search.
            button.grab_focus();
            settle();
            support::press_keys(&open.window, &["ctrl+k"]);
            assert!(
                support::wait_until(|| focus_is_within(&open.window, search.upcast_ref())),
                "{style}: Ctrl+K outside the recording focuses the search field"
            );
        }
    });
}

/// The recorder shows the combination as a reader reads it: the keys of the chord, never the
/// bracket of the accelerator syntax.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_recorder_shows_the_combination_as_a_reader_reads_it() {
    crate::support::synced(|| {
        use tessera_settings::Settings;
        use tessera_ui::PreferencesModel;

        for (style, look) in looks() {
            let (_open, page) = open(style, look, None);
            let (button, command, _) = first(&page);
            let localizer = crate::support::en_localizer();
            let model = PreferencesModel::from_config(Settings::default(), &localizer);
            let accelerator = model
                .shortcuts
                .command_accelerators
                .get(&command)
                .cloned()
                .unwrap_or_default();
            let expected = if accelerator.is_empty() {
                en("ui-shortcut-disabled")
            } else {
                tessera_ui::combination_label(&accelerator, &localizer)
                    .unwrap_or_else(|| accelerator.clone())
            };
            let shown = combo_of(&button).expect("the button shows the combination");
            assert_eq!(
                shown, expected,
                "{style}: the recorder shows the keys of the combination"
            );
            assert!(
                !shown.contains('<') && !shown.contains('>'),
                "{style}: the shown combination names no bracket: {shown:?}"
            );
        }
    });
}

/// The keycode of the key that types `key` in the test keymap.
fn keycode_of(key: Key) -> u32 {
    gtk4::gdk::Display::default()
        .and_then(|display| display.map_keyval(key))
        .and_then(|keys| keys.first().map(|key| key.keycode()))
        .expect("the test keymap has the key")
}

fn shifted_keycode() -> (u32, Key, Key) {
    let display = gtk4::gdk::Display::default().expect("the test display is available");
    for keycode in 8..=255 {
        let Some(entries) = display.map_keycode(keycode) else {
            continue;
        };
        let level = |wanted| {
            entries
                .iter()
                .find(|(key, _)| key.group() == 0 && key.level() == wanted)
                .map(|(_, key)| *key)
        };
        if let (Some(base), Some(shifted)) = (level(0), level(1))
            && base != shifted
            && base.name().is_some()
            && shifted.name().is_some()
        {
            return (keycode, base, shifted);
        }
    }
    panic!("the test keymap has no key with a shifted symbol");
}

/// Takes `keycode` with `modifiers` on the root window of the display from a second X connection,
/// as the daemon and the window manager do for the shortcuts they own. The grab lasts as long as
/// the value.
struct RootGrab {
    /// Closing the connection releases the grab.
    _connection: x11rb::rust_connection::RustConnection,
}

impl RootGrab {
    fn take(key: Key, modifiers: ModifierType) -> Self {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::{ConnectionExt, GrabMode, ModMask};

        let display = gtk4::gdk::Display::default().expect("a display");
        let keycode = display
            .map_keyval(key)
            .and_then(|keys| keys.first().map(|key| key.keycode()))
            .expect("the key has a keycode") as u8;
        let (connection, screen) =
            x11rb::connect(None).expect("the private X server accepts a second connection");
        let root = connection.setup().roots[screen].root;
        let none = ModMask::from(0u16);
        let base = u16::from(
            (if modifiers.contains(ModifierType::CONTROL_MASK) {
                ModMask::CONTROL
            } else {
                none
            }) | (if modifiers.contains(ModifierType::ALT_MASK) {
                ModMask::M1
            } else {
                none
            }),
        );
        // The lock variants, as the window manager grabs each key.
        for lock in [0, u16::from(ModMask::LOCK), u16::from(ModMask::M2)] {
            connection
                .grab_key(
                    false,
                    root,
                    ModMask::from(base | lock),
                    keycode,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .expect("GrabKey is sent")
                .check()
                .expect("the root grab is accepted");
        }
        connection.flush().expect("the grab is flushed");
        Self {
            _connection: connection,
        }
    }
}
