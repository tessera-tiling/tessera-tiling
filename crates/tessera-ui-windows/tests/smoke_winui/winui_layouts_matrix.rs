// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI window across both appearances and both widths: the Add to cycle gallery grid, the
//! About license fold and the rules tester's verdict keep the geometry and the role the core
//! gives them (the matrix the neutral-tree migration left for this provider).

use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::dialogs::{add_to_cycle, window_id};
use tessera_ui::preferences::{
    AboutState, ArrangementChoice, OpenWindowRow, OpenWindows, PreferencesModel,
};
use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{WinUiProviderFactory, WinUiRuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_RETURN,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

use crate::common;
use common::uia::{
    has_named_element, invoke_named, press_named, process_window, wait_until, with_uia,
};

const TIMEOUT: Duration = Duration::from_secs(30);

/// Both appearances.
const SCHEMES: [(&str, SchemeChoice); 2] =
    [("light", SchemeChoice::Light), ("dark", SchemeChoice::Dark)];

/// The WinUI provider open on a dark scheme, with the preferences host configured on `model`.
fn open_host(model: PreferencesModel, windows: OpenWindows) -> WinUiRuntimeAdapter {
    let facts = UiSessionFacts::new(Platform::Windows).with_scheme(SchemeChoice::Dark);
    let _provider = WinUiProviderFactory::SYSTEM
        .open(&facts)
        .expect("the WinUI provider opens");
    let adapter = WinUiRuntimeAdapter::new();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || windows.clone()),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter
}

fn model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model
}

/// Opens `section` and returns its window once it exists.
fn open_section(adapter: &WinUiRuntimeAdapter, section: SectionId) -> HWND {
    adapter.activate_action(&preferences_page_action(section));
    wait_until(TIMEOUT, process_window).expect("the preferences window appears")
}

/// The window's own rectangle and the rectangle of the element named `name`, when it is on
/// screen.
fn bounds_of(window: HWND, name: &str) -> Option<(RECT, RECT)> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree under `root`.
        unsafe {
            let element = common::uia::named_element(automation, root, name)?;
            if element.CurrentIsOffscreen()?.as_bool() {
                return Err(windows::core::Error::empty());
            }
            Ok((
                root.CurrentBoundingRectangle()?,
                element.CurrentBoundingRectangle()?,
            ))
        }
    })
}
fn gallery_viewport_bounds(window: HWND, name: &str) -> Option<(RECT, RECT)> {
    use windows::Win32::UI::Accessibility::UIA_ScrollPatternId;
    with_uia(window, |automation, root| {
        // SAFETY: these are reads of the live UI Automation tree.
        unsafe {
            let element = common::uia::named_element(automation, root, name)?;
            let card = element.CurrentBoundingRectangle()?;
            let walker = automation.ControlViewWalker()?;
            let mut parent = walker.GetParentElement(&element)?;
            loop {
                if parent.GetCurrentPattern(UIA_ScrollPatternId).is_ok() {
                    return Ok((parent.CurrentBoundingRectangle()?, card));
                }
                parent = walker.GetParentElement(&parent)?;
            }
        }
    })
}

fn card_label_bounds(window: HWND, name: &str) -> Option<(RECT, RECT)> {
    with_uia(window, |automation, root| {
        // SAFETY: these are reads of the live UI Automation tree.
        unsafe {
            let card = common::uia::named_element(automation, root, name)?;
            let label = common::uia::named_element(automation, &card, name)?;
            Ok((
                card.CurrentBoundingRectangle()?,
                label.CurrentBoundingRectangle()?,
            ))
        }
    })
}

fn visible_label_text(window: HWND, name: &str) -> Option<String> {
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, UIA_TextPatternId};
    use windows::core::Interface;
    with_uia(window, |automation, root| {
        // SAFETY: these are reads of the live UI Automation tree.
        unsafe {
            let card = common::uia::named_element(automation, root, name)?;
            let label = common::uia::named_element(automation, &card, name)?;
            let pattern = label
                .GetCurrentPattern(UIA_TextPatternId)?
                .cast::<IUIAutomationTextPattern>()?;
            let ranges = pattern.GetVisibleRanges()?;
            let mut text = String::new();
            for index in 0..ranges.Length()? {
                text.push_str(&String::from_utf16_lossy(
                    &ranges.GetElement(index)?.GetText(-1)?,
                ));
            }
            Ok(text)
        }
    })
}

fn label_text_rectangles(window: HWND, name: &str) -> Option<Vec<RECT>> {
    use windows::Win32::System::Ole::{
        SafeArrayAccessData, SafeArrayDestroy, SafeArrayGetLBound, SafeArrayGetUBound,
        SafeArrayUnaccessData,
    };
    use windows::Win32::UI::Accessibility::{IUIAutomationTextPattern, UIA_TextPatternId};
    use windows::core::Interface;
    with_uia(window, |automation, root| {
        // SAFETY: the UIA range and its returned SAFEARRAY are owned and released in this scope.
        unsafe {
            let card = common::uia::named_element(automation, root, name)?;
            let label = common::uia::named_element(automation, &card, name)?;
            let pattern = label
                .GetCurrentPattern(UIA_TextPatternId)?
                .cast::<IUIAutomationTextPattern>()?;
            let range = pattern.DocumentRange()?;
            let array = range.GetBoundingRectangles()?;
            let lower = SafeArrayGetLBound(array, 1)?;
            let upper = SafeArrayGetUBound(array, 1)?;
            let mut data = std::ptr::null_mut();
            SafeArrayAccessData(array, &mut data)?;
            let values =
                std::slice::from_raw_parts(data.cast::<f64>(), (upper - lower + 1) as usize);
            let rects = values
                .as_chunks::<4>()
                .0
                .iter()
                .map(|r| RECT {
                    left: r[0].floor() as i32,
                    top: r[1].floor() as i32,
                    right: (r[0] + r[2]).ceil() as i32,
                    bottom: (r[1] + r[3]).ceil() as i32,
                })
                .collect();
            SafeArrayUnaccessData(array)?;
            SafeArrayDestroy(array)?;
            Ok(rects)
        }
    })
}

fn painted_label_pixels(label: RECT, dark: bool, spans: &[RECT], band: i32) -> (usize, bool) {
    use tessera_ui::toolkit::names::Color;
    use tessera_ui_tables::windows::Win32Translation;
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
    };
    let ink = Win32Translation::role(Color::Text, dark);
    let (width, height) = (label.right - label.left, label.bottom - label.top);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the bitmap and DCs are owned here, and the DIB is read before it is deleted.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .expect("create label bitmap");
        let old = SelectObject(copy, bitmap.into());
        let copied = BitBlt(
            copy,
            0,
            0,
            width,
            height,
            Some(screen),
            label.left,
            label.top,
            SRCCOPY,
        );
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize);
        let color = |p: &[u8]| u32::from(p[2]) | (u32::from(p[1]) << 8) | (u32::from(p[0]) << 16);
        let background = color(&pixels[..4]);
        let distance = |a: u32, b: u32| {
            [0, 8, 16]
                .into_iter()
                .map(|shift| ((a >> shift) & 255).abs_diff((b >> shift) & 255))
                .max()
                .unwrap()
        };
        let is_ink = |p: &[u8]| {
            let value = color(p);
            distance(value, ink) <= 80 && distance(value, background) >= 60
        };
        let count = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| is_ink(*p))
            .count();
        let covered = !spans.is_empty()
            && spans.iter().all(|span| {
                let left = (span.left - label.left).max(0);
                let right = (span.right - label.left).min(width);
                let top = (span.top - label.top).max(0);
                let bottom = (span.bottom - label.top).min(height);
                let mut bands = Vec::new();
                for start in (left..right).step_by(band as usize) {
                    let end = (start + band).min(right);
                    bands.push((top..bottom).any(|y| {
                        (start..end).any(|x| {
                            let offset = ((y * width + x) * 4) as usize;
                            is_ink(&pixels[offset..offset + 4])
                        })
                    }));
                }
                bands.iter().take(2).any(|&ink| ink)
                    && bands.iter().rev().take(2).any(|&ink| ink)
                    && !bands.windows(2).any(|pair| !pair[0] && !pair[1])
            });
        SelectObject(copy, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        copied.expect("capture label pixels");
        (count, covered)
    }
}

fn painted_card_right_edge(card: RECT, viewport: RECT, dpi: u32) -> bool {
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
    };
    let inset = ((20 * dpi / 96) as i32).max(4);
    let area = RECT {
        left: (card.right - inset).max(viewport.left),
        top: card.top + (card.bottom - card.top) / 4,
        right: (card.right + 3).min(viewport.right),
        bottom: card.bottom - (card.bottom - card.top) / 4,
    };
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    if width < 5 || height < 4 {
        return false;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the bitmap and DCs are owned here, and the DIB is read before it is deleted.
    unsafe {
        let screen = GetDC(None);
        let copy = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .expect("create card edge bitmap");
        let old = SelectObject(copy, bitmap.into());
        let copied = BitBlt(
            copy,
            0,
            0,
            width,
            height,
            Some(screen),
            area.left,
            area.top,
            SRCCOPY,
        );
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize);
        let edge = (2..width - 2).any(|x| {
            let darker = (0..height)
                .filter(|&y| {
                    let at = |x| ((y * width + x) * 4) as usize;
                    let center = pixels[at(x)] as i16;
                    center + 7 <= pixels[at(x - 2)] as i16 && center + 3 <= pixels[at(x + 2)] as i16
                })
                .count();
            darker * 2 >= height as usize
        });
        SelectObject(copy, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
        copied.expect("capture card edge");
        edge
    }
}

fn close_gallery(window: HWND, card_name: &str, close_name: &str) -> bool {
    use windows::Win32::UI::Accessibility::{IUIAutomationInvokePattern, UIA_InvokePatternId};
    use windows::core::Interface;
    with_uia(window, |automation, root| {
        // SAFETY: the pattern acts on the live sheet's close button.
        unsafe {
            let card = common::uia::named_element(automation, root, card_name)?;
            let walker = automation.ControlViewWalker()?;
            let mut parent = walker.GetParentElement(&card)?;
            loop {
                if let Ok(close) = common::uia::named_element(automation, &parent, close_name)
                    && let Ok(pattern) = close.GetCurrentPattern(UIA_InvokePatternId)
                {
                    pattern.cast::<IUIAutomationInvokePattern>()?.Invoke()?;
                    return Ok(());
                }
                parent = walker.GetParentElement(&parent)?;
            }
        }
    })
    .is_some()
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn compact_layout_selectors_fill_their_monitor_rows() {
    let _area = common::work_area::narrow_work_area();
    let localizer = Localizer::with_locale("en");
    let mut prefs = model(&localizer);
    prefs.outputs = vec!["Left".into(), "Right".into()];
    prefs.arrangement = ArrangementChoice::IndependentPerOutput;
    let adapter = open_host(prefs, OpenWindows::Unsupported);
    let window = open_section(&adapter, SectionId::Layouts);
    let area = localizer.text("ui-layouts-all-areas");
    let heading = localizer.text("ui-layouts-where-title");
    let controls = ["Left", "Right"].map(|monitor| {
        localizer.text_with_pairs(
            "ui-areas-layout-in-use-for-on",
            &[("area", area.clone()), ("monitor", monitor.to_owned())],
        )
    });

    let (page, boxes) = wait_until(TIMEOUT, || {
        for percent in [25.0, 40.0, 50.0, 60.0, 75.0] {
            scroll_to(window, percent);
            if let Some((_, page)) = bounds_of(window, &heading)
                && let [Some((_, left)), Some((_, right))] =
                    controls.each_ref().map(|name| bounds_of(window, name))
                && page.top < left.top
                && left.bottom <= right.top
            {
                return Some((page, [left, right]));
            }
        }
        None
    })
    .unwrap_or_else(|| panic!("the two monitor selectors are stacked: {:?}", names(window)));
    let card_inset = f64::from(
        DrawnValues::for_design(tessera_ui::Design::Windows)
            .layouts
            .matrix_row_padding_inline,
    );
    // SAFETY: the Preferences window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    // UIA includes the native focus bounds around the painted selector.
    for field in boxes {
        let trailing_gap = f64::from(page.right - field.right) * 96.0 / f64::from(dpi);
        assert!(
            (0.0..=card_inset + 3.0).contains(&trailing_gap),
            "the selector reaches the card's trailing inset: {field:?} vs {page:?}"
        );
    }
}

/// The names the window exposes, for a failure to say what it showed.
fn names(window: HWND) -> Vec<String> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut names = Vec::new();
            for i in 0..all.Length()? {
                let element = all.GetElement(i)?;
                let name = element.CurrentName()?.display().to_string();
                if !name.is_empty() {
                    names.push(format!(
                        "{name}{}",
                        if element.CurrentIsOffscreen()?.as_bool() {
                            " (offscreen)"
                        } else {
                            ""
                        }
                    ));
                }
            }
            Ok(names)
        }
    })
    .unwrap_or_default()
}
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_later_gallery_row_keeps_the_card_right_edge_at_430() {
    let _live = common::uia::live_window();
    let _area = common::work_area::narrow_work_area();
    let localizer = Localizer::with_locale("en");
    let adapter = open_host(model(&localizer), OpenWindows::Unsupported);
    let window = open_section(&adapter, SectionId::Layouts);
    let add = localizer.text("ui-layouts-add-layout");
    wait_until(TIMEOUT, || has_named_element(window, &add).then_some(())).expect("add row");
    assert!(invoke_named(window, &add), "open gallery");
    let card_name = localizer.text(tessera_ui::preferences::layout_message(
        LayoutId::AdaptiveColumns,
    ));
    let (viewport, card) = wait_until(TIMEOUT, || {
        seek(window, &card_name)?;
        gallery_viewport_bounds(window, &card_name)
    })
    .expect("later-row card appears");
    // SAFETY: the Preferences window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    assert!(
        card.left >= viewport.left && card.right <= viewport.right,
        "later card {card:?} in {viewport:?}"
    );
    assert!(
        painted_card_right_edge(card, viewport, dpi),
        "later card has no painted right edge: {card:?} in {viewport:?}"
    );
}

/// Scrolls every vertically scrollable element under the window to `percent` of its extent.
fn scroll_to(window: HWND, percent: f64) {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationScrollPattern, UIA_ScrollPatternId, UIA_ScrollPatternNoScroll,
    };
    use windows::core::Interface;
    let _ = with_uia(window, |automation, root| {
        // SAFETY: plain queries and scrolls over the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                if let Ok(pattern) = all
                    .GetElement(index)?
                    .GetCurrentPattern(UIA_ScrollPatternId)
                    .and_then(|pattern| pattern.cast::<IUIAutomationScrollPattern>())
                    && pattern.CurrentVerticallyScrollable()?.as_bool()
                {
                    pattern.SetScrollPercent(UIA_ScrollPatternNoScroll, percent)?;
                }
            }
            Ok(())
        }
    });
    std::thread::sleep(Duration::from_millis(300));
}

/// The first vertically scrollable element's scroll state: how far down it stands and how much
/// of its extent shows, both in percent, with the height of its viewport in pixels.
fn scroll_state(window: HWND) -> Option<(f64, f64, f64)> {
    use windows::Win32::UI::Accessibility::{IUIAutomationScrollPattern, UIA_ScrollPatternId};
    use windows::core::Interface;
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if let Ok(pattern) = element
                    .GetCurrentPattern(UIA_ScrollPatternId)
                    .and_then(|pattern| pattern.cast::<IUIAutomationScrollPattern>())
                    && pattern.CurrentVerticallyScrollable()?.as_bool()
                {
                    let rect = element.CurrentBoundingRectangle()?;
                    return Ok((
                        pattern.CurrentVerticalScrollPercent()?,
                        pattern.CurrentVerticalViewSize()?,
                        f64::from(rect.bottom - rect.top),
                    ));
                }
            }
            Err(windows::core::Error::empty())
        }
    })
}

/// Brings the scroll back to the same pixel offset after the extent changed from `before` to
/// the state now, so an element above the change stands where it stood.
fn restore_offset(window: HWND, before: (f64, f64, f64)) {
    let Some((percent, view, viewport)) = scroll_state(window) else {
        return;
    };
    let extent_before = before.2 * 100.0 / before.1;
    let offset = before.0 / 100.0 * (extent_before - before.2);
    let extent_now = viewport * 100.0 / view;
    let room = extent_now - viewport;
    if room > 0.0 && (offset / room * 100.0 - percent).abs() > 0.1 {
        scroll_to(window, (offset / room * 100.0).clamp(0.0, 100.0));
    }
}

/// Finds `name` on screen, scrolling the page through its extent when it lies below the fold,
/// and leaves the page where the element shows.
fn seek(window: HWND, name: &str) -> Option<(RECT, RECT)> {
    bounds_of(window, name).or_else(|| {
        [100.0, 0.0, 50.0, 25.0, 75.0]
            .into_iter()
            .find_map(|percent| {
                scroll_to(window, percent);
                bounds_of(window, name)
            })
    })
}

fn press_key(code: VIRTUAL_KEY) {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let events = [key(Default::default()), key(KEYEVENTF_KEYUP)];
    // SAFETY: both keyboard records live through the synchronous call.
    let sent = unsafe { SendInput(&events, std::mem::size_of::<INPUT>() as i32) };
    assert_eq!(sent, 2, "send key down and up");
}

/// The widths the window is checked at: wide, then compact through a narrow work area.
const WIDTHS: [(&str, bool); 2] = [("wide", false), ("430", true)];

fn cards(node: &TreeNode, out: &mut Vec<TreeNode>) {
    if node.kind == NodeKind::Card {
        out.push(node.clone());
    }
    for child in &node.children {
        cards(child, out);
    }
}

fn card_rows(node: &TreeNode, columns: usize, localizer: &Localizer, out: &mut Vec<Vec<String>>) {
    if !node.children.is_empty()
        && node
            .children
            .iter()
            .all(|child| child.kind == NodeKind::Card)
    {
        for row in node.children.chunks(columns) {
            out.push(
                row.iter()
                    .map(|card| card.text.as_ref().unwrap().resolve(localizer))
                    .collect(),
            );
        }
    } else {
        for child in &node.children {
            card_rows(child, columns, localizer, out);
        }
    }
}

/// The gallery grid stays inside the window in each appearance at each width.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_gallery_grid_holds_in_both_appearances_and_widths() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let model = model(&localizer);
    let outside: Vec<LayoutId> = LayoutId::ALL
        .into_iter()
        .filter(|layout| !model.layouts.active_cycle.contains(layout))
        .collect();
    let sheet = add_to_cycle(&window_id(), &outside, &DrawnValues::DEFAULT);
    let mut found = Vec::new();
    cards(&sheet, &mut found);
    let names: Vec<String> = found
        .iter()
        .filter_map(|card| card.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    assert!(names.len() >= 3, "the sheet declares its layout cards");
    let add = localizer.text("ui-layouts-add-layout");
    let title = localizer.text("ui-layouts-add-title");

    let adapter = open_host(model, OpenWindows::Unsupported);
    for (width, compact) in WIDTHS {
        let _area = compact.then(common::work_area::narrow_work_area);
        let window = open_section(&adapter, SectionId::Layouts);
        for (scheme, choice) in SCHEMES {
            let what = format!("{scheme} {width}");
            tessera_ui::plugin::notify_scheme(choice);
            wait_until(TIMEOUT, || has_named_element(window, &add).then_some(()))
                .unwrap_or_else(|| panic!("{what}: Add to cycle appears"));
            assert!(invoke_named(window, &add), "{what}: open the gallery");
            wait_until(TIMEOUT, || has_named_element(window, &title).then_some(()))
                .unwrap_or_else(|| panic!("{what}: the sheet opens"));
            let mut shown = 0;
            let (_, first) = gallery_viewport_bounds(window, &names[0]).expect("first card");
            use tessera_ui::toolkit::layout::TranslationTable;
            use tessera_ui::toolkit::names::{Measure, Spacing};
            let table = tessera_ui_windows::WinUiTranslation::default();
            // SAFETY: the Preferences window is live.
            let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
            let (viewport, _) =
                gallery_viewport_bounds(window, &names[0]).expect("gallery viewport");
            let room = ((viewport.right - viewport.left) as u32 * 96) / dpi;
            let minimum = table.metric(Measure::GalleryCardMinWidth);
            let expected_columns = tessera_ui::toolkit::layout::grid_columns(
                room,
                table.spacing(Spacing::Related),
                minimum,
                tessera_ui::toolkit::design_values::DesignValues::GALLERY_COLUMNS,
                names.len(),
            ) as usize;
            let actual_columns = names
                .iter()
                .skip(1)
                .take_while(|name| {
                    gallery_viewport_bounds(window, name)
                        .is_some_and(|(_, card)| card.left > first.left)
                })
                .count()
                + 1;
            assert_eq!(actual_columns, expected_columns, "{what}: gallery columns");
            let mut rows = Vec::new();
            card_rows(&sheet, expected_columns, &localizer, &mut rows);
            for row in rows.iter().filter(|row| row.len() > 1) {
                let bounds = [0.0, 25.0, 50.0, 75.0, 100.0]
                    .into_iter()
                    .find_map(|position| {
                        scroll_to(window, position);
                        let bounds: Option<Vec<_>> = row
                            .iter()
                            .map(|name| gallery_viewport_bounds(window, name))
                            .collect();
                        let bounds = bounds?;
                        bounds
                            .iter()
                            .all(|(viewport, card)| {
                                card.top >= viewport.top && card.bottom <= viewport.bottom
                            })
                            .then_some(bounds)
                    })
                    .unwrap_or_else(|| panic!("{what}: row {row:?} was not fully visible"));
                let first = bounds[0].1;
                for (_, card) in &bounds[1..] {
                    assert_eq!(
                        (card.top, card.bottom),
                        (first.top, first.bottom),
                        "{what}: row {row:?} has uneven cards"
                    );
                }
            }
            scroll_to(window, 0.0);
            for name in names.iter().take(3) {
                let (_, card) = gallery_viewport_bounds(window, name)
                    .unwrap_or_else(|| panic!("{what}: card {name} is missing"));
                assert!(
                    card.right - card.left + 1 >= first.right - first.left,
                    "{what}: card {name} is clipped: {card:?}, first {first:?}"
                );
                let (card, label) = card_label_bounds(window, name)
                    .unwrap_or_else(|| panic!("{what}: label for {name} is missing"));
                assert!(
                    label.left >= card.left
                        && label.right <= card.right
                        && label.top >= card.top
                        && label.bottom <= card.bottom
                        && label.right > label.left
                        && label.bottom > label.top,
                    "{what}: label for {name} is clipped: {label:?} in {card:?}"
                );
            }
            for name in &names {
                if let Some((viewport, card)) = gallery_viewport_bounds(window, name)
                    && card.bottom > viewport.top
                    && card.top < viewport.bottom
                {
                    assert!(
                        (card.right - card.left) as u32 * 96 >= minimum * dpi,
                        "{what}: card {name} is narrower than the gallery minimum: {card:?}"
                    );
                    shown += 1;
                    assert!(
                        card.left >= viewport.left && card.right <= viewport.right,
                        "{what}: card {name} is clipped: {card:?} in {viewport:?}"
                    );
                }
            }
            assert!(
                shown >= 3,
                "{what}: {shown} cards of {names:?} are on screen"
            );
            for name in &names {
                let label = [0.0, 25.0, 50.0, 75.0, 100.0]
                    .into_iter()
                    .find_map(|position| {
                        scroll_to(window, position);
                        let (card, label) = card_label_bounds(window, name)?;
                        let (viewport, _) = gallery_viewport_bounds(window, name)?;
                        (card.left >= viewport.left
                            && card.right <= viewport.right
                            && card.top >= viewport.top
                            && card.bottom <= viewport.bottom
                            && label.left >= card.left
                            && label.right <= card.right
                            && label.top >= card.top
                            && label.bottom <= card.bottom
                            && label.right > label.left
                            && label.bottom > label.top
                            && visible_label_text(window, name).as_deref() == Some(name.as_str()))
                        .then_some((card, viewport, label))
                    });
                let (card, viewport, label) = label.unwrap_or_else(|| {
                    panic!("{what}: card and label for {name} are not fully visible")
                });
                assert!(
                    painted_card_right_edge(card, viewport, dpi),
                    "{what}: card {name} has no painted right edge: {card:?} in {viewport:?}"
                );
                let spans = label_text_rectangles(window, name).expect("read label text bounds");
                let (pixels, covered) = painted_label_pixels(
                    label,
                    scheme == "dark",
                    &spans,
                    (8 * dpi / 96).max(1) as i32,
                );
                assert!(
                    pixels >= 12,
                    "{what}: label for {name} has only {pixels} painted text pixels in {label:?}"
                );
                assert!(
                    covered,
                    "{what}: label for {name} has a gap in its painted text: {spans:?}"
                );
            }
            scroll_to(window, 0.0);
            if !compact && scheme == "light" {
                use windows::Win32::UI::WindowsAndMessaging::{
                    GetWindowRect, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
                };
                let mut original = RECT::default();
                // SAFETY: the live window and output rectangle are valid.
                unsafe { GetWindowRect(window, &mut original) }.expect("window bounds");
                {
                    let _narrow = common::work_area::narrow_work_area();
                    // SAFETY: resizing the live test window leaves its position unchanged.
                    unsafe {
                        SetWindowPos(
                            window,
                            None,
                            0,
                            0,
                            (430 * dpi / 96) as i32,
                            original.bottom - original.top,
                            SWP_NOMOVE | SWP_NOZORDER,
                        )
                    }
                    .expect("resize the open gallery");
                    wait_until(TIMEOUT, || {
                        let (_, first) = gallery_viewport_bounds(window, &names[0])?;
                        let (_, third) = gallery_viewport_bounds(window, &names[2])?;
                        (third.left <= first.left).then_some(())
                    })
                    .expect("the open gallery reflows into two columns");
                }
                // SAFETY: restore the live test window after restoring the work area.
                unsafe {
                    SetWindowPos(
                        window,
                        None,
                        0,
                        0,
                        original.right - original.left,
                        original.bottom - original.top,
                        SWP_NOMOVE | SWP_NOZORDER,
                    )
                }
                .expect("restore the window");
            }
            assert!(
                close_gallery(window, &names[0], &localizer.text("ui-button-close")),
                "{what}: close the sheet"
            );
            wait_until(TIMEOUT, || {
                (!has_named_element(window, &title)).then_some(())
            })
            .unwrap_or_else(|| panic!("{what}: the sheet closes"));
        }
    }
}

fn find_fold(node: &TreeNode) -> Option<&TreeNode> {
    if node.kind == NodeKind::Fold && node.id.to_string().contains("license") {
        return Some(node);
    }
    node.children.iter().find_map(find_fold)
}

fn first_text(node: &TreeNode, localizer: &Localizer) -> Option<String> {
    node.children.iter().find_map(|child| {
        child
            .text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .filter(|text| !text.is_empty())
            .or_else(|| first_text(child, localizer))
    })
}

/// Opening the license fold leaves the header where it was and puts the summary below it.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_license_fold_opens_below_an_unchanged_header() {
    let localizer = Localizer::with_locale("en");
    let model = model(&localizer);
    let (toggle, summary) = license_labels(&model, &localizer);
    let adapter = open_host(model, OpenWindows::Unsupported);
    for (width, compact) in WIDTHS {
        let _area = compact.then(common::work_area::narrow_work_area);
        let window = open_section(&adapter, SectionId::About);
        for (scheme, choice) in SCHEMES {
            let what = format!("{scheme} {width}");
            tessera_ui::plugin::notify_scheme(choice);
            wait_until(TIMEOUT, || seek(window, &toggle))
                .unwrap_or_else(|| panic!("{what}: the license header is on screen"));
            let [invoke, toggle_pattern, expand] = with_uia(window, |automation, root| {
                use windows::Win32::UI::Accessibility::{
                    UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_TogglePatternId,
                };
                let header = common::uia::named_element(automation, root, &toggle)?;
                // SAFETY: query the same live header without activating it.
                Ok([
                    UIA_InvokePatternId,
                    UIA_TogglePatternId,
                    UIA_ExpandCollapsePatternId,
                ]
                .map(|id| unsafe { header.GetCurrentPattern(id).is_ok() }))
            })
            .unwrap_or_else(|| panic!("{what}: read the license header patterns"));
            eprintln!(
                "{what}: license header Invoke={invoke} Toggle={toggle_pattern} ExpandCollapse={expand}"
            );
            if has_named_element(window, &summary) {
                // A fold left open by the previous round closes first.
                assert!(press_named(window, &toggle), "{what}: close the fold");
                wait_until(TIMEOUT, || {
                    (!has_named_element(window, &summary)).then_some(())
                })
                .unwrap_or_else(|| panic!("{what}: the fold closes"));
            }
            let (_, header) = seek(window, &toggle).expect("the header is on screen");
            let scrolled = scroll_state(window);
            assert!(press_named(window, &toggle), "{what}: open the fold");
            let (_, body) = wait_until(TIMEOUT, || {
                // The page grew below the header: stand at the same offset, then look for the
                // summary, scrolling only when it still lies below the window.
                std::thread::sleep(Duration::from_millis(200));
                if let Some(state) = scrolled {
                    restore_offset(window, state);
                }
                bounds_of(window, &summary)
            })
                .unwrap_or_else(|| {
                    panic!(
                        "{what}: the summary {summary:?} shows when the fold opens; the window shows {:?}",
                        names(window)
                    )
                });
            let (_, header_after) = bounds_of(window, &toggle).expect("header stays on screen");
            assert_eq!(
                (header_after.top, header_after.bottom),
                (header.top, header.bottom),
                "{what}: the header moved when the fold opened"
            );
            assert!(
                body.top >= header.bottom,
                "{what}: the summary {body:?} is not below the header {header:?}"
            );
        }
    }
}

fn license_labels(model: &PreferencesModel, localizer: &Localizer) -> (String, String) {
    let content = window_id().child("content");
    let mut state = AboutState::new(model.clone(), Rc::new(Localizer::with_locale("en")));
    let page_id = content.keyed("page", SectionId::About.id());
    let closed = about::page(&content, &state, model);
    let fold = find_fold(&closed).expect("About declares its license fold");
    let toggle = fold
        .text
        .as_ref()
        .expect("the fold names its header")
        .resolve(localizer);
    assert!(
        state.toggle_fold(&page_id, &fold.id),
        "the core opens the fold"
    );
    let opened = about::page(&content, &state, model);
    let summary = find_fold(&opened)
        .and_then(|fold| first_text(fold, localizer))
        .expect("the open fold shows its summary");
    assert_ne!(summary, toggle, "the summary is not the header");
    (toggle, summary)
}

fn license_open(window: HWND, toggle: &str, summary: &str) -> Option<bool> {
    use windows::Win32::UI::Accessibility::{ToggleState_Off, ToggleState_On};
    with_uia(window, |automation, root| {
        let header = common::uia::named_toggle(automation, root, toggle)?;
        let condition = common::uia::named_condition(automation, summary)?;
        // SAFETY: query the live header and page. A failed lookup is not a closed fold.
        unsafe {
            let shown = root.FindAll(TreeScope_Descendants, &condition)?.Length()? > 0;
            let checked = header.CurrentToggleState()?;
            let expected = if shown {
                ToggleState_On
            } else {
                ToggleState_Off
            };
            Ok((checked == expected).then_some(shown))
        }
    })
    .flatten()
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_license_fold_changes_once_per_key_press() {
    let _live = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let model = model(&localizer);
    let (toggle, summary) = license_labels(&model, &localizer);
    let adapter = open_host(model, OpenWindows::Unsupported);
    let window = open_section(&adapter, SectionId::About);
    let open = || license_open(window, &toggle, &summary);
    wait_until(TIMEOUT, || seek(window, &toggle)).expect("license header on screen");
    assert!(common::uia::bring_to_foreground(window));
    wait_until(TIMEOUT, || {
        with_uia(window, |automation, root| {
            let header = common::uia::named_element(automation, root, &toggle)?;
            // SAFETY: focus only the license header in this window.
            unsafe { header.SetFocus() }
        })
    })
    .expect("focus the license header");
    for (name, code) in [("Space", VK_SPACE), ("Enter", VK_RETURN)] {
        for expected in [true, false] {
            let _ = wait_until(TIMEOUT, || {
                with_uia(window, |automation, root| {
                    let header = common::uia::named_element(automation, root, &toggle)?;
                    // SAFETY: read focus on the live header.
                    unsafe { header.CurrentHasKeyboardFocus() }
                })
                .filter(|focused| focused.as_bool())
            })
            .unwrap_or_else(|| panic!("license header has focus before {name}"));
            assert_eq!(open(), Some(!expected), "before {name}");
            // SAFETY: query the foreground window immediately before sending input.
            let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
            assert_eq!(front, window, "foreground before {name}");
            press_key(code);
            wait_until(TIMEOUT, || open().filter(|&value| value == expected))
                .unwrap_or_else(|| panic!("{name}: expected open={expected}"));
            common::uia::pump_for(Duration::from_millis(300));
            assert_eq!(
                open(),
                Some(expected),
                "{name}: header and summary stay in sync"
            );
        }
    }
}

fn pixel(x: i32, y: i32) -> (u8, u8, u8) {
    use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    // SAFETY: reads one pixel of the screen through the desktop DC and releases it.
    unsafe {
        let dc = GetDC(None);
        let color = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        (
            (color & 0xff) as u8,
            ((color >> 8) & 0xff) as u8,
            ((color >> 16) & 0xff) as u8,
        )
    }
}

fn near(a: (u8, u8, u8), b: (u8, u8, u8)) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2)]
        .into_iter()
        .all(|(x, y)| x.abs_diff(y) <= 3)
}

/// A chip that stands alone is a pill: its face leaves the corner of its box free. No page of the
/// core has one now, so the painter gets the node by itself.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_preset_chip_is_round_at_its_corners() {
    use tessera_ui::toolkit::component::{NodeState, TextRef, Tree};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Axis, LayoutSpec};
    use tessera_ui::toolkit::names::Spacing;
    const CHIP: &str = "50%";
    let _live = crate::common::uia::live_window();
    let _scheme = platform::notice_test_scheme(SchemeChoice::Dark);
    let row = NodeId::root(Surface::Preferences).child("presets");
    let tree = Tree::new(
        TreeNode::new(row.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                gap: Some(Spacing::Related),
                ..LayoutSpec::of(NodeKind::Group)
            })
            // The text keeps the chip off the edge of the window: the ground is beside it.
            .with_child(
                TreeNode::new(row.child("label"), NodeKind::Info)
                    .with_text(TextRef::verbatim("Size")),
            )
            .with_child(
                TreeNode::new(row.keyed("chip", CHIP), NodeKind::Chip)
                    .with_text(TextRef::verbatim(CHIP))
                    .with_state(NodeState::Checked(false)),
            ),
    )
    .expect("a row with one chip");
    let model = model(&Localizer::with_locale("en"));
    let _owner = platform::open_trees(&model, vec![tree]).expect("the window of the chip opens");
    let window = wait_until(TIMEOUT, process_window).expect("the window of the chip appears");
    let chip = wait_until(TIMEOUT, || {
        with_uia(window, |automation, root| {
            let chip = common::uia::largest_live_button(automation, root, CHIP)?;
            // SAFETY: a plain read of a live element.
            unsafe { chip.CurrentBoundingRectangle() }
        })
    })
    .unwrap_or_else(|| {
        let cause = if has_named_element(window, CHIP) {
            "is in the UI Automation tree but no enabled button of that name is on screen"
        } else {
            "is absent from the UI Automation tree"
        };
        panic!("the chip {CHIP:?} {cause}: {:?}", names(window))
    });
    // SAFETY: the Preferences window is live.
    let _ = unsafe { SetForegroundWindow(window) };
    let inset = common::uia::px(window, 3);
    let middle = (chip.top + chip.bottom) / 2;
    let seen = || {
        (
            pixel(chip.left - inset / 2, middle),
            pixel(chip.left + inset, chip.top + inset),
            pixel((chip.left + chip.right) / 2, chip.bottom - inset),
        )
    };
    let round = wait_until(TIMEOUT, || {
        let (ground, corner, face) = seen();
        (near(corner, ground) && !near(face, ground)).then_some(())
    });
    assert!(
        round.is_some(),
        "the ground shows at the corner of {chip:?}: ground, corner, face {:?}",
        seen()
    );
}

/// The verdict of a window the rules float carries the core's verdict fill, drawn alike in each
/// appearance at each width.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_verdict_keeps_its_core_fill_in_both_appearances_and_widths() {
    let _live = crate::common::uia::live_window();
    use tessera_ui::provider::Design;
    use tessera_ui_tables::windows::Win32Translation;
    let localizer = Localizer::with_locale("en");
    let mut model = model(&localizer);
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.mozilla.firefox".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    let mut row: OpenWindowRow = common::window(9, "org.mozilla.firefox", 1);
    row.app_name = Some("Mozilla Firefox".to_owned());
    // The tester matches a rule on the window identity, which the shared fixture leaves empty.
    row.identity = tessera_core::WindowIdentity {
        class: "org.mozilla.firefox".into(),
        ..Default::default()
    }
    .application_identity();
    let adapter = open_host(model, OpenWindows::Listed(vec![row]));
    let drawn = DrawnValues::for_design(Design::Windows);
    let float = localizer.text("ui-rules-verdict-float");
    for (width, compact) in WIDTHS {
        let _area = compact.then(common::work_area::narrow_work_area);
        let window = open_section(&adapter, SectionId::Rules);
        for (scheme, choice) in SCHEMES {
            let what = format!("{scheme} {width}");
            tessera_ui::plugin::notify_scheme(choice);
            let dark = choice == SchemeChoice::Dark;
            let fill = Win32Translation::color(
                if dark {
                    drawn.dark.accent_soft
                } else {
                    drawn.light.accent_soft
                },
                dark,
            );
            let want = (fill as u8, (fill >> 8) as u8, (fill >> 16) as u8);
            let (_, rect) = wait_until(TIMEOUT, || {
                // The page is taller than the window: look where it stands, then scroll to
                // each quarter until the verdict is on screen.
                bounds_of(window, &float).or_else(|| {
                    [100.0, 0.0, 50.0, 25.0, 75.0]
                        .into_iter()
                        .find_map(|percent| {
                            scroll_to(window, percent);
                            bounds_of(window, &float)
                        })
                })
            })
            .unwrap_or_else(|| {
                panic!(
                    "{what}: the verdict says what happens ({float:?}); the window shows {:?}",
                    names(window)
                )
            });
            // SAFETY: brings the window to the foreground so the pixels read are its own.
            let _ = unsafe { SetForegroundWindow(window) };
            // The scheme change is applied when the window's thread dispatches its wake message.
            let _ = wait_until(Duration::from_millis(500), || None::<()>);
            let seen = [3, 4, 5, 6].map(|up| pixel(rect.left + 2, rect.top - up));
            assert!(
                seen.iter().any(|seen| near(*seen, want)),
                "{what}: the verdict box is not filled with the core's fill {want:?}: {seen:?} above {rect:?}"
            );
        }
    }
}
