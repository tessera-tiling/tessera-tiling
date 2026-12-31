// SPDX-License-Identifier: GPL-3.0-or-later
//! Alt and an arrow held down: every repeat moves the row that the first press moved, also while
//! the keyboard is on its way back to that row.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, layout_label,
    navigation::preferences_page_action,
};
use tessera_ui::{ActionBus, PreferencesHost, SectionId};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::rapid_moves::{self, LAYOUTS, RULES};
use tessera_ui_windows::WinUiRuntimeAdapter;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_MENU};

use super::rapid_moves::{cycle_row, focus};
use crate::common::{keys::hold, uia};

const WAIT: Duration = Duration::from_secs(6);
/// The time between two repeats, in milliseconds. A keyboard of Windows repeats every 33 ms at its
/// fastest; the others meet the window at other steps of a move.
const REPEATS: [u64; 6] = [0, 5, 15, 33, 60, 120];
/// One move less than there are rows.
const PRESSES: usize = 3;

fn four_rows() -> PreferencesModel {
    let mut model = rapid_moves::model();
    model.layouts.active_cycle.push(LayoutId::Grid);
    let mut rule = model.workspace_assignment_rows[0].clone();
    rule.id = "org.example.Delta".into();
    model.workspace_assignment_rows.push(rule);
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

#[test]
#[ignore = "requires a live WinUI desktop"]
fn held_order_keys_move_the_same_row_to_the_end() {
    let _live = uia::live_window();
    let words = Localizer::with_locale("en");
    let layout = layout_label(LAYOUTS[0], &words);
    let edit = words.text_with_pairs("ui-rules-edit-for", &[("app", RULES[0].to_owned())]);
    for section in [SectionId::Layouts, SectionId::Rules] {
        for every in REPEATS {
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
            let window = uia::wait_until(WAIT, uia::process_window).expect("Preferences window");
            assert!(uia::bring_to_foreground(window));
            let focused = uia::wait_until(WAIT, || {
                if section == SectionId::Rules {
                    return focus(window, &edit).then_some(());
                }
                uia::with_uia(window, |automation, root| {
                    // SAFETY: the row belongs to the live window of this test.
                    unsafe { cycle_row(automation, root, &layout)?.SetFocus() }
                })
            });
            assert!(
                focused.is_some(),
                "{section:?}: the first row takes the focus"
            );

            let pressed = hold(
                window,
                VK_MENU,
                VK_DOWN,
                PRESSES,
                Duration::from_millis(every),
            );
            assert_eq!(pressed, PRESSES, "the window stays in front");
            let _ = uia::wait_until(WAIT, || (sent.borrow().len() >= PRESSES).then_some(()));
            // A move too many comes after the last one that is wanted.
            uia::pump_for(Duration::from_millis(500));
            assert_eq!(
                *sent.borrow(),
                expected(section),
                "{section:?}, a repeat every {every} ms"
            );
            let kept = uia::wait_until(WAIT, || {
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
            });
            assert!(
                kept.is_some(),
                "{section:?}, a repeat every {every} ms: the moved row has the keyboard"
            );
            drop(adapter);
        }
    }
}
