// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card of Win32 obeys the core: the card sits where `centered_origin` puts it on the
//! work area, and a long announcement wraps at the room `fit_card` leaves the text instead of
//! growing past the screen. The screen is the root's (`hud_screen`): the test hands the primary
//! monitor's work area over with `place_within`, and `hud::paint` converts it. Needs a Windows
//! desktop; off Windows this file is empty.
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tessera_ui::toolkit::component::Level;

use tessera_core::geometry::{Point, Rect};
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudMessage, HudNotice, centered_origin, spoken_text};
use tessera_ui::preview::artwork::{Artwork, Playback};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_platform_windows::util::{scale_dpi, to_logical};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, WS_EX_NOACTIVATE,
};

/// One HUD window exists at a time: `FindWindowW` must find the card of the running test.
static DESKTOP: Mutex<()> = Mutex::new(());

/// A card on the desktop, in device pixels.
struct Shown {
    card: Rect,
    work: Rect,
    dpi: u32,
}

impl Shown {
    fn device(&self, logical: u32) -> i32 {
        scale_dpi(logical, self.dpi)
    }

    fn logical(&self, device: u32) -> u32 {
        to_logical(device, self.dpi)
    }
}

fn area(rect: RECT) -> Rect {
    Rect::new(
        rect.left,
        rect.top,
        u32::try_from(rect.right - rect.left).expect("a positive width"),
        u32::try_from(rect.bottom - rect.top).expect("a positive height"),
    )
    .expect("a non-empty rect")
}

/// Shows `notice`, reads where its card landed and takes the window away.
fn shown(notice: &HudNotice) -> Shown {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(crate::hud_area::HUD_DURATION, en, DrawnValues::DEFAULT);
    hud.place_within(crate::common::work_area::primary_work_area());
    hud.show(&Hud::tree(notice));
    let failures = adapter.take_failures();
    assert!(failures.is_empty(), "the card was shown: {failures:?}");

    let window = crate::hud_area::find_hud();
    let mut at = RECT::default();
    // SAFETY: `window` is live and `at` is a valid out-pointer.
    unsafe { GetWindowRect(window, &raw mut at) }.expect("the window has a rect");
    // SAFETY: `window` is live.
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .ok()
        .expect("the monitor has info");
    let (mut dpi, mut unused) = (0, 0);
    // SAFETY: both are valid out-pointers.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut unused) }
        .expect("the monitor has a dpi");
    hud.destroy();
    // The card closes on the shell thread: the next card must not find this one still up.
    crate::hud_area::wait_for_hud(false);

    Shown {
        card: area(at),
        work: area(info.rcWork),
        dpi,
    }
}

/// Long enough to wrap on any screen up to 17,000 device pixels wide, short enough to stay
/// within the screen's height: past that the core refuses the card and no window is shown.
fn long_announcement() -> HudNotice {
    HudNotice::told(Level::Info, "a very long announcement ".repeat(40))
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_card_sits_where_the_core_puts_it_on_the_work_area() {
    let en = Localizer::with_locale("en");
    for notice in [
        HudNotice::new(HudMessage::PermissionRevoked, &en),
        long_announcement(),
    ] {
        let at = shown(&notice);
        let work = Rect::new(
            0,
            0,
            at.logical(at.work.width()),
            at.logical(at.work.height()),
        )
        .expect("a work area");
        let middle = Point {
            x: i32::try_from(work.width() / 2).expect("fits"),
            y: i32::try_from(work.height() / 2).expect("fits"),
        };
        let core = centered_origin(
            &[work],
            middle,
            at.logical(at.card.width()),
            at.logical(at.card.height()),
        )
        .expect("the core finds room for the card");
        let (left, top) = (
            at.work.x() + at.device(u32::try_from(core.x).expect("on the area")),
            at.work.y() + at.device(u32::try_from(core.y).expect("on the area")),
        );
        // The core works in 96-dpi lengths: allow the rounding to device pixels.
        assert!(
            left.abs_diff(at.card.x()) <= 2,
            "x {left} vs {}",
            at.card.x()
        );
        assert!(top.abs_diff(at.card.y()) <= 2, "y {top} vs {}", at.card.y());
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_long_announcement_wraps_at_the_cores_text_room() {
    let en = Localizer::with_locale("en");
    let short = shown(&HudNotice::new(HudMessage::PermissionRevoked, &en));
    let long = shown(&long_announcement());
    assert!(
        long.card.width() <= long.work.width() + 2,
        "the card is wider than the work area: {} > {}",
        long.card.width(),
        long.work.width()
    );
    assert!(
        long.card.width() * 4 >= long.work.width() * 3,
        "the text fills the room the core leaves it: {} of {}",
        long.card.width(),
        long.work.width()
    );
    assert!(
        long.card.height() > short.card.height(),
        "the text wrapped onto more lines"
    );
}
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn swap_offer_uses_the_neutral_comparison_width() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{HudPictureSource, SWAP_CARD_CLEARANCE, SWAP_CARD_WIDTH};

    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    let at = shown(&notice);
    let expected = at
        .logical(at.work.width())
        .saturating_sub(SWAP_CARD_CLEARANCE)
        .min(SWAP_CARD_WIDTH);
    assert!(at.logical(at.card.width()).abs_diff(expected) <= 1);
}
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn swap_pictures_have_descriptions_and_distinct_endpoints() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::HudPictureSource;
    use tessera_ui::toolkit::hud::HudParts;
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};

    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(
        Duration::from_secs(15),
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.place_within(crate::common::work_area::primary_work_area());
    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    let tree = Hud::tree(&notice);
    let parts = HudParts::of(&tree).unwrap().comparison.unwrap();
    let names = [parts.now, parts.suggested]
        .map(|part| part.accessible_name.as_ref().unwrap().resolve(&en));
    hud.show(&tree);
    let window = crate::hud_area::find_hud();
    let bounds = crate::common::uia::wait_until(Duration::from_secs(10), || {
        // SAFETY: the automation objects and the window remain live during the queries.
        crate::common::uia::with_uia(window, |automation, root| unsafe {
            Ok([
                crate::common::uia::largest_live_named(automation, root, &names[0])?
                    .CurrentBoundingRectangle()?,
                crate::common::uia::largest_live_named(automation, root, &names[1])?
                    .CurrentBoundingRectangle()?,
            ])
        })
    })
    .expect("both localized comparison images are accessible");
    // SAFETY: each screen DC is released after reading the image bounds.
    let sample = |area: RECT| unsafe {
        let dc = GetDC(None);
        let mut pixels = Vec::new();
        for y in [15, 35, 55, 75, 90] {
            for x in [15, 35, 55, 75, 90] {
                pixels.push(
                    GetPixel(
                        dc,
                        area.left + (area.right - area.left) * x / 100,
                        area.top + (area.bottom - area.top) * y / 100,
                    )
                    .0,
                );
            }
        }
        ReleaseDC(None, dc);
        pixels
    };
    let initial = bounds.map(&sample);
    let mut changed = [false; 2];
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(100));
        for index in 0..2 {
            changed[index] |= sample(bounds[index]) != initial[index];
        }
    }
    std::thread::sleep(Duration::from_millis(3000));
    let pixels = bounds.map(sample);
    assert_eq!(changed, [true, true], "both pictures animate");
    hud.destroy();
    crate::hud_area::wait_for_hud(false);
    assert_ne!(
        pixels[0], pixels[1],
        "the settled current and suggested layouts differ"
    );
}
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn narrow_swap_offer_keeps_the_action_without_pictures() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{HudPictureSource, NoticeAction};
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    use windows::core::PCWSTR;

    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let hud = Win32RuntimeAdapter::new().create_hud(
        Duration::from_secs(15),
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.input().expect("input").bind(Arc::new(|_| {}));
    let work = crate::common::work_area::primary_work_area();
    hud.place_within(Rect::new(work.x(), work.y(), 140, work.height()).unwrap());
    let mut notice = HudNotice::told(Level::Info, "Swap offer").with_actions(
        NoticeAction {
            label: tessera_ui::toolkit::component::TextRef::verbatim("Apply"),
            action: tessera_ui::tray::TrayAction::OpenPreferences,
        },
        None,
        &en,
    );
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    let tree = Hud::tree(&notice);
    let title: Vec<u16> = spoken_text(&tree, &en).encode_utf16().chain([0]).collect();
    hud.show(&tree);
    let found = crate::common::uia::wait_until(Duration::from_secs(10), || {
        // SAFETY: the title is NUL-terminated and lives through the lookup.
        let window = unsafe { FindWindowW(None, PCWSTR(title.as_ptr())).ok()? };
        crate::common::uia::has_named_element(window, "Apply").then_some(())
    });
    hud.destroy();
    assert!(
        found.is_some(),
        "the action remains available when the pictures do not fit"
    );
}

/// The card shows the icon of Tessera, and a warning and a failure each show the approved sign. Good news has no sign.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_card_shows_who_speaks_and_how_bad_the_news_is() {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let hud = Win32RuntimeAdapter::new().create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.place_within(crate::common::work_area::primary_work_area());
    let signs = ["hud-warning", "hud-error"].map(|name| {
        let sign = Artwork::Status(name)
            .frame(true, None, None, Playback::Still)
            .and_then(|frame| frame.raster(16, 16))
            .expect("the approved sign");
        // This pixel is in the body of both shapes, below the exclamation mark.
        let at = (13 * sign.width + 8) * 4;
        u32::from_le_bytes([sign.rgba[at], sign.rgba[at + 1], sign.rgba[at + 2], 0])
    });
    for (message, expected) in [
        (HudMessage::ScopeChanged("Mail"), [false, false]),
        (HudMessage::IgnoredSettings(2), [true, false]),
        (HudMessage::SizesUnsaved, [false, true]),
    ] {
        let tree = Hud::tree(&HudNotice::new(message, &en));
        hud.show(&tree);
        let name = spoken_text(&tree, &en);
        let mut seen = None;
        let drawn = crate::common::uia::wait_until(Duration::from_secs(20), || {
            let (colors, _) = crate::winui_contrast_theme::card_colors(&name)?;
            // The text and the ground are grey: only the icon and a sign have strong colours.
            let strong = colors
                .iter()
                .filter(|(color, _)| {
                    let [red, green, blue, _] = color.to_le_bytes();
                    !signs.contains(color)
                        && red.max(green).max(blue) - red.min(green).min(blue) > 100
                })
                .map(|(_, count)| count)
                .sum::<usize>();
            let found = signs.map(|sign| colors.get(&sign).is_some_and(|count| *count > 40));
            seen = Some((strong, found));
            (strong > 200 && found == expected).then_some(())
        });
        assert!(
            drawn.is_some(),
            "`{name}` shows the icon and the signs {expected:?}: {seen:?}"
        );
    }
    hud.destroy();
    crate::hud_area::wait_for_hud(false);
}

/// The card is an overlay that never takes the focus: the window in front stays in front and
/// the card carries the no-activate style.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_card_never_takes_the_focus() {
    let _live = crate::common::uia::live_window();
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(crate::hud_area::HUD_DURATION, en, DrawnValues::DEFAULT);
    hud.place_within(crate::common::work_area::primary_work_area());
    // SAFETY: plain query of the foreground window.
    let before = unsafe { GetForegroundWindow() };
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "layout")));
    let window = crate::hud_area::find_hud();
    std::thread::sleep(Duration::from_millis(500));
    // SAFETY: plain queries of live windows.
    let (after, style) = unsafe {
        (
            GetForegroundWindow(),
            GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
        )
    };
    hud.destroy();
    assert_eq!(after, before, "the card took the focus");
    assert_ne!(style & WS_EX_NOACTIVATE.0, 0, "the card can be activated");
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_second_notice_before_the_first_hides_restarts_the_hide_deadline() {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(crate::hud_area::HUD_DURATION, en, DrawnValues::DEFAULT);
    hud.place_within(crate::common::work_area::primary_work_area());
    hud.set_timeout(Duration::from_millis(3_000));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "first")));
    crate::hud_area::find_hud();
    std::thread::sleep(Duration::from_millis(1_500));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "second")));
    assert!(adapter.take_failures().is_empty(), "both cards were shown");
    // Past the first deadline, before the second: the new card is still up.
    std::thread::sleep(Duration::from_millis(2_000));
    assert!(
        !crate::hud_area::hud_windows().is_empty(),
        "the second notice outlives the first deadline"
    );
    // Past the second deadline: the card closed on its own schedule.
    assert!(
        crate::hud_area::wait_for_hud(false).is_none(),
        "the second notice hides on its own deadline"
    );
    hud.destroy();
}

/// A second notice before the first hides reuses the first card's window: that window takes
/// the second card's size instead of keeping the first one's.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_second_notice_before_the_first_hides_takes_its_own_size() {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(
        crate::hud_area::HUD_DURATION,
        Arc::clone(&en),
        DrawnValues::DEFAULT,
    );
    hud.place_within(crate::common::work_area::primary_work_area());
    let width = |window| {
        let mut at = RECT::default();
        // SAFETY: `window` is a live card window and `at` is a valid out-pointer.
        unsafe { GetWindowRect(window, &raw mut at) }.expect("the window has a rect");
        at.right - at.left
    };
    hud.show(&Hud::tree(&HudNotice::new(
        HudMessage::PermissionRevoked,
        &en,
    )));
    let short = width(crate::hud_area::find_hud());
    hud.show(&Hud::tree(&long_announcement()));
    assert!(adapter.take_failures().is_empty(), "both cards were shown");
    // The second card lands on the shell thread: poll until its size shows or time runs out.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut long = width(crate::hud_area::find_hud());
    while long == short && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        long = width(crate::hud_area::find_hud());
    }
    hud.destroy();
    assert!(
        long > short,
        "the second card keeps the first card's width: {long} of {short}"
    );
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn swap_card_refits_when_work_area_changes() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::HudPictureSource;

    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let en = Arc::new(Localizer::with_locale("en"));
    let adapter = Win32RuntimeAdapter::new();
    let hud = adapter.create_hud(Duration::from_secs(15), en, DrawnValues::DEFAULT);
    let work = crate::common::work_area::primary_work_area();
    hud.place_within(work);
    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    hud.show(&Hud::tree(&notice));
    let window = crate::hud_area::find_hud();
    let width = || {
        let mut at = RECT::default();
        // SAFETY: the HUD window remains live and the rectangle is writable.
        unsafe { GetWindowRect(window, &raw mut at) }.expect("the window has a rect");
        at.right - at.left
    };
    let before = width();
    hud.place_within(Rect::new(work.x(), work.y(), 300, work.height()).unwrap());
    let changed = crate::common::uia::wait_until(Duration::from_secs(5), || {
        let after = width();
        (after < before).then_some(after)
    });
    hud.destroy();
    crate::hud_area::wait_for_hud(false);
    assert!(
        changed.is_some(),
        "the swap card did not refit to the narrower work area"
    );
}

fn refreshing_swap() -> (Box<dyn tessera_ui::HudSurface>, Rect) {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::HudPictureSource;
    let hud = Win32RuntimeAdapter::new().create_hud(
        Duration::from_secs(2),
        Arc::new(Localizer::with_locale("en")),
        DrawnValues::DEFAULT,
    );
    let work = crate::common::work_area::primary_work_area();
    hud.place_within(work);
    let mut notice = HudNotice::told(Level::Info, "First swap");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    hud.show(&Hud::tree(&notice));
    crate::hud_area::find_hud();
    hud.place_within(Rect::new(work.x(), work.y(), 300, work.height()).unwrap());
    (hud, work)
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_replacement_survives_the_previous_swap_expiry() {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (hud, _) = refreshing_swap();
    hud.set_timeout(Duration::from_secs(8));
    // The receipt that takes the place of an accepted offer, with its own button.
    let receipt = HudNotice::told(Level::Info, "Replacement swap")
        .with_actions(
            tessera_ui::hud::NoticeAction {
                label: tessera_ui::toolkit::component::TextRef::verbatim("Undo"),
                action: tessera_ui::tray::TrayAction::AnswerSwap {
                    id: "receipt".into(),
                    answer: tessera_ui::preferences::SwapAnswer::Undo,
                },
            },
            None,
            &Localizer::with_locale("en"),
        )
        .with_applied_picture(tessera_ui::hud::HudPictureSource::BuiltIn(
            tessera_core::layout::LayoutId::Grid,
        ));
    hud.input().expect("input").bind(Arc::new(|_| {}));
    let tree = Hud::tree(&receipt);
    let name = spoken_text(&tree, &Localizer::with_locale("en"));
    hud.show(&tree);
    let replacement = crate::common::uia::wait_until(Duration::from_secs(5), || {
        crate::hud_area::card_named(&name)
    });
    std::thread::sleep(Duration::from_secs(3));
    let still_visible = replacement.is_some_and(|window| {
        crate::hud_area::card_named(&name) == Some(window)
            && crate::common::uia::has_named_element(window, "Undo")
    });
    hud.destroy();
    crate::common::uia::wait_until(Duration::from_secs(20), || {
        crate::hud_area::card_named(&name).is_none().then_some(())
    });
    assert!(replacement.is_some(), "the new card is shown");
    assert!(
        still_visible,
        "the previous swap must not replace or expire the new card"
    );
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_refresh_does_not_reopen_an_expired_swap() {
    let _alone = DESKTOP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (hud, _) = refreshing_swap();
    assert!(
        crate::hud_area::wait_for_hud(false).is_none(),
        "the swap expires"
    );
    std::thread::sleep(Duration::from_secs(2));
    let reopened = !crate::hud_area::hud_windows().is_empty();
    hud.destroy();
    crate::hud_area::wait_for_hud(false);
    assert!(
        !reopened,
        "a completed refresh must not reopen the expired card"
    );
}
