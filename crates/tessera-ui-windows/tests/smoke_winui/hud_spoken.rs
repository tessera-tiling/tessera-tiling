// SPDX-License-Identifier: GPL-3.0-or-later
//! A screen reader hears the card of a layout once for each change of the layout.

use std::sync::Arc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, spoken_text};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_test_support::conformance::NoticeEvents;
use tessera_ui_windows::Win32RuntimeAdapter;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn each_change_of_the_layout_is_said_once() {
    let _live = crate::common::uia::live_window();
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.place_within(crate::common::work_area::primary_work_area());
    let mut events = NoticeEvents::listen();
    // The first layout comes back: its card is news again.
    for layout in [LayoutId::Tall, LayoutId::Column, LayoutId::Tall] {
        let card = Hud::tree(&HudNotice::layout_card(layout, None, None, &en));
        hud.show(&card);
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the card was shown: {failures:?}");
        events.wait_for_announcement(Some(&spoken_text(&card, &en)));
    }
    hud.destroy();
}
