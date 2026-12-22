// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD of Win32: `create_hud` paints the card of the announcement on the layered window,
//! names it by the root's line, and puts it above the others only because the core says so.
//! Needs a Windows desktop; off Windows this file is empty.
use std::sync::Arc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, texts};
use tessera_ui::stacking::Stacking;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, GetWindowTextW, IsWindowVisible, WS_EX_TOPMOST,
};

fn read(window: HWND, get: unsafe fn(HWND, &mut [u16]) -> i32) -> String {
    let mut text = [0u16; 512];
    // SAFETY: `window` is a live window of this thread; `text` is a writable buffer.
    let len = unsafe { get(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(len).unwrap_or_default()])
}

fn is_topmost(window: HWND) -> bool {
    // SAFETY: `window` is a live window.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    style & WS_EX_TOPMOST.0 != 0
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn create_hud_paints_the_card_and_stacks_it_as_the_core_says() {
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(&en),
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    let notice = HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &en);
    let tree = Hud::tree(&notice);
    hud.place_within(crate::common::work_area::primary_work_area());
    hud.show(&tree);
    assert!(adapter.take_failures().is_empty(), "the card was shown");

    let window = crate::hud_area::find_hud();
    // SAFETY: `window` is a live window.
    let visible = unsafe { IsWindowVisible(window) }.as_bool();
    assert!(visible, "the card is shown");
    assert_eq!(
        is_topmost(window),
        Surface::Hud.stacking() == Stacking::Above,
        "the HUD is topmost exactly when the core says it is above"
    );

    // The root of the tree names the window: the line a screen reader speaks.
    let summary = texts(&tree, &en).next().expect("the root has a line").1;
    assert_eq!(read(window, GetWindowTextW), summary);

    hud.destroy();
    assert!(
        crate::hud_area::wait_for_hud(false).is_none(),
        "destroy takes the window away"
    );
}
