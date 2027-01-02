// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn swap_offer_accept_unconfirmed_frames_restore_previous_arrangement() {
    let mut fx = start("tall", &TALL);
    let clock = fx.manual_clock();
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    // The windows return to their old frames, so the swap never shows on the desktop.
    *fx.shared.windows_go_back.lock().unwrap() = true;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    clock.advance(tessera_control::CONFIRM_DEADLINE + std::time::Duration::from_secs(1));
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
    // From here on a request moves its window for good, so an order left from the swap would show.
    *fx.shared.windows_go_back.lock().unwrap() = false;
    for _ in 0..3 {
        clock.advance(tessera_core::conciliation::REARM_FLOOR);
        settle(&mut fx);
    }
    assert_eq!(frames(&fx), before);
}
