// SPDX-License-Identifier: GPL-3.0-or-later
//! Page states a test sets up itself, in pt-BR: the toast of a window move with and without a
//! failure, the line above the sidebar's last row, the hint on how to reorder the layout cycle, the "each side" strip of the spacing page, the layouts page with two monitors and
//! the padding of the rows in its organization card.

use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::{LayoutId, WindowId};
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{Level, Look};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, Design, PreferencesHost};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::{WinUiRuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationExpandCollapsePattern,
    IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern, IUIAutomationTogglePattern,
    IUIAutomationValuePattern, TreeScope_Descendants, UIA_ExpandCollapsePatternId,
    UIA_InvokePatternId, UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetDesktopWindow, GetWindowRect};
use windows::core::Interface;

use crate::common;
use common::uia::{dip, process_window, px, wait_until, with_uia};

const TIMEOUT: Duration = Duration::from_secs(30);

/// UI Automation control types.
const BUTTON: i32 = 50000;
const CHECK_BOX: i32 = 50002;
const COMBO_BOX: i32 = 50003;
const EDIT: i32 = 50004;
const LIST_ITEM: i32 = 50007;
const LIST: i32 = 50008;
const IMAGE: i32 = 50006;
const TEXT: i32 = 50020;

type Sink = Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>;

fn model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model
}

fn open_host(model: PreferencesModel, windows: OpenWindows, sink: Sink) -> WinUiRuntimeAdapter {
    let adapter = WinUiRuntimeAdapter::new();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || windows.clone()),
        None,
        sink,
    );
    adapter
}

fn open_section(adapter: &WinUiRuntimeAdapter, section: SectionId) -> HWND {
    adapter.activate_action(&preferences_page_action(section));
    wait_until(TIMEOUT, process_window).expect("the preferences window appears")
}

fn frame(window: HWND) -> RECT {
    let mut frame = RECT::default();
    // SAFETY: `window` is live and `frame` a valid out-pointer.
    unsafe { GetWindowRect(window, &raw mut frame) }.expect("window rectangle");
    frame
}

/// The on-screen rectangles of the elements of control type `kind` (any when `None`) whose name
/// is exactly `name`.
fn rects(window: HWND, name: &str, kind: Option<i32>) -> Vec<RECT> {
    with_uia(window, |automation, root| {
        rects_in(automation, root, name, kind)
    })
    .unwrap_or_default()
}

/// [`rects`] of the elements under `root`.
fn rects_in(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    name: &str,
    kind: Option<i32>,
) -> windows::core::Result<Vec<RECT>> {
    // SAFETY: plain reads of the live UI Automation tree under `root`.
    unsafe {
        let all = root.FindAll(
            TreeScope_Descendants,
            &common::uia::named_condition(automation, name)?,
        )?;
        let mut out = Vec::new();
        for index in 0..all.Length()? {
            let element = all.GetElement(index)?;
            let control = element.CurrentControlType()?.0;
            if kind.is_some_and(|kind| control != kind) || element.CurrentIsOffscreen()?.as_bool() {
                continue;
            }
            let rect = element.CurrentBoundingRectangle()?;
            if rect.right > rect.left && rect.bottom > rect.top {
                out.push(rect);
            }
        }
        Ok(out)
    }
}

/// Scrolls the page through its extent until `name` shows, and returns its rectangle.
fn seek(window: HWND, name: &str, kind: Option<i32>) -> Option<RECT> {
    let found = || rects(window, name, kind).into_iter().next();
    wait_until(Duration::from_secs(5), found).or_else(|| {
        [0.0, 25.0, 50.0, 75.0, 100.0]
            .into_iter()
            .find_map(|percent| {
                let _ = with_uia(window, |automation, root| {
                    common::uia::scroll_to(automation, root, percent)
                });
                std::thread::sleep(Duration::from_millis(300));
                found()
            })
    })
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

/// The screen pixels of `rect`, row by row, copied at one instant: a pixel at a time is too
/// slow to read a whole button before its toast is gone.
pub(super) fn grab(rect: RECT) -> Vec<Vec<(u8, u8, u8)>> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    let mut bgra = vec![0_u8; usize::try_from(width * height * 4).unwrap_or(0)];
    // SAFETY: copies the screen into a bitmap this function owns, reads it back unselected and
    // frees the bitmap and both DCs.
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(memory, bitmap.into());
        BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            rect.left,
            rect.top,
            SRCCOPY,
        )
        .expect("copy of the screen");
        SelectObject(memory, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        GetDIBits(
            memory,
            bitmap,
            0,
            u32::try_from(height).unwrap_or(0),
            Some(bgra.as_mut_ptr().cast()),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
    }
    bgra.chunks(4)
        .map(|blue_green_red| (blue_green_red[2], blue_green_red[1], blue_green_red[0]))
        .collect::<Vec<_>>()
        .chunks(usize::try_from(width).unwrap_or(1))
        .map(<[_]>::to_vec)
        .collect()
}

fn bgr(color: u32) -> (u8, u8, u8) {
    (color as u8, (color >> 8) as u8, (color >> 16) as u8)
}

fn near(a: (u8, u8, u8), b: (u8, u8, u8), tolerance: u8) -> bool {
    [(a.0, b.0), (a.1, b.1), (a.2, b.2)]
        .into_iter()
        .all(|(x, y)| x.abs_diff(y) <= tolerance)
}

/// Selects, in the pop-up `combo`, the first of `names` it lists that is not chosen yet.
fn pick(combo: &IUIAutomationElement, names: &[String]) -> windows::core::Result<String> {
    // SAFETY: the pop-up is live; its items are read from the desktop, where the open list is.
    unsafe {
        combo
            .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
            .cast::<IUIAutomationExpandCollapsePattern>()?
            .Expand()?;
    }
    std::thread::sleep(Duration::from_millis(500));
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: plain queries and one selection over the live UI Automation tree.
        unsafe {
            for name in names {
                let all = root.FindAll(
                    TreeScope_Descendants,
                    &common::uia::named_condition(automation, name)?,
                )?;
                for index in 0..all.Length()? {
                    let item = all.GetElement(index)?;
                    if item.CurrentControlType()?.0 != LIST_ITEM {
                        continue;
                    }
                    let selection = item
                        .GetCurrentPattern(UIA_SelectionItemPatternId)?
                        .cast::<IUIAutomationSelectionItemPattern>()?;
                    if !selection.CurrentIsSelected()?.as_bool() {
                        selection.Select()?;
                        return Ok(name.clone());
                    }
                }
            }
            Err(windows::core::Error::empty())
        }
    })
    .ok_or_else(windows::core::Error::empty)
}

/// The first combo box under `window` whose name `wanted` accepts.
fn combo(window: HWND, wanted: impl Fn(&str) -> bool) -> Option<IUIAutomationElement> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()?.0 == COMBO_BOX
                    && wanted(&String::from_utf16_lossy(&element.CurrentName()?))
                {
                    return Ok(element);
                }
            }
            Err(windows::core::Error::empty())
        }
    })
}

/// Turns on every check box of the window rows.
fn select_rows(window: HWND) -> usize {
    with_uia(window, |automation, root| {
        // SAFETY: reads and toggles of the live check boxes under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut toggled = 0;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()?.0 == CHECK_BOX {
                    element
                        .GetCurrentPattern(UIA_TogglePatternId)?
                        .cast::<IUIAutomationTogglePattern>()?
                        .Toggle()?;
                    toggled += 1;
                }
            }
            Ok(toggled)
        }
    })
    .unwrap_or(0)
}

/// The text of the toast beside its undo button, and the button.
fn toast_parts(window: HWND, undo: &str) -> Option<(RECT, RECT)> {
    let button = rects(window, undo, None).into_iter().next()?;
    with_uia(window, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree under `root`.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let middle = i32::midpoint(button.top, button.bottom);
            let mut text = None::<RECT>;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()?.0 != TEXT {
                    continue;
                }
                let rect = element.CurrentBoundingRectangle()?;
                if rect.right <= button.left
                    && rect.top <= middle
                    && rect.bottom >= middle
                    && text.is_none_or(|best| rect.right > best.right)
                {
                    text = Some(rect);
                }
            }
            Ok((text.ok_or_else(windows::core::Error::empty)?, button))
        }
    })
}

/// The toast of a move: a card centered at the bottom of the window, round at its corners, in
/// the fill of its level, with an undo button whose text is white.
fn assert_move_toast(window: HWND, localizer: &Localizer, level: Level, what: &str) {
    let undo = localizer.text("ui-areas-undo");
    let (text, button) = wait_until(TIMEOUT, || toast_parts(window, &undo))
        .unwrap_or_else(|| panic!("{what}: the toast shows its text and {undo:?}"));
    let toast = DrawnValues::for_design(Design::Windows).toast;
    let left = text.left - px(window, toast.padding_start);
    let right = button.right + px(window, toast.padding_end);
    let top = text.top.min(button.top) - px(window, toast.padding_block);
    let bottom = text.bottom.max(button.bottom) + px(window, toast.padding_block);
    let window_frame = frame(window);
    let off_center = dip(
        window,
        (i32::midpoint(left, right) - i32::midpoint(window_frame.left, window_frame.right)).abs(),
    );
    assert!(
        off_center <= 8.0,
        "{what}: the toast [{left}, {right}] is {off_center} dip off the center of {window_frame:?}"
    );
    assert!(
        bottom <= window_frame.bottom && top > i32::midpoint(window_frame.top, window_frame.bottom),
        "{what}: the toast [{top}, {bottom}] is not at the bottom of {window_frame:?}"
    );
    let drawn = DrawnValues::for_design(Design::Windows);
    let fills: Vec<(u8, u8, u8)> = [(drawn.light, false), (drawn.dark, true)]
        .into_iter()
        .map(|(scheme, dark)| bgr(Win32Translation::color(scheme.toast_fill(level), dark)))
        .collect();
    let middle = i32::midpoint(top, bottom);
    // A solid brush draws its fill exactly; a dark page sits within a few levels of the dark
    // pill, so a looser match walks out of the toast across the page.
    let filled = |x: i32, y: i32| fills.iter().any(|fill| near(pixel(x, y), *fill, 2));
    let side = pixel(left + px(window, 2), middle);
    assert!(
        filled(left + px(window, 2), middle),
        "{what}: the toast's edge {side:?} is not its fill {fills:?}"
    );
    // The drawn edges of the toast: the last filled column and row from its middle outward.
    let mut edge_left = left + px(window, 2);
    while filled(edge_left - 1, middle) {
        edge_left -= 1;
    }
    // Up through the gap between the text and the undo: a column with no glyph to stop on.
    let gap = i32::midpoint(text.right, button.left);
    let mut edge_top = middle;
    while filled(gap, edge_top - 1) {
        edge_top -= 1;
    }
    let mut edge_right = right - px(window, 2);
    assert!(
        filled(edge_right, middle),
        "{what}: the toast's right edge {:?} is not its fill {fills:?}",
        pixel(edge_right, middle)
    );
    while filled(edge_right + 1, middle) {
        edge_right += 1;
    }
    let mut edge_bottom = middle;
    while filled(gap, edge_bottom + 1) {
        edge_bottom += 1;
    }
    let corner = pixel(edge_left, edge_top);
    let top_row: Vec<_> = (0..8)
        .map(|step| pixel(edge_left + step, edge_top))
        .collect();
    let left_column: Vec<_> = (0..8)
        .map(|step| pixel(edge_left, edge_top + step))
        .collect();
    let theme = if near(side, fills[1], 2) {
        "dark"
    } else {
        "light"
    };
    eprintln!(
        "{what}: toast corner raw: {theme} theme, {} px per 100 dip, corner {corner:?} at \
         ({edge_left}, {edge_top}), fills {fills:?}, top row {top_row:?}, left column {left_column:?}",
        px(window, 100)
    );
    for (name, x, y) in [
        ("top left", edge_left, edge_top),
        ("top right", edge_right, edge_top),
        ("bottom left", edge_left, edge_bottom),
        ("bottom right", edge_right, edge_bottom),
    ] {
        assert!(
            !filled(x, y),
            "{what}: the toast's {name} corner {:?} at ({x}, {y}) is square, in its fill \
             {fills:?}; top row {top_row:?}, left column {left_column:?}",
            pixel(x, y)
        );
    }
    let shot = grab(button);
    let mut brightest = (0, 0, 0);
    for row in &shot[2..shot.len() - 2] {
        for &found in &row[2..row.len() - 2] {
            if u32::from(found.0) + u32::from(found.1) + u32::from(found.2)
                > u32::from(brightest.0) + u32::from(brightest.1) + u32::from(brightest.2)
            {
                brightest = found;
            }
        }
    }
    assert!(
        near(brightest, (255, 255, 255), 24),
        "{what}: the text of {undo:?} {button:?} is not white: its brightest pixel is \
         {brightest:?}; its middle row {:?}",
        shot[shot.len() / 2]
    );
    // White text needs a dark pill: a light theme's button would be white on white.
    let pill = pixel(
        button.left + px(window, 3),
        i32::midpoint(button.top, button.bottom),
    );
    assert!(
        u32::from(pill.0) + u32::from(pill.1) + u32::from(pill.2) < 3 * 128,
        "{what}: the pill of {undo:?} {pill:?} is light, under white text"
    );
}

fn areas_model(localizer: &Localizer) -> PreferencesModel {
    let mut model = model(localizer);
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes.insert(1, (1920, 1080));
    model.monitor_sizes.insert(2, (1920, 1080));
    model.focused_output = Some(1);
    model.workspace_layout_rows = (1..=2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Floating,
        })
        .collect();
    model
}

/// The session refuses to move the window 11 and moves any other.
fn refuse_terminal(change: PreferencesChange) -> Result<(), ChangeFailure> {
    match change {
        PreferencesChange::MoveWindowToArea { window, .. }
        | PreferencesChange::MoveWindowToMonitor { window, .. }
            if window == WindowId::new(11) =>
        {
            Err(ChangeFailure::Rejected("refused".into()))
        }
        _ => Ok(()),
    }
}

const DESTINATIONS: [&str; 4] = ["Right", "Area 2", "Left", "Area 1"];

/// A move that works says so in the plain toast; a move of two windows the session refuses for
/// one says so in the failure toast. Each is a centered round card with a white-text undo.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_window_move_shows_a_centered_round_toast_with_a_white_undo() {
    assert_move_toasts(None);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_window_move_shows_a_round_toast_in_the_light_theme() {
    assert_move_toasts(Some(SchemeChoice::Light));
}

/// `scheme` pins the theme of the window; without one it follows the system.
fn assert_move_toasts(scheme: Option<SchemeChoice>) {
    let _scheme = scheme.map(platform::notice_test_scheme);
    let localizer = Localizer::with_locale("pt-BR");
    let destinations: Vec<String> = DESTINATIONS.iter().map(|name| (*name).to_owned()).collect();

    let mut model = areas_model(&localizer);
    // With the setting on, its default, the page goes to the area of the moved window, and the
    // list no longer holds the other one.
    model.general.follow_space_thrown_windows = false;
    let adapter = open_host(
        model,
        OpenWindows::Listed(vec![
            common::window(10, "Firefox", 1),
            common::window(11, "Terminal", 1),
        ]),
        Rc::new(refuse_terminal),
    );
    let window = open_section(&adapter, SectionId::Session);
    let row = wait_until(TIMEOUT, || combo(window, |name| name.contains("Firefox")))
        .expect("the window row has its destination pop-up");
    if scheme == Some(SchemeChoice::Light) {
        // The title bar, clear of the name of the application and the caption buttons.
        let frame = frame(window);
        let x = i32::midpoint(frame.left, frame.right);
        let light = |(red, green, blue): (u8, u8, u8)| {
            u32::from(red) + u32::from(green) + u32::from(blue) > 3 * 128
        };
        wait_until(TIMEOUT, || {
            light(pixel(x, frame.top + px(window, 6))).then_some(())
        })
        .expect("the window took the light theme");
    }
    pick(&row, &destinations).expect("a destination is picked");
    assert_move_toast(window, &localizer, Level::Info, "a move");

    wait_until(TIMEOUT, || combo(window, |name| name.contains("Terminal")))
        .expect("the window rows show");
    assert_eq!(select_rows(window), 2, "both window rows are selected");
    let selected = localizer.text("ui-areas-move-selected-to");
    let bar = wait_until(TIMEOUT, || combo(window, |name| name == selected))
        .unwrap_or_else(|| panic!("the selection bar offers {selected:?}"));
    pick(&bar, &destinations).expect("a destination is picked for the selection");
    assert_move_toast(window, &localizer, Level::Failure, "a move with a failure");
}

/// With "adjust each side" on, the "distance on each side" strip stands over its fields.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_each_side_strip_sits_over_its_fields() {
    let localizer = Localizer::with_locale("pt-BR");
    let adapter = open_host(
        model(&localizer),
        OpenWindows::Unsupported,
        Rc::new(|_| Ok(())),
    );
    let window = open_section(&adapter, SectionId::Spacing);
    let top_label = localizer.text(ControlId::PaddingTop.label_id());
    let sides = localizer.text("ui-label-padding-sides");
    let strip = localizer.text("ui-label-padding-each-side");
    seek(window, &sides, None).unwrap_or_else(|| panic!("{sides:?} shows"));
    assert!(
        common::uia::toggle_named_switch(window, &sides),
        "turn {sides:?} on"
    );
    let strip_rect = seek(window, &strip, Some(TEXT))
        .unwrap_or_else(|| panic!("{strip:?} shows once each side is adjusted"));
    let top = seek(window, &top_label, Some(TEXT))
        .unwrap_or_else(|| panic!("the field {top_label:?} shows"));
    let strip_rect = rects(window, &strip, Some(TEXT))
        .into_iter()
        .next()
        .unwrap_or(strip_rect);
    assert!(
        strip_rect.bottom <= top.top + 1,
        "the strip {strip_rect:?} is not over the field {top_label:?} {top:?}"
    );
    assert!(
        dip(window, (strip_rect.left - top.left).abs()) <= 4.0,
        "the strip {strip_rect:?} does not start where its field {top:?} does"
    );
}

/// The line above "About and diagnostics" keeps the core's distance to that row, its thickness
/// and its inset, in the translucent line colour. UI Automation gives the row as it is painted,
/// without the margin WinUI keeps around it, so the core's distances apply as they are.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_sidebar_line_stands_above_about_in_the_core_geometry() {
    let localizer = Localizer::with_locale("pt-BR");
    let adapter = open_host(
        model(&localizer),
        OpenWindows::Unsupported,
        Rc::new(|_| Ok(())),
    );
    let window = open_section(&adapter, SectionId::Application);
    let about = SectionId::About.title(&localizer);
    let row = seek(window, &about, Some(LIST_ITEM)).expect("the About row shows");
    let drawn = DrawnValues::for_design(Design::Windows);
    let line = drawn.sidebar_separator;
    let above = RECT {
        top: row.top - px(window, line.gap_above),
        bottom: row.top,
        ..row
    };
    // The pane's backdrop is not one flat colour: each pixel is compared with the top of its column.
    // Windows scales and fades a window in, so the line is read once two copies agree.
    let mut painted = Vec::new();
    let mut last = Vec::new();
    let shot = wait_until(TIMEOUT, || {
        let shot = grab(above);
        painted = (0..shot.len())
            .filter(|&y| !near(shot[y][shot[y].len() / 2], shot[0][shot[y].len() / 2], 8))
            .collect();
        let still = shot == last;
        last.clone_from(&shot);
        (still && !painted.is_empty()).then_some(shot)
    })
    .unwrap_or_else(|| panic!("no line is painted in {above:?}, above {row:?}"));
    let inked: Vec<usize> = (0..shot[0].len())
        .filter(|&x| !near(shot[painted[0]][x], shot[0][x], 8))
        .collect();
    let (paper, ink) = (
        shot[0][shot[0].len() / 2],
        shot[painted[0]][shot[0].len() / 2],
    );
    eprintln!(
        "sidebar line raw: row {row:?}, band {above:?}, painted rows {painted:?}, columns {:?} to {:?}, paper {paper:?}, ink {ink:?}",
        inked.first(),
        inked.last()
    );
    let close = |found: usize, wanted: u32| {
        (i32::try_from(found).unwrap_or(i32::MAX) - px(window, wanted)).abs() <= 1
    };
    assert_eq!(
        painted.len(),
        usize::try_from(px(window, line.thickness)).unwrap_or(0),
        "the thickness of the line, painted at {painted:?}"
    );
    assert!(
        close(shot.len() - 1 - painted[painted.len() - 1], line.gap_below),
        "the space under the line, painted at {painted:?} of {}",
        shot.len()
    );
    let inset = drawn.sidebar_item.padding.inline;
    assert!(
        close(inked[0], inset) && close(shot[0].len() - 1 - inked[inked.len() - 1], inset),
        "the line runs from {} to {} of {}, not {inset} px in from each end",
        inked[0],
        inked[inked.len() - 1],
        shot[0].len()
    );
    assert!(
        [false, true].into_iter().any(|dark| {
            let (alpha, line) = Win32Translation::line(dark);
            let over = |under: u8, ink: u8| {
                let (under, ink, alpha) = (u32::from(under), u32::from(ink), u32::from(alpha));
                ((under * (255 - alpha) + ink * alpha + 127) / 255) as u8
            };
            let line = bgr(line);
            near(
                ink,
                (
                    over(paper.0, line.0),
                    over(paper.1, line.1),
                    over(paper.2, line.2),
                ),
                3,
            )
        }),
        "the line {ink:?} is not the core line over {paper:?}"
    );
}

/// Every part of the hint on how to reorder the cycle shows inside the area the page gives it: over
/// the card beside the cycle, and under the cycle in a narrow window. The sentence breaks its lines
/// there and none of it is cut.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_reorder_hint_shows_whole_over_the_card() {
    assert_reorder_hint_is_whole(false);
}

/// The window has the narrow width only on a narrow work area: a person cannot change its width.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_reorder_hint_shows_whole_under_the_cycle_in_a_narrow_window() {
    let _narrow = common::work_area::narrow_work_area();
    assert_reorder_hint_is_whole(true);
}

fn assert_reorder_hint_is_whole(narrow: bool) {
    let localizer = Localizer::with_locale("en");
    let adapter = open_host(
        model(&localizer),
        OpenWindows::Unsupported,
        Rc::new(|_| Ok(())),
    );
    let window = open_section(&adapter, SectionId::Layouts);
    let cycle = localizer.text("ui-section-layouts-cycle");
    let parts = [
        localizer.text("ui-layouts-reorder-hint-before-alt"),
        localizer.text("ui-key-alt"),
        "\u{2191}".to_owned(),
        "\u{2193}".to_owned(),
        localizer.text("ui-layouts-reorder-hint-after-down"),
    ];
    let mut raw = String::new();
    let whole = common::uia::scroll_until(window, TIMEOUT, |automation, root| {
        let page = frame(window);
        let cycle = rects_in(automation, root, &cycle, Some(LIST))?;
        let mut shown = Vec::new();
        for part in &parts {
            shown.extend(
                rects_in(automation, root, part, Some(TEXT))?
                    .first()
                    .copied(),
            );
        }
        // The picture is the first part of the card and as wide as the card inside its padding.
        let picture = rects_in(automation, root, "", Some(IMAGE))?
            .into_iter()
            .find(|image| cycle.first().is_some_and(|cycle| image.left > cycle.right));
        raw = format!("window {page:?}, cycle {cycle:?}, picture {picture:?}, parts {shown:?}");
        let missing = windows::core::Error::empty;
        let cycle = cycle.first().ok_or_else(missing)?;
        let first = shown.first().ok_or_else(missing)?;
        let area = if narrow {
            // The list stands inside the border of its card, the hint does not.
            RECT {
                left: cycle.left - px(window, 1),
                top: cycle.bottom,
                right: cycle.right + px(window, 1),
                bottom: page.bottom,
            }
        } else {
            let picture = picture.ok_or_else(missing)?;
            RECT {
                left: cycle.right,
                top: page.top,
                right: picture.right + (picture.left - first.left),
                bottom: picture.top,
            }
        };
        let inside = shown.iter().all(|part| {
            part.left >= area.left
                && part.top >= area.top
                && part.right <= area.right
                && part.bottom <= area.bottom
        });
        if inside && shown.len() == parts.len() {
            Ok(shown)
        } else {
            Err(missing())
        }
    });
    eprintln!("reorder hint raw, narrow {narrow}: {raw}");
    assert!(
        whole.is_some(),
        "a part of the hint {parts:?} is cut, narrow {narrow}: {raw}"
    );
}

/// The stepper named `name`: the text in its box and its buttons, each with whether it is on.
/// `text` is written into the box first, and then the button `press` is invoked.
fn stepper(
    window: HWND,
    name: &str,
    text: Option<&str>,
    press: Option<&str>,
) -> Option<(String, Vec<(String, bool)>)> {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries, one value set and one press over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut shown = None;
            let mut buttons = Vec::new();
            for index in 0..all.Length()? {
                let part = all.GetElement(index)?;
                let kind = part.CurrentControlType()?.0;
                let called = String::from_utf16_lossy(&part.CurrentName()?);
                if kind == EDIT && called == name {
                    let value = part
                        .GetCurrentPattern(UIA_ValuePatternId)?
                        .cast::<IUIAutomationValuePattern>()?;
                    if let Some(text) = text {
                        value.SetValue(&windows::core::BSTR::from(text))?;
                    }
                    shown = Some(String::from_utf16_lossy(&value.CurrentValue()?));
                } else if kind == BUTTON
                    && String::from_utf16_lossy(&part.CurrentHelpText()?) == name
                {
                    if press == Some(called.as_str()) {
                        part.GetCurrentPattern(UIA_InvokePatternId)?
                            .cast::<IUIAutomationInvokePattern>()?
                            .Invoke()?;
                    }
                    let rect = part.CurrentBoundingRectangle()?;
                    if rect.right > rect.left && rect.bottom > rect.top {
                        buttons.push((called, part.CurrentIsEnabled()?.as_bool()));
                    }
                }
            }
            shown
                .map(|shown| (shown, buttons))
                .ok_or_else(windows::core::Error::empty)
        }
    })
}

/// How many buttons show inside the element named `name`.
fn buttons_in(window: HWND, name: &str) -> Option<usize> {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let named = root.FindFirst(
                TreeScope_Descendants,
                &common::uia::named_condition(automation, name)?,
            )?;
            let parts = named.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut shown = 0;
            for index in 0..parts.Length()? {
                let part = parts.GetElement(index)?;
                let rect = part.CurrentBoundingRectangle()?;
                shown +=
                    usize::from(part.CurrentControlType()?.0 == BUTTON && rect.right > rect.left);
            }
            Ok(shown)
        }
    })
}

/// The two numbers the core declares steppers stand between minus and plus; a press steps from
/// the text in the box, confirmed or not, and a plain number shows no button.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_steppers_of_the_layouts_page_show_their_buttons() {
    let localizer = Localizer::with_locale("en");
    let adapter = open_host(
        model(&localizer),
        OpenWindows::Unsupported,
        Rc::new(|_| Ok(())),
    );
    let window = open_section(&adapter, SectionId::Layouts);
    let sample = localizer.text("ui-layouts-sample-windows");
    for name in [sample.clone(), localizer.text("ui-label-main-pane-count")] {
        let (text, buttons) = wait_until(TIMEOUT, || stepper(window, &name, None, None))
            .unwrap_or_else(|| panic!("the number {name:?} shows"));
        eprintln!("stepper raw: {name:?} text {text:?}, buttons {buttons:?}");
        let signs: Vec<_> = buttons.iter().map(|(sign, _)| sign.as_str()).collect();
        assert_eq!(signs, ["\u{2212}", "+"], "{name:?}");
    }
    let plain = localizer.text("ui-label-window-resize-interval");
    let buttons = wait_until(TIMEOUT, || buttons_in(window, &plain))
        .unwrap_or_else(|| panic!("the number {plain:?} shows"));
    assert_eq!(buttons, 0, "a plain number has no button");

    let becomes = |text: &str| {
        wait_until(TIMEOUT, || {
            stepper(window, &sample, None, None).filter(|(shown, _)| shown == text)
        })
        .unwrap_or_else(|| panic!("the box shows {text}"))
    };
    stepper(window, &sample, Some("3"), None).expect("the box takes a text");
    becomes("3");
    stepper(window, &sample, None, Some("+")).expect("plus takes a press");
    becomes("4");
    stepper(window, &sample, Some("3"), None).expect("the box takes a text");
    becomes("3");
    stepper(window, &sample, None, Some("\u{2212}")).expect("minus takes a press");
    becomes("2");
}

/// The search box's text, set through its value pattern.
fn search(window: HWND, placeholder: &str, text: &str) -> bool {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries and one value set over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentControlType()?.0 == EDIT
                    && element
                        .CurrentName()
                        .map(|name| String::from_utf16_lossy(&name))?
                        == placeholder
                {
                    let _ = element.SetFocus();
                    element
                        .GetCurrentPattern(UIA_ValuePatternId)?
                        .cast::<IUIAutomationValuePattern>()?
                        .SetValue(&windows::core::BSTR::from(text))?;
                    return Ok(true);
                }
            }
            Ok(false)
        }
    })
    .unwrap_or(false)
}

/// Presses Return in the foreground window so `AutoSuggestBox` submits the marked hit.
fn press_return(window: HWND) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_RETURN,
    };
    if !common::uia::bring_to_foreground(window) {
        return false;
    }
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_RETURN,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_RETURN,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    // SAFETY: `inputs` lives for the synchronous call.
    unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) as usize == inputs.len() }
}

/// The names of the open list items that contain `part`.
fn suggestions(part: &str) -> Vec<String> {
    // SAFETY: the desktop window is always live.
    let desktop = unsafe { GetDesktopWindow() };
    with_uia(desktop, |automation, root| {
        // SAFETY: plain reads of the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut out = Vec::new();
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let name = element
                    .CurrentName()
                    .map(|name| String::from_utf16_lossy(&name))?;
                if element.CurrentControlType()?.0 == LIST_ITEM && name.contains(part) {
                    out.push(name);
                }
            }
            Ok(out)
        }
    })
    .unwrap_or_default()
}

/// With two monitors the layouts page shows its monitor note whole at each width, "Where to
/// use" once, and searching the one-layout-per-monitor option focuses its switch.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn two_monitors_show_the_note_whole_one_where_to_use_and_find_the_arrangement() {
    let _live = crate::common::uia::live_window();
    let localizer = Localizer::with_locale("pt-BR");
    let mut two = model(&localizer);
    two.outputs = vec!["DISPLAY1".into(), "DISPLAY2".into()];
    let arrangement = localizer.text(ControlId::Arrangement.label_id());
    let notes = [
        localizer.text("ui-tooltip-independent-per-output"),
        localizer.text("ui-tooltip-independent-per-output-on"),
    ];
    let where_title = localizer.text("ui-layouts-where-title");

    let mut measured = Vec::new();
    let adapter = open_host(two, OpenWindows::Unsupported, Rc::new(|_| Ok(())));
    for compact in [false, true] {
        let _area = compact.then(common::work_area::narrow_work_area);
        let window = open_section(&adapter, SectionId::Layouts);
        let what = if compact { "narrow" } else { "wide" };
        let note = notes
            .iter()
            .find_map(|note| seek(window, note, Some(TEXT)))
            .unwrap_or_else(|| panic!("{what}: the monitor note shows"));
        let window_frame = frame(window);
        assert!(
            note.left >= window_frame.left && note.right <= window_frame.right,
            "{what}: the note {note:?} is cut by the window {window_frame:?}"
        );
        // The text's own width: the TextBlock may stretch past its last glyph.
        let paper = pixel(note.right - 1, note.top);
        let inked = (note.left..note.right)
            .rev()
            .find(|&x| (note.top..note.bottom).any(|y| !near(pixel(x, y), paper, 24)))
            .map_or(0, |x| x + 1 - note.left);
        measured.push((note, inked));
        let shown = with_uia(window, |automation, root| {
            // SAFETY: plain reads of the live UI Automation tree under `root`.
            unsafe {
                let all = root.FindAll(
                    TreeScope_Descendants,
                    &common::uia::named_condition(automation, &where_title)?,
                )?;
                let mut count = 0;
                for index in 0..all.Length()? {
                    if all.GetElement(index)?.CurrentControlType()?.0 == TEXT {
                        count += 1;
                    }
                }
                Ok(count)
            }
        })
        .unwrap_or(0);
        assert_eq!(shown, 1, "{what}: {where_title:?} shows once");

        if !compact {
            let placeholder = localizer.text("ui-nav-search-placeholder");
            assert!(
                search(window, &placeholder, &arrangement),
                "type in the search"
            );
            let hit = wait_until(TIMEOUT, || {
                suggestions(&format!("{arrangement} \u{b7}"))
                    .into_iter()
                    .next()
            })
            .unwrap_or_else(|| panic!("the search suggests {arrangement:?}"));
            assert!(search(window, &placeholder, &hit), "choose {hit:?}");
            assert!(press_return(window), "submit {hit:?}");
            let focused = || {
                with_uia(window, |automation, _| {
                    // SAFETY: reads the element that has the keyboard focus.
                    unsafe {
                        let focused = automation.GetFocusedElement()?;
                        Ok((
                            String::from_utf16_lossy(&focused.CurrentName()?),
                            focused.CurrentControlType()?.0,
                            focused.GetCurrentPattern(UIA_TogglePatternId).is_ok(),
                        ))
                    }
                })
            };
            wait_until(TIMEOUT, || {
                focused().filter(|(name, _, toggles)| *toggles && name.contains(&arrangement))
            })
            .unwrap_or_else(|| {
                panic!(
                    "choosing {hit:?} focuses the {arrangement:?} switch; the focus is on {:?}",
                    focused()
                )
            });
        }
    }
    let ((wide, wide_ink), (narrow, narrow_ink)) = (measured[0], measured[1]);
    let line = wide.bottom - wide.top;
    // The height of a line is rounded to physical pixels, so two lines can miss twice one by a
    // pixel: a line and a half tells them from one line.
    // Narrow, the note wraps onto more lines, or its one line shows every glyph it shows wide.
    assert!(
        2 * (narrow.bottom - narrow.top) >= 3 * line || (narrow_ink - wide_ink).abs() <= 2,
        "the narrow note {narrow:?} inks {narrow_ink} px of one line against {wide_ink} px of \
         the wide one {wide:?}: it is clipped"
    );
}

/// The rows of the organization card of the layouts page keep the card's inner padding: the
/// folder row's title starts that far in from the card's drawn edge, once, not twice.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_organization_card_rows_keep_the_card_padding() {
    let localizer = Localizer::with_locale("pt-BR");
    let mut licensed = model(&localizer);
    // The folder row of the reader's layouts shows only where custom layouts are offered.
    licensed.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let adapter = open_host(licensed, OpenWindows::Unsupported, Rc::new(|_| Ok(())));
    let window = open_section(&adapter, SectionId::Layouts);
    let title = localizer.text("ui-layouts-folder-label");
    let title_rect =
        seek(window, &title, Some(TEXT)).unwrap_or_else(|| panic!("the row {title:?} shows"));
    let inset = DrawnValues::for_design(Design::Windows)
        .look_box(Look::FormRow)
        .expect("a form row has its box")
        .padding_inline;
    // The card's edge: left from the title, along the row just above its glyphs, until the
    // fill there ends. A dark card's fill is the page's within the tolerance, so the walk may
    // end at the page's start instead, the page padding further out.
    let y = title_rect.top - 1;
    let fill = pixel(title_rect.left - 1, y);
    let farthest = title_rect.left - px(window, 4 * inset);
    let mut edge = title_rect.left - 1;
    while edge > farthest && near(pixel(edge - 1, y), fill, 4) {
        edge -= 1;
    }
    assert!(
        edge > farthest,
        "the card {fill:?} left of {title_rect:?} shows its edge"
    );
    let gap = dip(window, title_rect.left - edge);
    let page = DrawnValues::for_design(Design::Windows).page_padding;
    assert!(
        [inset, page + inset]
            .into_iter()
            .any(|want| (gap - f64::from(want)).abs() <= 2.0),
        "the row {title:?} {title_rect:?} starts {gap} dip in from the edge at x {edge} \
         (fill {fill:?}, beyond {:?}), not {inset} from the card nor {} from the page",
        pixel(edge - 1, y),
        page + inset
    );
}
