// SPDX-License-Identifier: GPL-3.0-or-later
//! The second-monitor state drives the monitor tab of the second monitor (the reference picks
//! the monitor with its tab), not a card of the board.

use tessera_ui::preferences::capture::{Step, Text, find};

#[test]
fn the_second_monitor_state_presses_the_second_monitor_tab() {
    let state = find("areas-segundo-monitor").expect("the state is declared");
    let Some(Step::Press(Text::Named(id, _), at)) = state.steps.first() else {
        panic!("the first step presses a named control");
    };
    assert_eq!(*id, "ui-areas-filter-for");
    assert_eq!(*at, 1);
}
