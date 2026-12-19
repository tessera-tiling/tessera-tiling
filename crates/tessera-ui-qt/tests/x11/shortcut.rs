// SPDX-License-Identifier: GPL-3.0-or-later
//! Tessera's own global shortcuts (and the window manager's) are grabbed on the root window, so
//! the X server hands a held combination to the grabber and the window never sees it. The test
//! takes the same kind of grab for the chord of another command, records that chord on the
//! first shortcut row (KDE's `KeySequenceItem`, which holds the keyboard while it records) with
//! `xdotool`, and expects the row to say, with the session's own words (the configuration's
//! refusal, worded by the catalog), that the combination is already used by the command that
//! owns it. Without the window holding the keyboard while the row records, the chord goes to
//! the grabber, the row records nothing and no owner is named.

use crate::support;
use std::cell::RefCell;
use std::process::Command;
use std::rc::Rc;
use tessera_core::actions::chord::{ModifierGroup, PrimaryModifier, parse_shortcut_accelerator};
use tessera_core::actions::keys::neutral_key;
use tessera_settings::shortcuts::{Bindings, CommandBinding};
use tessera_ui::preferences::sections::describe_shortcuts;
use tessera_ui::{ChangeFailure, PreferencesChange, SectionId};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

/// A client of the X server that holds `accelerator` on the root window, as the window
/// manager and Tessera's global shortcuts do.
struct RootGrab {
    /// The grab ends with the connection.
    _connection: RustConnection,
    /// What `xdotool key` is given to press the chord.
    xdotool: String,
}

impl RootGrab {
    /// `accelerator` is `<Modifier>…<k>` with a one-letter key.
    fn take(accelerator: &str) -> Self {
        let mut modifiers = 0u16;
        let mut names = Vec::new();
        let mut rest = accelerator;
        while let Some(after) = rest.strip_prefix('<') {
            let (modifier, tail) = after.split_once('>').expect("a closed modifier");
            let (mask, name) = match modifier {
                "Control" => (0x4, "ctrl"),
                "Alt" => (0x8, "alt"),
                "Shift" => (0x1, "shift"),
                "Super" => (0x40, "super"),
                other => panic!("no modifier {other} in {accelerator}"),
            };
            modifiers |= mask;
            names.push(name.to_owned());
            rest = tail;
        }
        assert!(
            rest.len() == 1 && rest.is_ascii(),
            "{accelerator} ends in a one-letter key"
        );
        let keysym = u32::from(rest.as_bytes()[0].to_ascii_lowercase());
        names.push(rest.to_ascii_lowercase());
        let connection = grab_root_key(keysym, modifiers)
            .unwrap_or_else(|error| panic!("the root grab of {accelerator}: {error}"));
        Self {
            _connection: connection,
            xdotool: names.join("+"),
        }
    }
}

/// Grabs `keysym` with the core `modifiers` mask on the root window of the `DISPLAY` server;
/// a chord another client already holds is an error.
fn grab_root_key(keysym: u32, modifiers: u16) -> Result<RustConnection, String> {
    let (connection, screen) = x11rb::connect(None).map_err(|error| error.to_string())?;
    let root = connection.setup().roots[screen].root;
    let (min, max) = (
        connection.setup().min_keycode,
        connection.setup().max_keycode,
    );
    let mapping = connection
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?;
    let per_key = usize::from(mapping.keysyms_per_keycode);
    let offset = mapping
        .keysyms
        .chunks(per_key)
        .position(|symbols| symbols.contains(&keysym))
        .ok_or_else(|| format!("the keymap has no key for keysym {keysym:#x}"))?;
    let keycode = min + u8::try_from(offset).map_err(|error| error.to_string())?;
    connection
        .grab_key(
            false,
            root,
            xproto::ModMask::from(modifiers),
            keycode,
            xproto::GrabMode::ASYNC,
            xproto::GrabMode::ASYNC,
        )
        .map_err(|error| error.to_string())?
        .check()
        .map_err(|error| error.to_string())?;
    connection.flush().map_err(|error| error.to_string())?;
    Ok(connection)
}

fn xdotool(args: &[&str]) {
    let status = Command::new("xdotool")
        .args(args)
        .status()
        .expect("xdotool runs");
    assert!(status.success(), "xdotool {args:?} failed");
}

crate::support::qt_tests! {
    fn recording_a_taken_chord_names_its_owner() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let described = describe_shortcuts(&localizer);
        let recorder = described.first().expect("a shortcut row").clone();
        // The command that already holds this chord in the default bindings, named by hand.
        const OWNER_COMMAND: &str = "toggle-tiling";
        const OWNER_ACCELERATOR: &str = "<Control><Alt><Shift>t";
        assert_eq!(
            described
                .iter()
                .find(|row| row.action.action_id() == OWNER_COMMAND)
                .map(|row| row.accelerator.as_str()),
            Some(OWNER_ACCELERATOR),
            "the fixture names the chord {OWNER_COMMAND} holds"
        );
        assert_ne!(
            recorder.action.action_id(),
            OWNER_COMMAND,
            "the recorded row is another command"
        );
        let owner_name = tessera_ui::command_message_id(OWNER_COMMAND)
            .map_or_else(|| OWNER_COMMAND.to_owned(), |id| localizer.text(id));
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("owner", owner_name);
        let refusal = localizer.text_with("error-ui-shortcut-in-use", &args);

        let expected = PreferencesChange::SetShortcut {
            shortcut: recorder.action,
            accelerator: OWNER_ACCELERATOR.to_owned(),
        };
        let rejection = refusal.clone();
        // The configuration's own owner rule (`AppConfig::set_shortcut`): a chord another
        // command holds is refused, and a refusal leaves the bindings as they were.
        let bindings = Rc::new(RefCell::new(Bindings::default()));
        let before = bindings.borrow().clone();
        let held = Rc::clone(&bindings);
        let (state, root) = crate::window::open("en", move |change| {
            if change == &expected {
                let PreferencesChange::SetShortcut { shortcut, accelerator } = change else {
                    unreachable!("expected is a SetShortcut");
                };
                let (key, names) = parse_shortcut_accelerator(accelerator, PrimaryModifier::Control)
                    .expect("the recorded chord parses");
                let chord = (
                    names.iter().filter_map(|name| name.parse::<ModifierGroup>().ok()).collect(),
                    neutral_key(&key),
                );
                let bindings = held.borrow();
                let owner = bindings.commands.iter().find_map(|(command, binding)| match binding {
                    CommandBinding::Key(binding)
                        if bindings.resolved_chord(binding).as_ref() == Some(&chord) =>
                    {
                        Some(command)
                    }
                    _ => None,
                });
                match owner {
                    Some(owner) if owner != shortcut.action_id() => {
                        Err(ChangeFailure::Rejected(rejection.clone()))
                    }
                    _ => Ok(()),
                }
            } else {
                eprintln!("shortcut test: unmatched change {change:?}, wanted {expected:?}");
                Ok(())
            }
        });

        let page = state
            .pages()
            .iter()
            .position(|page| page.section == SectionId::Shortcuts)
            .expect("the window has a Shortcuts page");
        assert!(root.invoke_text("selectSection", "", i32::try_from(page).unwrap()));
        support::settle();
        // The page opens on the main commands: the chip of every command lists them all.
        assert!(root.emit("shortcuts-group-all", "clicked"));
        support::settle();
        let command = recorder
            .key
            .strip_prefix("shortcuts.")
            .unwrap_or(&recorder.key);
        let recorder_object = format!("shortcuts-recorder-{command}");
        assert!(
            support::until(|| root.text_of(&recorder_object, "visible").is_some()),
            "the Shortcuts page never listed {}",
            recorder.key
        );

        let confirmed = root
            .text_of(&recorder_object, "keySequence")
            .expect("the recorder shows its confirmed sequence");

        // The chord is held on the root window before the row records.
        let grab = RootGrab::take(OWNER_ACCELERATOR);
        let id = root.window_id();
        assert_ne!(id, 0, "a shown window has an X window id");
        xdotool(&["windowfocus", &id.to_string()]);
        support::settle();
        // Clicking KDE's key sequence control starts its recording, which holds the keyboard
        // (the control's own grab); the chord is then the change.
        assert!(root.emit(&recorder_object, "startCapturing"));
        support::settle();

        xdotool(&["key", "--clearmodifiers", &grab.xdotool]);
        // The window reports a rejected edit in its feedback band.
        let shown = support::until(|| {
            root.text_of("feedback", "visible").as_deref() == Some("true")
                && root.text_of("feedback", "text")
                    .is_some_and(|text| text.contains(&refusal))
        });
        assert!(
            shown,
            "the window does not name the owner: wanted {refusal:?}, got {:?}",
            root.text_of("feedback", "text")
        );
        assert_eq!(
            root.text_of(&recorder_object, "keySequence").as_deref(),
            Some(confirmed.as_str()),
            "the recorder keeps the confirmed combination"
        );
        assert_eq!(
            *bindings.borrow(),
            before,
            "a refused combination changes nothing"
        );
        drop(grab);
        // Hidden before the process exits: a window still shown while `exit` runs races its
        // render thread (SIGSEGV in the Mesa swapchain after the test has passed).
        assert!(root.set_bool("visible", false));
        support::settle();
    }
}
