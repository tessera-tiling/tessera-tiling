// SPDX-License-Identifier: GPL-3.0-or-later
//! The custom-layout command fits below its tabs inside the painted card.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::extension::Feature;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HDC, ReleaseDC, SRCCOPY, SelectObject,
    UpdateWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowRect, PostMessageW, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SetWindowPos, WINDOW_STYLE, WM_CLOSE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

use crate::common::uia::{self, largest_live_named, named_element, process_window, wait_until};

#[test]
fn layout_command_has_its_own_line_at_1120() {
    check_command(1120, |_| {}, |_| ()).unwrap();
}

#[test]
fn layout_command_has_its_own_line_at_430() {
    check_command(430, |_| {}, |_| ()).unwrap();
}

/// The window may move after it is first measured: the card is read where the window is now.
#[test]
fn layout_command_is_read_where_a_moved_window_is() {
    check_command(430, move_aside, |_| ()).unwrap();
}

/// Something over the window must not read as a layout defect.
#[test]
fn layout_command_reports_a_covered_capture() {
    let reason = check_command(430, |_| {}, Cover::over).unwrap_err();
    assert!(reason.contains("contaminated capture"), "{reason}");
}

/// Moves the window right by its own width, so no point of its old frame stays inside it.
fn move_aside(window: HWND) {
    let mut bounds = RECT::default();
    // SAFETY: reads and moves the Preferences window opened by this test.
    unsafe {
        GetWindowRect(window, &mut bounds).expect("window bounds");
        SetWindowPos(
            window,
            None,
            bounds.left + (bounds.right - bounds.left),
            bounds.top,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .expect("the window moves");
    }
}

fn check_command<G>(
    width: i32,
    after_first_measure: impl FnOnce(HWND),
    before_capture: impl FnOnce(RECT) -> G,
) -> Result<(), String> {
    let _live = uia::live_window();
    let _area = (width == 430).then(crate::common::work_area::narrow_work_area);
    // The window is as wide as asked, or as a narrower work area lets it be.
    let width = width.min(crate::common::work_area::primary_work_area().width() as i32);
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.features = [Feature::CUSTOM_LAYOUTS].into_iter().collect();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    let wait = Duration::from_secs(15);
    let window = wait_until(wait, process_window).expect("Layouts window appears");
    assert!(uia::bring_to_foreground(window), "show the Layouts window");
    wait_until(wait, || {
        let frame = visible_frame(window)?;
        (uia::dip(window, frame.right - frame.left).round() as i32 == width).then_some(frame)
    })
    .unwrap_or_else(|| {
        panic!(
            "expected {width} DIP, visible frame: {:?}",
            visible_frame(window)
        )
    });
    after_first_measure(window);
    let copy_name = localizer.text(tessera_i18n::ids::UI_LAYOUTS_CLI_COPY);
    // The frame is read with the elements, so the card is scanned in the geometry they have now.
    let mut outside = None;
    let (frame, title, command, copy, tabs_bottom) =
        uia::scroll_until(window, wait, |automation, root| {
            // SAFETY: reads bounds of the live window's automation elements.
            unsafe {
                let title = largest_live_named(automation, root, "JS Studio")?
                    .CurrentBoundingRectangle()?;
                let command = largest_live_named(automation, root, "tessera layout new my-layout")?
                    .CurrentBoundingRectangle()?;
                let copy =
                    named_element(automation, root, &copy_name)?.CurrentBoundingRectangle()?;
                let mut bottom = i32::MIN;
                for tab in ["New", "Check", "Watch"] {
                    bottom = bottom.max(
                        named_element(automation, root, tab)?
                            .CurrentBoundingRectangle()?
                            .bottom,
                    );
                }
                let frame = visible_frame(window).ok_or_else(|| {
                    windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
                })?;
                if title.left <= frame.left
                    || title.right > frame.right
                    || title.top <= frame.top
                    || title.bottom > frame.bottom
                {
                    outside = Some((frame, title));
                    return Err(windows::Win32::Foundation::E_FAIL.into());
                }
                Ok((frame, title, command, copy, bottom))
            }
        })
        .unwrap_or_else(|| {
            panic!(
                "the {width} DIP command area is visible; last title outside its window \
                 (frame, title): {outside:?}: {}",
                uia::tree_dump(window)
            )
        });
    assert!(
        command.top >= tabs_bottom && copy.top >= tabs_bottom,
        "{width} DIP: the command and Copy share the tabs' line"
    );
    let card = {
        let _held = before_capture(title);
        let own = capture(window, true);
        let screen = capture(window, false);
        check_card(&own, &screen, frame, title, [command, copy])
    };
    eprintln!(
        "{width} DIP: card={card:?}; tabs_bottom={tabs_bottom}; command={command:?}; copy={copy:?}"
    );
    // SAFETY: only close the Preferences window opened by this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }
        .expect("the close is posted");
    wait_until(Duration::from_secs(30), || {
        (process_window() != Some(window)).then_some(())
    })
    .expect("window closes");
    card.map(drop)
        .map_err(|reason| format!("{width} DIP: {reason}"))
}

fn visible_frame(window: HWND) -> Option<RECT> {
    let mut bounds = RECT::default();
    // SAFETY: DWM writes one RECT to the valid out pointer.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut bounds).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some(bounds)
}

/// The colors of one capture of the window's rectangle, in screen coordinates.
struct Image {
    area: RECT,
    pixels: Vec<u32>,
}

impl Image {
    fn at(&self, x: i32, y: i32) -> Option<u32> {
        let inside = (self.area.left..self.area.right).contains(&x)
            && (self.area.top..self.area.bottom).contains(&y);
        let index = (y - self.area.top) * (self.area.right - self.area.left) + x - self.area.left;
        inside.then(|| self.pixels[index as usize] & 0x00ff_ffff)
    }

    /// The colors of row `y` between `from` and `to` as `first x:color` runs.
    fn runs(&self, y: i32, from: i32, to: i32) -> Vec<String> {
        let mut last = None;
        (from..to)
            .filter_map(|x| {
                let pixel = self.at(x, y);
                (std::mem::replace(&mut last, pixel) != pixel)
                    .then(|| format!("{x}:{:06x}", pixel.unwrap_or_default()))
            })
            .collect()
    }
}

/// What the composed screen shows inside the window's rectangle (`own` false), or what the
/// window draws by itself, whatever is over it (`own` true).
fn capture(window: HWND, own: bool) -> Image {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
    }
    // SAFETY: reads the live window and the screen into a bitmap owned and freed here.
    unsafe {
        let mut area = RECT::default();
        GetWindowRect(window, &mut area).expect("window bounds");
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap =
            CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("DIB");
        let dc = CreateCompatibleDC(None);
        assert!(!dc.is_invalid() && !bits.is_null(), "capture bitmap");
        let old = SelectObject(dc, bitmap.into());
        let copied = if own {
            // PW_RENDERFULLCONTENT: composed WinUI content included.
            PrintWindow(window, dc, 2) != 0
        } else {
            let screen = GetDC(None);
            let copied = BitBlt(
                dc,
                0,
                0,
                width,
                height,
                Some(screen),
                area.left,
                area.top,
                SRCCOPY,
            )
            .is_ok();
            ReleaseDC(None, screen);
            copied
        };
        let pixels =
            std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        assert!(copied, "capture failed (own window: {own})");
        Image { area, pixels }
    }
}

/// Read the card fill just above the title, then follow it to the four painted edges. The fill
/// goes on while most of the lines `probes` pixels above and left of the sample still show it: a
/// card's edge ends it on all of them, a mark on one line does not. A line outside the card or the
/// image shows no fill, so the others must then agree.
fn painted_card(image: &Image, frame: RECT, title: RECT, probes: &[i32]) -> Result<RECT, String> {
    let (x, y) = (title.left - 1, title.top - 1);
    let fill = image
        .at(x, y)
        .ok_or_else(|| format!("sample ({x},{y}) outside the capture"))?;
    let inside = |x, y| {
        image.at(x, y).is_some_and(|pixel| {
            [0, 8, 16]
                .into_iter()
                .all(|shift| ((pixel >> shift) as u8).abs_diff((fill >> shift) as u8) <= 4)
        })
    };
    let most = |shown: usize| shown * 2 > probes.len();
    let in_row = |px| most(probes.iter().filter(|up| inside(px, y - **up)).count());
    let in_column = |py| most(probes.iter().filter(|back| inside(x - **back, py)).count());
    let left = (frame.left..x).rev().find(|&px| !in_row(px));
    let right = (x + 1..frame.right).find(|&px| !in_row(px));
    let top = (frame.top..y).rev().find(|&py| !in_column(py));
    let bottom = (y + 1..frame.bottom).find(|&py| !in_column(py));
    let missing = format!(
        "frame={frame:?} title={title:?} sample=({x},{y}) fill={fill:#x} edges left={left:?} \
         right={right:?} top={top:?} bottom={bottom:?}"
    );
    Ok(RECT {
        left: left.ok_or_else(|| missing.clone())? + 1,
        top: top.ok_or_else(|| missing.clone())? + 1,
        right: right.ok_or_else(|| missing.clone())?,
        bottom: bottom.ok_or(missing)?,
    })
}

/// The sample's own row and column: any change on them shows.
const ONE_LINE: &[i32] = &[0];
/// Three lines inside the card's padding, to tell an edge from a mark.
const EDGE_LINES: &[i32] = &[0, 3, 6];

/// Judges `controls` against the card the window draws. A screen that shows another card is a
/// contaminated capture: it fails as such and says nothing about the layout.
fn check_card(
    own: &Image,
    screen: &Image,
    frame: RECT,
    title: RECT,
    controls: [RECT; 2],
) -> Result<RECT, String> {
    let row = title.top - 1;
    // One line is the most sensitive reading of a difference between screen and window.
    let drawn = painted_card(own, frame, title, ONE_LINE);
    let shown = painted_card(screen, frame, title, ONE_LINE);
    let rows = || {
        format!(
            "row {row}: own {:?}; screen {:?}",
            own.runs(row, title.left - 17, title.right),
            screen.runs(row, title.left - 17, title.right)
        )
    };
    if drawn != shown {
        return Err(format!(
            "contaminated capture: screen {shown:?}, own window {drawn:?}; {}",
            rows()
        ));
    }
    let card = painted_card(own, frame, title, EDGE_LINES).map_err(|reason| {
        format!(
            "read the painted JS Studio card edges: {reason}; {}",
            rows()
        )
    })?;
    for rect in controls {
        if !(rect.left >= card.left
            && rect.right <= card.right
            && rect.right > rect.left
            && rect.top >= card.top
            && rect.bottom <= card.bottom
            && rect.bottom > rect.top)
        {
            return Err(format!(
                "{rect:?} is not inside the JS Studio card {card:?}; {}",
                rows()
            ));
        }
    }
    Ok(card)
}

/// A drawn card from x = 16 to `right`, with marked pixels at x = 41 on `marked` rows.
fn drawn_card(right: i32, marked: &[i32]) -> Image {
    let area = RECT {
        left: 0,
        top: 0,
        right: 460,
        bottom: 100,
    };
    let pixels = (0..area.bottom)
        .flat_map(|y| {
            (0..area.right).map(move |x| {
                if x == 41 && marked.contains(&y) {
                    0x696969
                } else if (16..right).contains(&x) && (10..90).contains(&y) {
                    0x2b2b2b
                } else {
                    0x202020
                }
            })
        })
        .collect();
    Image { area, pixels }
}

fn check_drawn(own: &Image, screen: &Image) -> Result<RECT, String> {
    let title = RECT {
        left: 28,
        top: 20,
        right: 90,
        bottom: 30,
    };
    let control = RECT {
        left: 28,
        top: 40,
        right: 200,
        bottom: 50,
    };
    check_card(own, screen, own.area, title, [control; 2])
}

/// A card that the window itself draws too narrow is a layout failure, not a capture one.
#[test]
fn a_narrow_drawn_card_fails_the_layout_check() {
    let image = drawn_card(41, &[]);
    let reason = check_drawn(&image, &image).unwrap_err();
    assert!(
        reason.contains("is not inside the JS Studio card"),
        "{reason}"
    );
}

#[test]
fn a_mark_on_the_sample_row_is_not_a_card_edge() {
    let image = drawn_card(414, &[19]);
    let card = check_drawn(&image, &image).unwrap();
    assert_eq!((card.left, card.right), (16, 414));
}

/// Title top 20: the lines read are rows 19, 16 and 13.
#[test]
fn a_drawn_break_on_two_of_the_lines_is_a_card_edge() {
    let image = drawn_card(414, &[19, 16]);
    let reason = check_drawn(&image, &image).unwrap_err();
    assert!(
        reason.contains("is not inside the JS Studio card"),
        "{reason}"
    );
}

#[test]
fn a_mark_only_on_the_screen_is_a_contaminated_capture() {
    let reason = check_drawn(&drawn_card(414, &[]), &drawn_card(414, &[19])).unwrap_err();
    assert!(reason.contains("contaminated capture"), "{reason}");
}

/// A black window of this test over part of the card's row, until dropped.
struct Cover(HWND);

impl Cover {
    fn over(title: RECT) -> Self {
        // SAFETY: creates and paints a static control owned by this thread.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!(""),
                // SS_BLACKRECT
                WS_POPUP | WS_VISIBLE | WINDOW_STYLE(4),
                title.left + 14,
                title.top - 4,
                8,
                8,
                None,
                None,
                None,
                None,
            )
            .expect("cover window");
            let _ = UpdateWindow(window);
            let _ = DwmFlush();
            Self(window)
        }
    }
}

impl Drop for Cover {
    fn drop(&mut self) {
        // SAFETY: the window was created by this thread.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
