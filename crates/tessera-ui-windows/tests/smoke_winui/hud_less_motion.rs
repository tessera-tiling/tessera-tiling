// SPDX-License-Identifier: GPL-3.0-or-later
//! With less motion the card that compares two layouts shows its last picture at once, also when
//! the setting of Windows changes while the card is up. The pictures of the preferences are in
//! `artwork_playback`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudPictureSource};
use tessera_ui::preview::artwork::PASS_MS;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{AppLifecycle, HudHost, HudSurface};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

use crate::artwork_playback::MotionSetting;
use crate::common::uia::{live_window, pump_for, wait_until};
use crate::hud_area::{find_hud, hud_windows};

/// The animation plays its pass twice and only then keeps the last picture.
const PASS: Duration = Duration::from_millis(PASS_MS as u64);

struct Card {
    adapter: Win32RuntimeAdapter,
    hud: Option<Box<dyn HudSurface>>,
}

impl Card {
    /// Shows the two layouts in a new window.
    fn show(&mut self) {
        self.close();
        let hud = self.adapter.create_hud(
            Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        hud.place_within(crate::common::work_area::primary_work_area());
        let mut notice = HudNotice::told(Level::Info, "Two layouts");
        notice.comparison = Some((
            HudPictureSource::BuiltIn(LayoutId::Tall),
            HudPictureSource::BuiltIn(LayoutId::Wide),
        ));
        hud.show(&Hud::tree(&notice));
        self.hud = Some(hud);
        find_hud();
        let failures = self.adapter.take_failures();
        assert!(failures.is_empty(), "the card was shown: {failures:?}");
    }

    fn close(&mut self) {
        if let Some(hud) = self.hud.take() {
            hud.destroy();
            wait_until(Duration::from_secs(20), || {
                hud_windows().is_empty().then_some(())
            })
            .expect("the old card is gone");
        }
    }
}

/// The pixels of the open card on the screen.
fn pixels() -> Vec<u8> {
    let window = find_hud();
    let mut at = RECT::default();
    // SAFETY: the card window is live and `at` is writable.
    unsafe { GetWindowRect(window, &raw mut at) }.expect("the card has a place");
    crate::artwork_conformance::screen(at)
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn with_less_motion_the_card_shows_its_last_picture_at_once() {
    let _live = live_window();
    let mut card = Card {
        adapter: Win32RuntimeAdapter::new(),
        hud: None,
    };
    let _less = MotionSetting::set(false);
    card.show();
    // Longer than the animation: what the card ends with, whether it moved or not.
    pump_for(PASS * 2 + Duration::from_secs(1));
    let last = pixels();
    let is_last = || (pixels() == last).then_some(());

    card.show();
    wait_until(PASS / 2, is_last).expect("a new card has its last picture before a pass could end");
    pump_for(PASS / 4);
    assert!(is_last().is_some(), "the picture of the new card stays");

    let _motion = MotionSetting::set(true);
    let shown = Instant::now();
    card.show();
    pump_for(PASS / 4);
    assert!(
        is_last().is_none(),
        "the picture moves while Windows allows it"
    );
    let _less_again = MotionSetting::set(false);
    wait_until(PASS, is_last).expect("the open card stops at its last picture");
    pump_for(PASS / 4);
    assert!(is_last().is_some(), "the picture of the open card stays");
    assert!(
        shown.elapsed() < PASS * 2,
        "the animation could have ended by itself"
    );
    card.close();
}
