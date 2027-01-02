// SPDX-License-Identifier: GPL-3.0-or-later
//! Alt and an arrow held down: every repeat moves the row that the first press moved, also while
//! the keyboard is on its way back to that row.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_core::rules::{RuleDestination, StableMonitor};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, layout_label,
    navigation::preferences_page_action,
};
use tessera_ui::{ActionBus, PreferencesHost, SectionId};
use tessera_ui_test_support::conformance::rapid_moves::{self, LAYOUTS, RULES};
use tessera_ui_windows::WinUiRuntimeAdapter;
use tessera_ui_windows::preferences::window::ORDER_KEYS_UNDER_WAY;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_MENU};

use super::rapid_moves::{cycle_row, focus};
use crate::common::{keys::hold, uia};

const WAIT: Duration = Duration::from_secs(6);
/// The time between two repeats, in milliseconds. A keyboard of Windows repeats every 33 ms at its
/// fastest; the others meet the window at other steps of a move.
const REPEATS: [u64; 6] = [0, 5, 15, 33, 60, 120];
/// One move less than there are rows.
const PRESSES: usize = 3;

/// Four layouts, and four rules that name a monitor: the only area rules that work on Windows.
fn four_rows() -> PreferencesModel {
    let mut model = rapid_moves::model();
    model.layouts.active_cycle.push(LayoutId::Grid);
    let mut rule = model.workspace_assignment_rows[0].clone();
    rule.id = "org.example.Delta".into();
    model.workspace_assignment_rows.push(rule);
    model.general.workspace_assignments_unsupported = Some("no workspaces".to_owned());
    let monitor = StableMonitor::new("screen", "Screen").expect("a monitor has a key");
    for rule in &mut model.workspace_assignment_rows {
        rule.destination = RuleDestination::current_on(monitor.clone());
    }
    model
}

/// The first row goes one place down with each press.
fn expected(section: SectionId) -> Vec<PreferencesChange> {
    let mut model = four_rows();
    (0..PRESSES)
        .map(|index| {
            if section == SectionId::Rules {
                return PreferencesChange::MoveWorkspaceAssignment {
                    index,
                    to: index + 1,
                };
            }
            model.layouts.active_cycle.swap(index, index + 1);
            PreferencesChange::SetLayoutCycle(model.layouts.active_cycle.clone())
        })
        .collect()
}

/// Holds the keys on the first row, with a repeat after each `every`. The error says what went
/// wrong.
fn first_row_goes_to_the_end(section: SectionId, every: Duration) -> Result<(), String> {
    let words = Localizer::with_locale("en");
    let layout = layout_label(LAYOUTS[0], &words);
    let edit = words.text_with_pairs("ui-rules-edit-for", &[("app", RULES[0].to_owned())]);
    let held = Rc::new(RefCell::new(four_rows()));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let (read, sink) = (Rc::clone(&held), Rc::clone(&sent));
    let adapter = WinUiRuntimeAdapter::new();
    adapter.configure_preferences(
        four_rows(),
        Rc::new(move || read.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            rapid_moves::advance(&mut held.borrow_mut(), &change);
            sink.borrow_mut().push(change);
            Ok(())
        }),
    );
    adapter.activate_action(&preferences_page_action(section));
    let window = uia::wait_until(WAIT, uia::process_window).ok_or("no Preferences window")?;
    if !uia::bring_to_foreground(window) {
        return Err("the window is not in front".to_owned());
    }
    uia::wait_until(WAIT, || {
        if section == SectionId::Rules {
            return focus(window, &edit).then_some(());
        }
        uia::with_uia(window, |automation, root| {
            // SAFETY: the row belongs to the live window of this test.
            unsafe { cycle_row(automation, root, &layout)?.SetFocus() }
        })
    })
    .ok_or("the first row does not take the focus")?;

    let pressed = hold(window, VK_MENU, VK_DOWN, PRESSES, every);
    if pressed != PRESSES {
        return Err(format!("the window left the front after {pressed} keys"));
    }
    let _ = uia::wait_until(WAIT, || (sent.borrow().len() >= PRESSES).then_some(()));
    // A move too many comes after the last one that is wanted.
    uia::pump_for(Duration::from_millis(500));
    if *sent.borrow() != expected(section) {
        return Err(format!(
            "not the moves of the first row: {:?}",
            sent.borrow()
        ));
    }
    uia::wait_until(WAIT, || {
        uia::with_uia(window, |automation, root| {
            let row = if section == SectionId::Rules {
                uia::named_element(automation, root, &edit)?
            } else {
                cycle_row(automation, root, &layout)?
            };
            // SAFETY: a plain read of a live element.
            unsafe { row.CurrentHasKeyboardFocus() }
        })
        .filter(|held| held.as_bool())
    })
    .ok_or("the moved row does not have the keyboard")?;
    Ok(())
}

#[test]
#[ignore = "requires a live WinUI desktop"]
fn held_order_keys_move_the_same_row_to_the_end() {
    let _live = uia::live_window();
    let mut failed = Vec::new();
    for section in [SectionId::Layouts, SectionId::Rules] {
        let before = ORDER_KEYS_UNDER_WAY.load(Ordering::SeqCst);
        for every in REPEATS {
            if let Err(fault) = first_row_goes_to_the_end(section, Duration::from_millis(every)) {
                failed.push(format!("{section:?}, a repeat every {every} ms: {fault}"));
            }
        }
        // Without such a repeat, a pass says nothing about the time before the keyboard is back.
        eprintln!(
            "HELD KEYS {section:?}: {} of {} repeats met the gap",
            ORDER_KEYS_UNDER_WAY.load(Ordering::SeqCst) - before,
            REPEATS.len() * (PRESSES - 1)
        );
    }
    assert!(failed.is_empty(), "{failed:#?}");
}
