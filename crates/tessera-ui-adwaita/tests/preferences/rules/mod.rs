// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Rules page in a real preferences window, once per compiled look: the core declares it as a
//! tree (`RulesPageState`) and the generic peers realize it, with the editor as a layer inside the
//! window and the notice of a removal as the look's toast. These tests drive the controls a reader
//! reaches (the switch, the edit and remove buttons of a rule, the "New rule" button, the editor,
//! the default radios) and read what the window sends back; what the tree says (the order of the
//! blocks, the sentence of a rule, the verdict of the tester) is the core's to test.
//!
//! A refusal of the session is told in the feedback band of the window and the control goes back
//! to the confirmed value; it is never a line under the row.
//!
//! The windows need a display, never the user's session:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences rules:: -- --test-threads=1`.

use crate::support::{self, OpenPreferences, en, looks, settle};

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::rules::{exact_title_pattern, literal_title_pattern};
use tessera_settings::FloatingBundle;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel, WorkspaceAssignmentRow};
use tessera_ui_gtk_toolkit::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

mod editing;
mod editor;

/// The rule editor while it is shown: a layer inside the preferences window, never a window of
/// its own.
fn editor(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    support::find_named(window.upcast_ref(), "rules.editor").filter(gtk4::Widget::is_mapped)
}
mod empty;
mod order;
mod page;
mod row_height;
mod undo_retry;

/// The window of `look` on the Rules section over a model with one floating rule for `firefox`
/// (and one that matches a window title of `docs` when `titled`), every change answered by `refusal`
/// when there is one.
fn open(
    style: &str,
    look: Rc<dyn GtkLook>,
    titled: bool,
    refusal: Option<ChangeFailure>,
) -> (OpenPreferences, gtk4::Widget) {
    let mut floating = vec![bundle("firefox", &[])];
    if titled {
        floating.push(bundle("docs", &[literal_title_pattern("Inbox")]));
    }
    open_rules(style, look, floating, vec![], refusal)
}

/// The window of `look` on the Rules section over the rules of `floating` and `areas`, every
/// change answered by `refusal` when there is one.
fn open_rules(
    style: &str,
    look: Rc<dyn GtkLook>,
    floating: Vec<FloatingBundle>,
    areas: Vec<WorkspaceAssignmentRow>,
    refusal: Option<ChangeFailure>,
) -> (OpenPreferences, gtk4::Widget) {
    let mut builder = OpenPreferences::builder(look)
        .id(&format!("rules.{style}"))
        .model(move |model| {
            model.floating.applications = floating.clone();
            model.workspace_assignment_rows = areas.clone();
        });
    if let Some(refusal) = refusal {
        builder = builder.refusing(refusal);
    }
    let open = builder.open();
    let page = support::show_section(&open.window, SectionId::Rules, style);
    (open, page)
}

/// A window whose session writes what it is asked into its own model, so the page reads the rule
/// list the session holds, until `unwritable` is set: then every change fails as not saved.
struct Live {
    open: OpenPreferences,
    unwritable: Rc<Cell<bool>>,
}

/// The change the session makes of the model for the changes of the Rules page.
fn write(model: &mut PreferencesModel, change: &PreferencesChange) {
    match change {
        PreferencesChange::RemoveFloatingRule { index } => {
            model.floating.applications.remove(*index);
        }
        PreferencesChange::RestoreFloatingRule { removed } => {
            let at = removed.index.min(model.floating.applications.len());
            model
                .floating
                .applications
                .insert(at, removed.bundle.clone());
        }
        PreferencesChange::RemoveWorkspaceAssignment { index } => {
            model.workspace_assignment_rows.remove(*index);
        }
        PreferencesChange::RestoreWorkspaceAssignment { index, row } => {
            let at = (*index).min(model.workspace_assignment_rows.len());
            model.workspace_assignment_rows.insert(at, row.clone());
        }
        PreferencesChange::SetFloatingIsBlacklist(is_blacklist) => {
            model.floating.is_blacklist = *is_blacklist;
        }
        PreferencesChange::MoveWorkspaceAssignment { index, to } => {
            let row = model.workspace_assignment_rows.remove(*index);
            model.workspace_assignment_rows.insert(*to, row);
        }
        PreferencesChange::ReplaceRule {
            source,
            title_position,
            app,
            condition,
            effect,
            open_in_main,
            sticky,
            open_fullscreen,
            float_placement,
        } => model.replace_rule(
            *source,
            *title_position,
            app,
            condition,
            *effect,
            tessera_ui::preferences::RuleBehavior {
                open_in_main: *open_in_main,
                sticky: *sticky,
                open_fullscreen: *open_fullscreen,
                float_placement: *float_placement,
            },
        ),
        _ => {}
    }
}

/// The floating rule of `app` for the windows whose title matches one of `titles` (every window
/// of it when there is none).
fn bundle(app: &str, titles: &[String]) -> FloatingBundle {
    FloatingBundle {
        bundle_id: app.into(),
        window_titles: titles.to_vec(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }
}

/// The area rule of `app` that opens its windows on `workspace`.
fn assignment(app: &str, titles: &[String], workspace: u32) -> WorkspaceAssignmentRow {
    WorkspaceAssignmentRow {
        id: app.into(),
        window_titles: titles.to_vec(),
        workspace,
        enabled: true,
    }
}

/// The window of `look` on the Rules section over the rules of `floating` and `areas`, answered by
/// a session that writes them; `tag` keeps the application id of each test apart.
fn live(
    tag: &str,
    style: &str,
    look: &Rc<dyn GtkLook>,
    floating: Vec<FloatingBundle>,
    areas: Vec<WorkspaceAssignmentRow>,
) -> (Live, gtk4::Widget) {
    let mut model = support::default_model();
    model.floating.applications = floating;
    model.workspace_assignment_rows = areas;
    let opened_with = model.clone();
    let model = Rc::new(RefCell::new(model));
    let held = Rc::clone(&model);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let unwritable = Rc::new(Cell::new(false));
    let services = PreferencesServices::new(
        Rc::new({
            let model = Rc::clone(&model);
            move || model.borrow().clone()
        }),
        Rc::new({
            let (changes, unwritable) = (Rc::clone(&changes), Rc::clone(&unwritable));
            move |change| {
                if unwritable.get() {
                    return Err(ChangeFailure::NotSaved {
                        message: en("ui-feedback-not-saved"),
                        detail: "EACCES".to_owned(),
                    });
                }
                write(&mut model.borrow_mut(), &change);
                changes.borrow_mut().push(change);
                Ok(())
            }
        }),
    );
    let (app, window) = support::open_with_services(
        &format!("app.tesseratiling.test.preferencesRules.{tag}.{style}"),
        &**look,
        &services,
    );
    let page = support::show_section(&window, SectionId::Rules, style);
    (
        Live {
            open: OpenPreferences {
                app,
                window,
                changes,
                model: opened_with,
                session: held,
            },
            unwritable,
        },
        page,
    )
}

/// What a control is called: its accessible name, else the label of a button. An icon button
/// (Edit, Remove, Earlier, Later and Close) has no label, only the name.
fn name_of(widget: &gtk4::Widget) -> Option<String> {
    support::accessible_property_text(widget, gtk4::AccessibleProperty::Label).or_else(|| {
        widget
            .downcast_ref::<gtk4::Button>()?
            .label()
            .map(Into::into)
    })
}

/// The control under `root` whose accessible name starts with `prefix` and which is a `T`, in the
/// order the page draws them: the buttons and switches of a rule are named for its application.
fn named_like<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, prefix: &str) -> Vec<T> {
    support::widgets_under(root)
        .into_iter()
        .filter(|widget| name_of(widget).is_some_and(|name| name.starts_with(prefix)))
        .filter_map(|widget| widget.downcast::<T>().ok())
        .collect()
}

/// The start of the core's English name `id`, up to where its `app` argument goes.
#[allow(dead_code)]
pub(crate) fn name_prefix(id: &str) -> String {
    const MARK: &str = "\u{1}";
    let name = support::en_with(id, &[("app", MARK)]);
    name.split_once(MARK)
        .expect("the name carries the application")
        .0
        .to_string()
}

/// The list row of the rule whose sentence contains `part`, such as "Firefox" or "Inbox".
fn rule_row(root: &gtk4::Widget, part: &str) -> gtk4::ListBoxRow {
    let label = support::find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.is_mapped() && label.text().contains(part))
    })
    .unwrap_or_else(|| panic!("no rule reads {part:?}"));
    label
        .ancestor(gtk4::ListBoxRow::static_type())
        .and_downcast()
        .expect("a rule is a row of its list")
}

/// The button that reads `text` in the row of the rule whose sentence contains `part`: the way a
/// reader reaches the Edit and Remove of one rule (named `Edit rule for <app>`).
fn rule_row_button(root: &gtk4::Widget, part: &str, text: &str) -> gtk4::Button {
    button_of(rule_row(root, part).upcast_ref(), text)
}

/// The Earlier (`later` false) or Later button of the rule whose sentence contains `part`.
fn rule_row_move(root: &gtk4::Widget, part: &str, later: bool) -> gtk4::Button {
    let ends = if later { " later" } else { " earlier" };
    let key = if later {
        "ui-rules-move-later"
    } else {
        "ui-rules-move-earlier"
    };
    // The name carries the whole sentence of the rule: match its frame and the application.
    const MARK: &str = "\u{1}";
    let framed = support::en_with(key, &[("rule", MARK)]);
    let (head, tail) = framed.split_once(MARK).expect("the name carries the rule");
    let row = rule_row(root, part);
    let buttons: Vec<gtk4::Button> = support::widgets_under(row.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .collect();
    buttons
        .iter()
        .find(|button| {
            name_of(button.upcast_ref()).is_some_and(|name| {
                name.starts_with(head) && name.ends_with(tail) && name.contains(part)
            })
        })
        .cloned()
        .unwrap_or_else(|| panic!("no button moves {part:?}{ends}"))
}

/// Presses `key` from where the focus is until it comes back to a widget it has been on, and
/// returns the widgets it visited in order.
pub(crate) fn focus_walk(window: &gtk4::ApplicationWindow, key: &str) -> Vec<gtk4::Widget> {
    let mut visited: Vec<gtk4::Widget> = Vec::new();
    let limit = support::widgets_under(window.upcast_ref()).len() + 1;
    for _ in 0..limit {
        support::press_keys(window, &[key]);
        settle();
        let Some(focus) = gtk4::prelude::GtkWindowExt::focus(window) else {
            break;
        };
        if visited.contains(&focus) {
            break;
        }
        visited.push(focus);
    }
    visited
}

/// Waits for the page to list `count` rules, then asserts it.
fn assert_listed(page: &gtk4::Widget, count: usize, what: &str) {
    support::wait_until_within(Duration::from_secs(2), || rules_listed(page) == count);
    assert_eq!(rules_listed(page), count, "{what}");
}

/// How many rules the page lists: one Remove button each.
fn rules_listed(root: &gtk4::Widget) -> usize {
    named_like::<gtk4::Button>(root, &en("ui-rules-remove"))
        .iter()
        .filter(|button| button.is_mapped())
        .count()
}

/// Every text shown under `root`.
fn texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    support::texts_under(root, &mut texts);
    texts
}

/// The button of the page called `text`: by exactly that name first, else by a name that starts
/// with it (`Edit rule` for `Edit rule for Firefox`).
fn button_of(root: &gtk4::Widget, text: &str) -> gtk4::Button {
    let find = |matches: &dyn Fn(&str) -> bool| {
        support::find_widget(root, &|widget| {
            widget.is_mapped()
                && widget.downcast_ref::<gtk4::Button>().is_some()
                && name_of(widget).is_some_and(|name| matches(&name))
        })
    };
    find(&|name| name == text)
        .or_else(|| find(&|name| name.starts_with(text)))
        .and_downcast()
        .unwrap_or_else(|| panic!("no button reads {text:?}"))
}

/// The Undo button of the notice of a removal: the button of the `AdwToast` of the libadwaita
/// look, or of the line of the plain one.
fn undo(window: &gtk4::ApplicationWindow) -> Option<gtk4::Button> {
    let text = en("ui-rules-undo");
    support::find_widget(window.upcast_ref(), &|widget| {
        widget.is_mapped()
            && widget
                .downcast_ref::<gtk4::Button>()
                .is_some_and(|button| button.label().as_deref() == Some(text.as_str()))
    })
    .and_downcast()
}

/// Waits for the Undo of the last removal to be on screen.
fn wait_for_undo(window: &gtk4::ApplicationWindow) -> gtk4::Button {
    assert!(
        support::wait_until_within(Duration::from_secs(3), || undo(window).is_some()),
        "the removal is said with an Undo"
    );
    undo(window).expect("the Undo is on screen")
}

/// The editor wherever the look shows it: inside the window, as the contract asks, or in a
/// window of its own while a look has not moved it yet.
pub(crate) fn editor_anywhere(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    editor(window)
        .or_else(|| {
            gtk4::Window::list_toplevels()
                .iter()
                .find_map(|top| support::find_named(top, "rules.editor"))
                .filter(gtk4::Widget::is_mapped)
        })
        .map(support::with_footer)
}

/// What the feedback band of the window says while it is on screen: the band is the widget the
/// look marks with `tessera-banner`.
pub(crate) fn feedback(window: &gtk4::ApplicationWindow) -> Option<String> {
    let band = support::error_banner::banner(window)?;
    let revealed = band.find_property("revealed").is_none() || band.property::<bool>("revealed");
    if !band.is_mapped() || !revealed {
        return None;
    }
    let mut said = texts(&band);
    if band.find_property("title").is_some() {
        said.push(band.property::<String>("title"));
    }
    Some(said.join(" "))
}

/// Waits for the feedback band to hold `reason`.
pub(crate) fn wait_for_feedback(window: &gtk4::ApplicationWindow, reason: &str) -> bool {
    support::wait_until_within(Duration::from_secs(3), || {
        feedback(window).is_some_and(|said| said.contains(reason))
    })
}

/// Types `text` into `field` and confirms it: an entry of the page tells the state its text when
/// the reader confirms it, so the reader presses Enter after typing.
pub(crate) fn type_into(field: &gtk4::Editable, text: &str) {
    field.set_text(text);
    if let Some(entry) = field.downcast_ref::<gtk4::Entry>() {
        entry.emit_activate();
    } else {
        field.emit_by_name::<()>("entry-activated", &[]);
    }
    settle();
}

/// The field of the editor the peers name `name`: `rules.editor.app` or `rules.editor.title`.
fn editor_field(form: &gtk4::Widget, name: &str) -> gtk4::Editable {
    support::find_named(form, name)
        .and_then(|widget| widget.downcast::<gtk4::Editable>().ok())
        .unwrap_or_else(|| panic!("the editor has no field {name:?}"))
}

/// Edits the title of the rule that reads `sentence` to `title`: Edit on its row, the title field
/// of the editor, Save.
fn edit_title(window: &gtk4::ApplicationWindow, page: &gtk4::Widget, sentence: &str, title: &str) {
    rule_row_button(page, sentence, &en("ui-rules-edit")).emit_clicked();
    settle();
    assert!(
        support::wait_until(|| editor_anywhere(window).is_some()),
        "the editor of {sentence:?} opens"
    );
    let form = editor_anywhere(window).expect("the editor is shown");
    type_into(&editor_field(&form, "rules.editor.title"), title);
    button_of(&form, &en("ui-rule-editor-save")).emit_clicked();
    settle();
}
