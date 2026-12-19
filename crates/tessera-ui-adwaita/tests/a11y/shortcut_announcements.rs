// SPDX-License-Identifier: GPL-3.0-or-later
//! What a shortcut row says to a screen reader once the reader confirms a combination:
//! the recorded chord, "Disable" and a refused chord (which announces the combination that
//! stays). The text, the politeness and the moment are what the reader hears while the focus
//! stays on the button, so each is asserted on the AT-SPI `Announcement` events of the
//! process; Orca itself is not exercised.
//!
//! Needs the registry of the `all` live session; without it each test prints `UNRUN`.

use crate::support;

use std::rc::Rc;

use crate::support::atspi::{Announcements, registry_or_unrun};
use crate::support::{each_look, en, en_localizer, en_with, find_named, section_stack, settle};
use gtk4::gdk::{Key, ModifierType};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::sections::{ShortcutRowDescription, describe_shortcuts};
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::GtkLook;

/// GTK's `GTK_ACCESSIBLE_ANNOUNCEMENT_PRIORITY_MEDIUM`, as AT-SPI carries it: polite.
const POLITE: i32 = 1;

struct Row {
    window: gtk4::ApplicationWindow,
    change: gtk4::Button,
    description: ShortcutRowDescription,
    announcements: Announcements,
}

impl Row {
    /// The first shortcut row of a window drawn with `look`, whose session answers every
    /// change with `outcome`; a screen reader has read the tree.
    fn open(
        style: &str,
        look: Rc<dyn GtkLook>,
        outcome: impl Fn() -> Result<(), ChangeFailure> + 'static,
    ) -> Self {
        Self::open_shaped(style, look, outcome, Rc::new(|_| {}))
    }

    /// As `open`, with the session's model changed by `shape` each time it is read.
    fn open_shaped(
        style: &str,
        look: Rc<dyn GtkLook>,
        outcome: impl Fn() -> Result<(), ChangeFailure> + 'static,
        shape: Rc<dyn Fn(&mut PreferencesModel)>,
    ) -> Self {
        gtk4::init().expect("GTK display is available");
        let app = support::application(format!("app.tesseratiling.test.shortcut_announce.{style}"));

        // The session behind the window: it holds the model the window reads, and a change it
        // accepts goes into it, so a reader hears what the command has now.
        let held = Rc::new(std::cell::RefCell::new({
            let mut model = PreferencesModel::from_config(Settings::default(), &en_localizer());
            shape(&mut model);
            model
        }));
        let snapshot = Rc::new({
            let held = Rc::clone(&held);
            let shape = Rc::clone(&shape);
            move || {
                let mut model = held.borrow().clone();
                shape(&mut model);
                model
            }
        });
        crate::support::configure_with_snapshot(
            &app,
            look,
            snapshot(),
            {
                let snapshot = Rc::clone(&snapshot);
                move || snapshot()
            },
            {
                let held = Rc::clone(&held);
                move |change| {
                    let outcome = outcome();
                    if outcome.is_ok() {
                        let confirmed = match &change {
                            PreferencesChange::SetShortcut {
                                shortcut,
                                accelerator,
                            } => Some((shortcut.action_id().to_owned(), accelerator.clone())),
                            PreferencesChange::SetCommandShortcut {
                                command,
                                accelerator,
                            } => Some((command.clone(), accelerator.clone())),
                            _ => None,
                        };
                        if let Some((command, accelerator)) = confirmed {
                            held.borrow_mut()
                                .shortcuts
                                .command_accelerators
                                .insert(command, accelerator);
                        }
                    }
                    outcome
                }
            },
        );
        app.activate_action("preferences", None);
        settle();

        let window = app
            .windows()
            .into_iter()
            .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
            .expect("the preferences window is open");
        let root = window.child().expect("the window has a root");
        section_stack(&root).set_visible_child_name(SectionId::Shortcuts.id());
        settle();

        let description = describe_shortcuts(&en_localizer()).remove(0);
        let button = |name: &str| {
            find_named(&root, name)
                .unwrap_or_else(|| panic!("no control named {name}"))
                .downcast::<gtk4::Button>()
                .expect("the control is a button")
        };
        let change = button(&description.key);
        let announcements = Announcements::listen();

        Self {
            window,
            change,
            description,
            announcements,
        }
    }

    /// Chooses `option` in the row's "More options" menu button, the way a reader does: names the
    /// button for the action, then activates the entry that shows the option.
    fn choose(&self, option: &str) {
        let name = en_with(
            "ui-shortcut-more-for",
            &[("action", self.description.label.as_str())],
        );
        let more = support::find_widget(
            self.window.child().expect("the window has a root").as_ref(),
            &|widget| {
                widget.is::<gtk4::MenuButton>() && support::accessible_label_is(widget, &name)
            },
        )
        .and_downcast::<gtk4::MenuButton>()
        .unwrap_or_else(|| panic!("the row has its \"More options\" menu button"));
        let menu = more
            .menu_model()
            .expect("the menu button lists its options");
        let text = en(option);
        let at = (0..menu.n_items())
            .find(|at| {
                menu.item_attribute_value(*at, "label", None)
                    .and_then(|label| label.get::<String>())
                    .is_some_and(|label| label == text)
            })
            .unwrap_or_else(|| panic!("the \"More options\" menu offers {option:?}"));
        let target = menu
            .item_attribute_value(at, "target", None)
            .expect("the entry carries the position it picks");
        more.activate_action("menu.pick", Some(&target))
            .expect("the menu picks the option");
        settle();
    }

    /// Records Ctrl+A in the row: "Change" starts the recording, the chord confirms it.
    fn record_ctrl_a(&self) {
        self.change.emit_clicked();
        settle();
        let controllers = self.change.observe_controllers();
        let claimed = (0..controllers.n_items())
            .filter_map(|index| {
                controllers
                    .item(index)?
                    .downcast::<gtk4::EventControllerKey>()
                    .ok()
            })
            .filter(|controller| {
                controller.emit_by_name::<bool>(
                    "key-pressed",
                    &[&Key::a, &0u32, &ModifierType::CONTROL_MASK],
                )
            })
            .count();
        assert_eq!(claimed, 1, "the recording claims the chord");
        settle();
    }

    /// The text the reader hears for this row's action: `id` with `combination`, if any.
    fn spoken(&self, id: &str, combination: Option<&str>) -> String {
        match combination {
            Some(combination) => en_with(
                id,
                &[
                    ("action", self.description.label.as_str()),
                    ("combination", combination),
                ],
            ),
            None => en_with(id, &[("action", self.description.label.as_str())]),
        }
    }

    fn assert_announced(&self, text: &str, what: &str) {
        assert!(
            self.announcements.wait_for(text),
            "{what}: {text:?} was never announced; announced: {:?}",
            self.announcements.all()
        );
        let priorities: Vec<i32> = self
            .announcements
            .all()
            .into_iter()
            .filter(|(spoken, _)| spoken == text)
            .map(|(_, priority)| priority)
            .collect();
        assert!(
            priorities.iter().all(|priority| *priority == POLITE),
            "{what}: {text:?} must be polite, got priorities {priorities:?}"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_recorded_chord_is_announced_politely_in_the_words_of_its_keys() {
    if !registry_or_unrun("a_recorded_chord_is_announced_politely") {
        return;
    }
    each_look(|style, look| {
        let row = Row::open(style, look.clone(), || Ok(()));
        row.announcements.clear();

        row.record_ctrl_a();

        row.assert_announced(
            &row.spoken("ui-shortcut-announce-set", Some("Ctrl+A")),
            &format!("{style}: the recorded chord"),
        );
        row.window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn disabling_a_shortcut_is_announced_without_a_combination() {
    if !registry_or_unrun("disabling_a_shortcut_is_announced") {
        return;
    }
    each_look(|style, look| {
        let row = Row::open(style, look.clone(), || Ok(()));
        row.announcements.clear();

        row.choose("ui-shortcut-disable");

        row.assert_announced(
            &row.spoken("ui-shortcut-announce-disabled", None),
            &format!("{style}: the shortcut is disabled"),
        );
        row.window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_chord_announces_the_combination_that_stays() {
    if !registry_or_unrun("a_refused_chord_announces_the_combination_that_stays") {
        return;
    }
    each_look(|style, look| {
        let row = Row::open(style, look.clone(), || {
            Err(ChangeFailure::Rejected("refused".to_owned()))
        });
        let kept = tessera_ui::combination_label(&row.description.accelerator, &en_localizer())
            .expect("the default combination parses");
        row.announcements.clear();

        row.record_ctrl_a();

        row.assert_announced(
            &row.spoken("ui-shortcut-announce-set", Some(&kept)),
            &format!("{style}: the refusal puts the previous combination back before it is read"),
        );
        assert!(
            !row.announcements
                .all()
                .iter()
                .any(|(spoken, _)| spoken.contains("Ctrl+A")),
            "{style}: the refused chord is never announced as the shortcut: {:?}",
            row.announcements.all()
        );
        row.window.destroy();
    });
}

/// A collision that appears on a row once its combination is saved is a failure line on that
/// row, saying who holds the combination, and it is announced with the owner, so the reader hears
/// it without leaving the button. The role of the line is the core's to declare; the window only
/// shows what the tree says.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_collision_shows_under_its_action_and_is_announced() {
    if !registry_or_unrun("a_collision_shows_under_its_action_and_is_announced") {
        return;
    }
    each_look(|style, look| {
        let collide = Rc::new(std::cell::Cell::new(false));
        let action = describe_shortcuts(&en_localizer()).remove(0).action;
        let row = Row::open_shaped(
            style,
            look.clone(),
            || Ok(()),
            Rc::new({
                let collide = Rc::clone(&collide);
                move |model| {
                    if collide.get() {
                        model.shortcuts.collisions = vec![tessera_ui::ShortcutCollisionRow {
                            command: action.action_id().into(),
                            accelerator: "<Control>a".to_owned(),
                            owner: "taken by xfce4-terminal".to_owned(),
                        }];
                    }
                }
            }),
        );
        // The line of the row that names the owner: the tree declares it only while the
        // combination of the row is taken.
        let root = row.window.child().expect("the window has a root");
        let owner = en_with(
            "ui-shortcut-collision-occupied",
            &[("owner", "taken by xfce4-terminal")],
        );
        let line = || {
            support::find_widget(root.as_ref(), &|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == owner.as_str())
            })
            .and_downcast::<gtk4::Label>()
        };
        assert!(
            line().is_none(),
            "{style}: nothing collides, so no line says it"
        );
        row.announcements.clear();

        collide.set(true);
        row.record_ctrl_a();

        let line = line().expect("the row has its collision line");
        assert_eq!(
            line.text().as_str(),
            owner,
            "{style}: the line says who holds the combination"
        );
        // The words the core's catalog gives the conflict of a shortcut, not a wording of this test.
        let spoken = en_with(
            "ui-about-warning-shortcut",
            &[
                ("action", row.description.label.as_str()),
                ("owner", "taken by xfce4-terminal"),
            ],
        );
        assert!(
            row.announcements.wait_for(&spoken),
            "{style}: {spoken:?} was never announced; announced: {:?}",
            row.announcements.all()
        );
        row.window.destroy();
    });
}

/// Starting a recording tells the reader, without moving the focus, that the row waits for the
/// combination and how to leave: the same words as the notice over the window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn starting_a_recording_says_how_to_cancel() {
    if !registry_or_unrun("starting_a_recording_says_how_to_cancel") {
        return;
    }
    each_look(|style, look| {
        let row = Row::open(style, look.clone(), || Ok(()));
        row.announcements.clear();

        row.change.emit_clicked();
        settle();

        row.assert_announced(
            &en("ui-shortcuts-recording-started"),
            &format!("{style}: the recording started"),
        );
        row.window.destroy();
    });
}
