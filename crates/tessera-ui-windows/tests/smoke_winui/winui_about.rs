// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 About page as the provider renders it: opening the About section
//! shows the identity card with the copy action vertically centered on the card's
//! cross axis from the core's `Align::Center` layout rule. Needs a Windows
//! desktop session. Off Windows this file is empty (UNRUN).

use std::rc::Rc;
use std::time::Duration;

use crate::common::uia::{Printed, process_window, wait_until};
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::preview::artwork::{Artwork, Playback};
use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_test_support::conformance::ARTWORK_CHANNEL_TOLERANCE;
use tessera_ui_windows::{WinUiProviderFactory, WinUiRuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId,
    UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{SWP_NOMOVE, SWP_NOZORDER, SetWindowPos};

const APPEAR: Duration = Duration::from_secs(30);
const LAYOUT: Duration = Duration::from_secs(10);
const WIDE_WIDTH: i32 = 1100;
const WIDE_HEIGHT: i32 = 760;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_about_identity_copy_button_centers_vertically_on_the_wide_card() {
    let facts = UiSessionFacts::new(Platform::Windows).with_scheme(SchemeChoice::Dark);
    let _provider = WinUiProviderFactory::SYSTEM
        .open(&facts)
        .expect("the WinUI provider opens");
    let adapter = WinUiRuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot_model = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot_model.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );

    adapter.activate_action(&preferences_page_action(SectionId::About));
    let window = wait_until(APPEAR, process_window).expect("the About preferences window appears");
    // SAFETY: `window` is the live top-level window this test just found.
    let _ = unsafe {
        SetWindowPos(
            window,
            None,
            0,
            0,
            WIDE_WIDTH,
            WIDE_HEIGHT,
            SWP_NOMOVE | SWP_NOZORDER,
        )
    };

    let health = localizer.text(tessera_i18n::ids::UI_ABOUT_HEALTH_TITLE);
    wait_until(LAYOUT, || {
        crate::common::uia::has_named_element(window, &health).then_some(())
    })
    .expect("the Session health heading appears");

    let copy_label = localizer.text("ui-button-about-copy");
    let brand_label = localizer.text("ui-nav-brand");
    let version_label = localizer.text("ui-label-about-version");

    let (copy_rect, title_rect, head_bottom) = wait_until(LAYOUT, || {
        find_about_rects(window, &copy_label, &brand_label, &version_label)
    })
    .expect("the About identity card title, tags and copy button appear in UI Automation");

    let copy_height = copy_rect.bottom - copy_rect.top;
    let title_height = title_rect.bottom - title_rect.top;
    let head_height = head_bottom - title_rect.top;
    let copy_center_y = (copy_rect.top + copy_rect.bottom) / 2;
    let head_center_y = (title_rect.top + head_bottom) / 2;
    assert!(
        copy_height > 0,
        "copy button has positive height: {copy_rect:?}"
    );
    assert!(
        title_height > 0,
        "identity title has positive height: {title_rect:?}"
    );
    assert!(
        copy_rect.left > title_rect.left,
        "on a wide window the copy button sits beside the identity texts: copy={copy_rect:?}, title={title_rect:?}"
    );
    assert!(
        head_height > copy_height,
        "identity head (title + version + tags) is taller than the copy button: head_height={head_height}, copy_height={copy_height}"
    );
    assert!(
        copy_rect.top > title_rect.top,
        "copy button is centered rather than top-aligned with the title: copy={copy_rect:?}, title={title_rect:?}"
    );
    assert!(
        (copy_center_y - head_center_y).abs() <= 4,
        "copy button vertical center ({copy_center_y}) matches identity head vertical center ({head_center_y}): copy={copy_rect:?}, title={title_rect:?}, head_bottom={head_bottom}"
    );
}

fn find_about_rects(
    window: HWND,
    copy_label: &str,
    brand_label: &str,
    version_label: &str,
) -> Option<(RECT, RECT, i32)> {
    crate::common::uia::on_mta(|| -> windows::core::Result<Option<(RECT, RECT, i32)>> {
        // SAFETY: `window` is live and COM was initialized on this thread.
        unsafe {
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            let condition = automation.CreateTrueCondition()?;
            let elements = root.FindAll(TreeScope_Descendants, &condition)?;
            let mut copy_rect = None;
            let mut title_rects = Vec::new();
            let mut version_rects = Vec::new();
            let mut chip_rects: Vec<RECT> = Vec::new();
            for index in 0..elements.Length()? {
                let element = elements.GetElement(index)?;
                let name = String::from_utf16_lossy(&element.CurrentName()?);
                let rect = element.CurrentBoundingRectangle()?;
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                if width <= 0 || height <= 0 {
                    continue;
                }
                let control_type = element.CurrentControlType()?;
                if name == copy_label && control_type == UIA_ButtonControlTypeId {
                    copy_rect = Some(rect);
                } else if control_type == UIA_TextControlTypeId {
                    if name == brand_label {
                        title_rects.push(rect);
                    } else if name.starts_with(version_label) {
                        version_rects.push(rect);
                    } else {
                        chip_rects.push(rect);
                    }
                }
            }
            let Some(copy) = copy_rect else {
                return Ok(None);
            };
            // The version prefix also labels the page summary; only the version line below an
            // aligned identity title belongs to the card.
            let Some((version, title)) = version_rects
                .into_iter()
                .filter(|version| version.right <= copy.left)
                .filter_map(|version| {
                    title_rects
                        .iter()
                        .copied()
                        .filter(|title| {
                            title.left < version.right
                                && title.right > version.left
                                && title.bottom <= version.top
                        })
                        .max_by_key(|title| title.bottom)
                        .map(|title| (version, title))
                })
                .max_by_key(|(_, title)| title.bottom)
            else {
                return Ok(None);
            };
            // The environment tag chips are text controls inside the identity head, under the
            // version line and to the left of the copy button.
            let mut head_bottom = version.bottom;
            for rect in chip_rects {
                if rect.left >= title.left - 8
                    && rect.right <= copy.left
                    && rect.top >= version.bottom
                    && rect.top <= copy.bottom + 32
                    && rect.bottom > head_bottom
                {
                    head_bottom = rect.bottom;
                }
            }
            if head_bottom <= version.bottom {
                return Ok(None);
            }
            Ok(Some((copy, title, head_bottom)))
        }
    })
    .ok()
    .flatten()
}

/// The About card draws the application mark: an image of the core's mark size (48 px on
/// Windows) that shows the colours of the approved picture.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_about_card_draws_the_application_mark() {
    const TOLERANCE: i32 = ARTWORK_CHANNEL_TOLERANCE as i32;
    let facts = UiSessionFacts::new(Platform::Windows).with_scheme(SchemeChoice::Dark);
    let _provider = WinUiProviderFactory::SYSTEM
        .open(&facts)
        .expect("the WinUI provider opens");
    let adapter = WinUiRuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot_model = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot_model.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::About));
    let window = wait_until(APPEAR, process_window).expect("the About preferences window appears");
    let (mark, slack) = (
        crate::common::uia::px(window, 48),
        crate::common::uia::px(window, 2),
    );
    let side = u32::try_from(mark).expect("a mark has a size");
    let approved = Artwork::Brand {
        size: 48,
        active: true,
    }
    .frame(true, None, None, Playback::Still)
    .and_then(|frame| frame.raster(side, side))
    .expect("the approved mark");
    let color = |x: i32, y: i32| {
        let at = (y * mark + x) as usize * 4;
        [0, 1, 2, 3].map(|part| i32::from(approved.rgba[at + part]))
    };
    // Only the flat parts: the window may place the picture a pixel beside the raster.
    let flat: Vec<_> = (1..mark - 1)
        .flat_map(|y| (1..mark - 1).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let own = color(x, y);
            own[3] == 255 && (-1..=1).all(|v| (-1..=1).all(|u| color(x + u, y + v) == own))
        })
        .collect();
    assert!(!flat.is_empty(), "the approved mark has flat parts");
    let mut seen = Vec::new();
    let drawn = wait_until(LAYOUT, || {
        seen = images_of_side(window, mark, slack)?;
        let shot = Printed::of(window);
        seen.iter()
            .any(|rect| {
                rect.left >= shot.bounds.left
                    && rect.top >= shot.bounds.top
                    && rect.left + mark <= shot.bounds.right
                    && rect.top + mark <= shot.bounds.bottom
                    && flat.iter().all(|&(x, y)| {
                        let painted = shot.at(rect.left + x, rect.top + y);
                        painted
                            .iter()
                            .zip(color(x, y))
                            .all(|(painted, want)| (painted - want).abs() <= TOLERANCE)
                    })
            })
            .then_some(())
    });
    assert!(
        drawn.is_some(),
        "the About card draws the approved mark; images of 48 px: {seen:?}"
    );
}

/// The images of `window` that are `side` wide and high, within `slack`, in screen pixels.
fn images_of_side(window: HWND, side: i32, slack: i32) -> Option<Vec<RECT>> {
    use windows::Win32::UI::Accessibility::UIA_ImageControlTypeId;
    crate::common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            // The mark is decorative, so only the raw view has it.
            let walker = automation.RawViewWalker()?;
            let mut pending = vec![root.clone()];
            let mut images = Vec::new();
            while let Some(element) = pending.pop() {
                let mut child = walker.GetFirstChildElement(&element);
                while let Ok(next) = child {
                    child = walker.GetNextSiblingElement(&next);
                    pending.push(next);
                }
                if element.CurrentControlType()? == UIA_ImageControlTypeId {
                    let rect = element.CurrentBoundingRectangle()?;
                    if (rect.right - rect.left - side).abs() <= slack
                        && (rect.bottom - rect.top - side).abs() <= slack
                    {
                        images.push(rect);
                    }
                }
            }
            Ok(images)
        }
    })
}
