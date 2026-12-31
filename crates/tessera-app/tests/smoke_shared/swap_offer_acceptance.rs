// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks of the shared swap scenario for the desktops that can take a fixture window away and
//! switch Reduce Motion. The including module names the scenario `swap_offer`.

use std::time::{Duration, Instant};

use super::swap_offer::{Desktop, focus_fourth, hud_card};

/// An offer whose windows changed while its button still stood is refused: the press moves
/// nothing. `disturb` takes one fixture window away; the press comes within the action
/// lifetime, so this is not the expiry refusal.
pub fn stale<D: Desktop>(desktop: &mut D, lifetime: Duration, disturb: impl FnOnce(&mut D)) {
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    let shown = Instant::now();
    // GNOME shows the buttons of a notice in its opened tray, which the capture opens.
    desktop.capture("stale");
    let apply = "Use this layout and swap";
    assert!(desktop.button_visible(apply), "no offer to go stale");
    let windows = desktop.frames().len();
    disturb(desktop);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut after = desktop.frames();
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let next = desktop.frames();
        if next.len() + 1 == windows && next == after {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the frames never settled: {next:?}"
        );
        after = next;
    }
    assert!(
        desktop.button_visible(apply),
        "the button left before it could be pressed"
    );
    desktop.press_button(apply);
    assert!(
        shown.elapsed() < lifetime,
        "the press came after the offer expired"
    );
    let watched = Instant::now() + Duration::from_secs(3);
    while Instant::now() < watched {
        assert_eq!(desktop.frames(), after, "a stale offer moved a window");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The HUD read twice within its first pass: the pictures move, and stand still under Reduce
/// Motion. `pixels` reads the HUD window alone.
pub fn hud_motion<D: Desktop>(
    desktop: &mut D,
    pid: u32,
    reduced: bool,
    mut pixels: impl FnMut() -> Vec<u8>,
) {
    let before = desktop.frames();
    focus_fourth(desktop);
    desktop.press_shortcut("swap-main");
    hud_card(pid, "This swap does not fit here", None);
    // Past the entrance of the card, well inside the two passes.
    std::thread::sleep(Duration::from_millis(600));
    let first = pixels();
    std::thread::sleep(Duration::from_millis(700));
    let second = pixels();
    assert_eq!(
        first == second,
        reduced,
        "Reduce Motion is {reduced}, the pictures stood still: {}",
        first == second
    );
    assert_eq!(desktop.frames(), before, "the offer moved a window");
}
