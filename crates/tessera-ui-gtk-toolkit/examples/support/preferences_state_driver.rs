// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK mechanics the capture previews share: which state of the core table a run asks for
//! and how the steps of a state drive the real widgets.
//!
//! Example-only, included by the `tessera-ui-gtk` and `tessera-ui-adwaita` previews through
//! `#[path]`: a state is data of `tessera_ui::preferences::capture`, and each preview keeps its
//! own provider setup, model fixture and output (window ids in the GTK preview, a PNG in the
//! libadwaita one). A sheet that a state opens is found here, so no preview photographs the
//! window in place of the sheet.

#![allow(dead_code)]

use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::preferences::capture::{self, Needle, STATES, State, Step, Text};

// The accessible name has no public getter; the helper reads it through GTK's test API.
use tessera_ui_linux_test_support::gtk::accessible;

/// A preview step that found no control, or none of the right kind.
/// The error-type home of the shared preview harness: previews use this
/// through the driver and define no local duplicate.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct StepError(String);

impl From<String> for StepError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

pub fn settle_rounds(rounds: usize, pause: Duration) {
    let context = gtk4::glib::MainContext::default();
    let drain = || {
        while context.pending() {
            context.iteration(false);
        }
    };
    for _ in 0..rounds {
        drain();
        std::thread::sleep(pause);
    }
    // What the pause let come due (an `AdwDialog` maps on the frame after it is presented) is
    // drawn before the next step looks for its control.
    drain();
}

/// Scrolls the open page of `window` to its bottom, then opens the section `page` through its
/// sidebar row, as a click does.
pub fn switch_page(window: &gtk4::Widget, page: &str) {
    let range = |scrolled: &gtk4::ScrolledWindow| {
        let adjustment = scrolled.vadjustment();
        adjustment.upper() - adjustment.page_size()
    };
    // The open page is the mapped scrolled window with the most to scroll.
    if let Some(scrolled) = descendants(window)
        .into_iter()
        .filter(|widget| widget.is_mapped())
        .filter_map(|widget| widget.downcast::<gtk4::ScrolledWindow>().ok())
        .max_by(|a, b| range(a).total_cmp(&range(b)))
    {
        scrolled.vadjustment().set_value(range(&scrolled));
        settle_rounds(10, Duration::from_millis(20));
    }
    let row = descendants(window)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::ListBoxRow>().ok())
        .find(|row| row.widget_name() == page)
        .unwrap_or_else(|| panic!("the sidebar has a {page} row"));
    row.activate();
    settle_rounds(20, Duration::from_millis(25));
}

/// Put the actual native button in the GTK CSS state before the paint probe snapshots it.
pub fn prepare_interaction(root: &gtk4::Widget, localizer: &Localizer, interaction: &str) {
    let flags = match interaction {
        "hover" => gtk4::StateFlags::PRELIGHT,
        "pressed" => gtk4::StateFlags::PRELIGHT | gtk4::StateFlags::ACTIVE,
        _ => panic!("unknown paint interaction {interaction}"),
    };
    let needle = Text::Id("ui-rules-new").needle(localizer);
    let button = nth::<gtk4::Button>("new rule button", root, &needle, 0, false)
        .expect("the interaction probe has a mapped button");
    button.set_state_flags(flags, false);
    settle_rounds(10, Duration::from_millis(30));
}

/// The widgets under `root`, `root` first.
pub fn descendants(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = vec![root.clone()];
    let mut child = root.first_child();
    while let Some(widget) = child {
        found.extend(descendants(&widget));
        child = widget.next_sibling();
    }
    found
}

/// Whether `widget` is one of the libadwaita rows that name themselves by their title: the
/// realizer makes the row the control (a switch row, a combo row, a number row, a field row),
/// so the widget inside it is the row's inner part and carries no name of its own.
fn is_titled_row(widget: &gtk4::Widget) -> bool {
    [
        "AdwEntryRow",
        "AdwPasswordEntryRow",
        "AdwSpinRow",
        "AdwComboRow",
        "AdwSwitchRow",
    ]
    .iter()
    .any(|name| gtk4::glib::Type::from_name(*name).is_some_and(|ty| widget.type_().is_a(ty)))
}

/// The title of a titled row: the name a reader hears for the row.
fn row_title(widget: &gtk4::Widget) -> Option<String> {
    widget
        .find_property("title")
        .map(|_| widget.property::<String>("title"))
}

/// Whether `widget` is a control whose active state a `Flip` step toggles: a switch, a check
/// button, or a titled row that carries an `active` property (libadwaita's `AdwSwitchRow`).
fn is_active_control(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Switch>()
        || widget.is::<gtk4::CheckButton>()
        || (is_titled_row(widget) && widget.find_property("active").is_some())
}

/// The texts that name `widget` for a reader: its tooltip, its own caption or placeholder,
/// the caption of its button, and the titles whose mnemonic it is.
fn names(widget: &gtk4::Widget, titles: &[gtk4::Label]) -> Vec<String> {
    let mut names: Vec<String> = widget.tooltip_text().map(Into::into).into_iter().collect();
    names.extend(accessible::accessible_property_text(
        widget,
        gtk4::AccessibleProperty::Label,
    ));
    if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
        names.extend(button.label().map(Into::into));
    }
    if let Some(toggle) = widget.downcast_ref::<gtk4::ToggleButton>() {
        names.extend(toggle.label().map(Into::into));
    }
    if let Some(check) = widget.downcast_ref::<gtk4::CheckButton>() {
        names.extend(check.label().map(Into::into));
    }
    if is_titled_row(widget) {
        names.extend(row_title(widget).filter(|title| !title.is_empty()));
    }
    if widget.find_property("placeholder-text").is_some() {
        names.extend(widget.property::<Option<String>>("placeholder-text"));
    }
    // A button that holds a box of labels (a link, a fold header, a card).
    if widget.is::<gtk4::Button>() {
        names.extend(
            descendants(widget)
                .into_iter()
                .filter_map(|inner| inner.downcast::<gtk4::Label>().ok())
                .map(|label| label.text().to_string())
                .filter(|text| !text.is_empty()),
        )
    }
    names.extend(
        titles
            .iter()
            .filter(|label| label.mnemonic_widget().as_ref() == Some(widget))
            .map(|label| label.text().to_string()),
    );
    names
}

/// The visible widgets of `root` of type `T` that `needle` names, in tree order.
fn named<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, needle: &Needle, loose: bool) -> Vec<T> {
    let all = descendants(root);
    let titles: Vec<gtk4::Label> = all
        .iter()
        .filter_map(|widget| widget.clone().downcast::<gtk4::Label>().ok())
        .collect();
    all.into_iter()
        .filter(|widget| widget.is_mapped())
        .filter_map(|widget| widget.downcast::<T>().ok())
        .filter(|widget| {
            names(widget.upcast_ref(), &titles)
                .iter()
                .any(|name| needle.matches(name, loose))
        })
        .collect()
}

fn nth<T: IsA<gtk4::Widget>>(
    what: &str,
    root: &gtk4::Widget,
    needle: &Needle,
    nth: usize,
    loose: bool,
) -> Result<T, StepError> {
    named::<T>(root, needle, loose)
        .into_iter()
        .nth(nth)
        .ok_or_else(|| StepError(format!("{what} {needle:?} #{nth} not found")))
}

/// The sheet the window opened: a visible toplevel that is not the window (an editor sheet,
/// a confirmation).
pub fn open_sheet(main: &gtk4::Window) -> Option<gtk4::Window> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
        .find(|dialog| dialog != main && dialog.is_visible())
}

/// A plain GTK sheet can be rendered inside the Preferences window.
pub fn has_mapped_sheet_layer(main: &gtk4::Window) -> bool {
    descendants(main.upcast_ref()).into_iter().any(|widget| {
        widget.widget_name() == tessera_ui_gtk_toolkit::preferences::widgets::SHEET_LAYER_NAME
            && widget.is_mapped()
    })
}

/// Does one step in the window, or in the sheet while one is open, as a pointer or keys would.
fn apply(window: &gtk4::Window, localizer: &Localizer, step: Step) -> Result<(), StepError> {
    let sheet = open_sheet(window);
    let root: gtk4::Widget = sheet.as_ref().unwrap_or(window).clone().upcast();
    match step {
        Step::Press(text, at) => {
            let needle = text.needle(localizer);
            let find = |loose| {
                // A card, a button, a chip, a fold header: whatever a click activates.
                let mut found = named::<gtk4::Widget>(&root, &needle, loose);
                found.retain(|widget| {
                    widget.is::<gtk4::Button>()
                        || widget.is::<gtk4::CheckButton>()
                        || widget.is::<gtk4::ListBoxRow>()
                });
                found.into_iter().nth(at)
            };
            let widget = find(false).or_else(|| find(true)).ok_or_else(|| {
                let seen: Vec<_> = descendants(&root)
                    .iter()
                    .filter(|widget| widget.is::<gtk4::Button>() && widget.is_mapped())
                    .map(|widget| names(widget, &[]))
                    .collect();
                format!(
                    "press {needle:?} #{at} not found in {} among {seen:?}",
                    if sheet.is_some() {
                        "the sheet"
                    } else {
                        "the window"
                    }
                )
            })?;
            widget.activate();
            Ok(())
        }
        Step::Keyboard(text, at) => {
            let needle = text.needle(localizer);
            let mut found = named::<gtk4::Widget>(&root, &needle, false);
            found.retain(|widget| widget.is::<gtk4::Button>());
            let widget = found
                .into_iter()
                .nth(at)
                .ok_or_else(|| format!("keyboard {needle:?} #{at} not found"))?;
            // The ring is up only when the window shows focus and the widget holds it before
            // the activation; the shot of the state must catch the ring.
            window.set_focus_visible(true);
            widget.grab_focus();
            widget.activate();
            Ok(())
        }
        Step::Flip(text, at) => {
            let needle = text.needle(localizer);
            let mut found = named::<gtk4::Widget>(&root, &needle, false);
            found.retain(is_active_control);
            let widget = found
                .into_iter()
                .nth(at)
                .ok_or_else(|| format!("switch {needle:?} #{at} not found"))?;
            if let Some(switch) = widget.downcast_ref::<gtk4::Switch>() {
                switch.set_active(!switch.is_active());
            } else if let Some(check) = widget.downcast_ref::<gtk4::CheckButton>() {
                check.set_active(!check.is_active());
            } else if widget.find_property("active").is_some() {
                // A titled row (libadwaita's `AdwSwitchRow`): the row is the control.
                let active = widget.property::<bool>("active");
                widget.set_property("active", !active);
            }
            Ok(())
        }
        Step::Choose(text, index) => {
            let needle = text.needle(localizer);
            let by_name = named::<gtk4::DropDown>(&root, &needle, false)
                .into_iter()
                .next();
            let dropdown = by_name
                .or_else(|| {
                    descendants(&root)
                        .into_iter()
                        .filter(|widget| widget.is_mapped())
                        .filter_map(|widget| widget.downcast::<gtk4::DropDown>().ok())
                        .find(|dropdown| {
                            item_texts(dropdown)
                                .iter()
                                .any(|item| needle.matches(item, false))
                        })
                })
                .ok_or_else(|| format!("popup {needle:?} not found"))?;
            let items = item_texts(&dropdown);
            // An unset drop-down lists the entry that names it before its options.
            let skip = usize::from(dropdown.has_css_class("tessera-choice-unset"));
            let index = u32::try_from(index).map_err(|error| error.to_string())?;
            let at = usize::try_from(index).map_err(|error| error.to_string())? + skip;
            if at >= items.len() {
                return Err(format!("popup {needle:?} has no item #{index}: {items:?}").into());
            }
            dropdown.set_selected(u32::try_from(at).map_err(|error| error.to_string())?);
            Ok(())
        }
        Step::Segment(text) => {
            let needle = text.needle(localizer);
            if let Some(chip) = named::<gtk4::ToggleButton>(&root, &needle, true)
                .into_iter()
                .next()
            {
                // A click, not a state write: the chip tells the core through `clicked`.
                if !chip.is_active() {
                    chip.emit_clicked();
                }
                return Ok(());
            }
            let dropdown = descendants(&root)
                .into_iter()
                .filter(|widget| widget.is_mapped())
                .filter_map(|widget| widget.downcast::<gtk4::DropDown>().ok())
                .find(|dropdown| {
                    item_texts(dropdown)
                        .iter()
                        .any(|item| needle.matches(item, true))
                })
                .ok_or_else(|| format!("segment {needle:?} not found"))?;
            let at = item_texts(&dropdown)
                .iter()
                .position(|item| needle.matches(item, true))
                .ok_or_else(|| StepError("item vanished".to_owned()))?;
            dropdown.set_selected(u32::try_from(at).map_err(|error| error.to_string())?);
            Ok(())
        }
        Step::Type(text, typed) => {
            let needle = text.needle(localizer);
            let field = nth::<gtk4::Widget>("field", &root, &needle, 0, true)
                .map_err(|error| error.to_string())
                .and_then(|widget| {
                    widget
                        .dynamic_cast::<gtk4::Editable>()
                        .map_err(|_| format!("{needle:?} is no text field"))
                });
            let field = field.or_else(|_| {
                descendants(&root)
                    .into_iter()
                    .filter(|widget| widget.is_mapped())
                    .filter_map(|widget| widget.dynamic_cast::<gtk4::Editable>().ok())
                    .find(|editable| {
                        let widget = editable.upcast_ref::<gtk4::Widget>();
                        names(widget, &[])
                            .iter()
                            .any(|name| needle.matches(name, true))
                    })
                    .ok_or_else(|| {
                        let seen: Vec<_> = descendants(&root)
                            .iter()
                            .filter(|widget| widget.is::<gtk4::Editable>() && widget.is_mapped())
                            .map(|widget| names(widget, &[]))
                            .collect();
                        format!("field {needle:?} not found among {seen:?}")
                    })
            })?;
            field.set_text(typed);
            field.upcast_ref::<gtk4::Widget>().activate();
            Ok(())
        }
        Step::Wait(_) => Ok(()),
    }
}

/// The items of a pop-up, as it lists them.
fn item_texts(dropdown: &gtk4::DropDown) -> Vec<String> {
    let Some(model) = dropdown.model() else {
        return Vec::new();
    };
    (0..model.n_items())
        .filter_map(|at| model.item(at))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|item| item.string().to_string())
        .collect()
}

/// Runs the steps of `state`, half a second apart, and ends the run on the first that finds
/// no control: the state was not reached, so there is no picture to take for it.
pub fn reach(window: &gtk4::Window, localizer: &Localizer, state: &State) {
    for step in state.steps {
        if let Err(error) = apply(window, localizer, *step) {
            eprintln!("state step failed: {error}");
            std::process::exit(1);
        }
        let wait = match step {
            Step::Wait(ms) => *ms,
            _ => 500,
        };
        settle_rounds(1, Duration::from_millis(wait));
    }
    settle_rounds(7, Duration::from_millis(100));
}

/// Shows the keyboard focus ring on a named button without activating it.
pub fn focus_button(
    window: &gtk4::Window,
    root: &gtk4::Widget,
    label: &str,
) -> Result<(), StepError> {
    let all = descendants(root);
    let titles: Vec<gtk4::Label> = all
        .iter()
        .filter_map(|widget| widget.clone().downcast().ok())
        .collect();
    let control = all
        .into_iter()
        .filter(|widget| widget.is_mapped() && widget.is_focusable())
        .filter(|widget| widget.is::<gtk4::Button>() || widget.is::<gtk4::ListBoxRow>())
        .find(|widget| {
            names(widget, &titles)
                .iter()
                .any(|name| name.contains(label))
        })
        .ok_or_else(|| format!("focus control {label:?} not found"))?;
    window.set_focus_visible(true);
    if !control.grab_focus() {
        return Err(format!("focus control {label:?} refused focus").into());
    }
    settle_rounds(7, Duration::from_millis(25));
    Ok(())
}

/// The state the run asked for; `list` prints the names this platform reaches.
pub fn state_of_env() -> Option<&'static State> {
    let name = std::env::var("TESSERA_PREVIEW_STATE").ok()?;
    let terms = tessera_ui::session_terms(Some(Platform::Linux));
    let here = |state: &State| state.reachable_with(&terms);
    capture::find(&name)
        .filter(|state| here(state))
        .or_else(|| {
            for state in STATES.iter().filter(|state| here(state)) {
                println!("{}", state.name);
            }
            std::process::exit(if name == "list" { 0 } else { 2 });
        })
}

#[cfg(test)]
mod focus_tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn focus_button_focuses_without_activating() {
        gtk4::init().expect("GTK initializes in the private X11 session");
        let window = gtk4::Window::new();
        let button = gtk4::Button::with_label("Add layout…");
        let activations = Rc::new(Cell::new(0));
        let counted = Rc::clone(&activations);
        let _handler = button.connect_clicked(move |_| counted.set(counted.get() + 1));
        window.set_child(Some(&button));
        window.present();
        settle_rounds(10, Duration::from_millis(25));

        focus_button(&window, window.upcast_ref(), "Add layout").expect("the named button focuses");

        assert!(button.is_focus());
        assert!(window.property::<bool>("focus-visible"));
        assert_eq!(activations.get(), 0);
        window.close();
    }
    #[test]
    fn focus_list_row_uses_its_accessible_name() {
        gtk4::init().expect("GTK initializes in the private X11 session");
        let window = gtk4::Window::new();
        let list = gtk4::ListBox::new();
        let row = gtk4::ListBoxRow::new();
        row.update_property(&[gtk4::accessible::Property::Label(
            "Position 1: Main on left",
        )]);
        row.set_child(Some(&gtk4::Label::new(Some("Main on left"))));
        list.append(&row);
        window.set_child(Some(&list));
        window.present();
        settle_rounds(10, Duration::from_millis(25));
        focus_button(&window, window.upcast_ref(), "Position 1").expect("the named row focuses");
        assert!(row.is_focus());
        assert!(window.property::<bool>("focus-visible"));
        window.close();
    }
}
