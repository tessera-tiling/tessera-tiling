// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card as a second window of the WinUI shell: borderless, click-through, topmost
//! (`WindowVisuals::overlay`), shown without taking the focus and closed when its time is up.
//! The core decides where it goes (`fit_card` on the work area the root hands over); this module
//! turns that into a window position and size and draws the card with the core's metrics.

use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudCard, HudColor};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color as Role, ColorScheme, ColorSpec, Measure};
use tessera_ui_tables::windows::{ContrastTheme, Win32Translation};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;
use windows_reactor::{
    AutomationLiveSetting, Border, Button, Color, Component, ComponentContext, ComponentTimer,
    CornerRadius, EncodedImage, FontWeight, Grid, HorizontalAlignment, Image, KeyedView,
    Orientation, StackPanel, Stretch, TextBlock, TextWrapping, Thickness, VerticalAlignment, View,
    ViewContext, WindowVisuals,
};

use super::stage::{Monitor, Stage};
use crate::render::text::text_size;
use crate::render::{miniature_svg, sign_svg};
use crate::util::{scale_dpi, to_logical};

/// The spaces that start a title with a sign, as wide as the sign and its gap: only the first line
/// of the title moves aside.
fn sign_room(card: &HudCard) -> String {
    let mut left = f64::from(card.sign + card.sign_gap) / f64::from(card.title_font_size);
    let mut room = String::new();
    // Each space is a fixed part of the font size, whatever the face.
    for (space, parts) in [('\u{2003}', 1.0), ('\u{2002}', 2.0), ('\u{2006}', 6.0)] {
        while left * parts >= 0.99 {
            room.push(space);
            left -= 1.0 / parts;
        }
    }
    room
}

/// What one card shows and where it goes, resolved on the owner thread.
pub(crate) struct HudShow {
    pub(crate) press: tessera_ui::hud::HudPress,
    name: String,
    title: String,
    detail: Option<String>,
    /// The miniature of the layout the card shows, drawn as an SVG image.
    thumbnail: Option<String>,
    /// The icon of Tessera: on the corner of the thumbnail, or beside the text without one.
    mark: Option<&'static [u8]>,
    /// Whether the icon beside the text stands at its top.
    mark_at_top: bool,
    /// The sign of a warning or a failure, drawn as an SVG image before the title, and how far it
    /// stands below the top of the title: in the middle of its first line.
    sign: Option<(Level, String, f64)>,
    /// What starts the title: the room of the sign, if there is one.
    lead: String,
    /// The width the text wraps at, in logical pixels.
    text_width: u32,
    card: HudCard,
    /// The contrast theme that was on when the card opened.
    contrast: Option<ContrastTheme>,
    /// The card on the desktop: left, top, width, height in device pixels.
    bounds: (i32, i32, i32, i32),
    buttons: Vec<String>,
    speak: bool,
    timeout: Duration,
    /// Tells two cards apart: a window compares inputs by it. The caller counts the cards.
    pub(crate) seq: u64,
    /// The layered alpha of the card's latest frame, applied once the window exists.
    pub(crate) alpha: Arc<std::sync::atomic::AtomicU8>,
}

/// The input of the HUD window: the card on screen.
#[derive(Clone)]
pub(crate) struct HudInput(pub(crate) Option<Arc<HudShow>>);

impl PartialEq for HudInput {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref().map(|show| show.seq) == other.0.as_ref().map(|show| show.seq)
    }
}

/// The appearance the miniature is drawn for: dark, like the card, or that of the window colour of
/// the contrast theme.
fn picture_scheme(contrast: Option<ContrastTheme>) -> ColorScheme {
    if contrast.is_none_or(ContrastTheme::is_dark) {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    }
}

/// The card `parts` declare, placed on the monitor that holds `area`. `None` when there is no
/// area (the surface picks no screen of its own) or the core finds the card does not fit.
pub(crate) fn plan_show(
    parts: &HudParts<'_>,
    content: (String, Vec<String>, bool),
    localizer: &Localizer,
    drawn: &DrawnValues,
    contrast: Option<ContrastTheme>,
    area: Option<Rect>,
    timeout: Duration,
) -> Option<HudShow> {
    let (name, buttons, speak) = content;
    let card = drawn.hud;
    let say = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let title = say(parts.title);
    let detail = parts.detail.map(say);
    let stage = pick_stage(area?)?;
    let thumbnail = parts
        .thumbnail
        .and_then(|node| node.miniature.as_ref())
        .and_then(|miniature| {
            miniature_svg(
                miniature,
                drawn,
                picture_scheme(contrast),
                f64::from(card.thumbnail_width),
                f64::from(card.thumbnail_height()),
            )
        });
    let sign = parts
        .sign()
        .map(|level| (level, sign_picture(level, &card, contrast)));
    // Lengths of the text are logical, as its font sizes are.
    let device = |logical: u32| scale_dpi(logical, stage.dpi);
    let room = to_logical(
        u32::try_from(stage.text_room(&card, thumbnail.is_some())).unwrap_or(0),
        stage.dpi,
    );
    let block = |text: &str, size: u32, weight: u16| {
        text.split('\n').fold((0, 0), |(wide, high), line| {
            let (width, height) = text_size(line, size, weight.into(), room);
            // WinUI may give a glyph a fraction more than GDI does.
            let width = (width + width / 50 + 2).min(room);
            (wide.max(width), high + height)
        })
    };
    let title_weight = card.title_font_weight.css();
    let lead = sign.as_ref().map_or_else(String::new, |_| sign_room(&card));
    let sign = sign.map(|(level, picture)| {
        let line = text_size(&lead, card.title_font_size, title_weight.into(), room).1;
        (level, picture, card.sign_top(f64::from(line)))
    });
    let (title_w, title_h) = block(
        &format!("{lead}{title}"),
        card.title_font_size,
        title_weight,
    );
    let (detail_w, detail_h) = detail.as_deref().map_or((0, 0), |text| {
        block(text, card.detail_font_size, card.detail_font_weight.css())
    });
    let button_width = buttons
        .iter()
        .map(|label| block(label, card.title_font_size, title_weight).0 + 40)
        .max()
        .unwrap_or(0);
    let button_height = buttons.len() as u32 * 40;
    let text_width = title_w.max(detail_w).max(button_width);
    let frame = stage.card(
        &card,
        thumbnail.is_some(),
        (
            device(text_width),
            device(title_h + detail_h + button_height),
        ),
    )?;
    let mark = if thumbnail.is_some() {
        card.thumbnail_mark
    } else {
        card.mark
    };
    Some(HudShow {
        name,
        title,
        detail,
        thumbnail,
        mark: crate::app_icon::frame_for(device(mark).unsigned_abs()),
        mark_at_top: card.mark_at_top(title_h + detail_h + button_height),
        sign,
        lead,
        text_width,
        card,
        contrast,
        buttons,
        speak,
        bounds: (
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
        ),
        timeout,
        seq: 0,
        press: Default::default(),
        alpha: Arc::new(std::sync::atomic::AtomicU8::new(u8::MAX)),
    })
}

/// Composes the shown card window titled `title` at `opacity` (`0.0..=1.0`) through its layered
/// alpha. Nothing happens while no such window is on screen.
pub(crate) fn set_opacity(title: &str, opacity: f64) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
        WS_EX_LAYERED,
    };
    let Some(hwnd) = card_window(title) else {
        return;
    };
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    // SAFETY: `hwnd` is this process's card window; the style and alpha calls only change how
    // the desktop composes it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style & WS_EX_LAYERED.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        }
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
    }
}

/// Whether the whole title of `hwnd` is `title`.
fn has_title(hwnd: windows::Win32::Foundation::HWND, title: &[u16]) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::InternalGetWindowText;
    // The closing zero, and one unit more: a longer title is not cut to an equal one.
    let mut text = vec![0u16; title.len() + 2];
    // Read without a message: `GetWindowTextW` waits on the thread of a window of this
    // process, which may itself be waiting on this one.
    // SAFETY: a plain query into a buffer that outlives the call.
    let len = unsafe { InternalGetWindowText(hwnd, &mut text) }.max(0) as usize;
    text[..len] == *title
}

/// The visible window of this process titled `title`: the card on screen.
fn card_window(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };
    struct Search {
        title: Vec<u16>,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` carries the `Search` of `card_window`, alive through the call.
        let search = unsafe { &mut *(param.0 as *mut Search) };
        // SAFETY: plain queries about the window being enumerated.
        let matches = unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut process));
            process == GetCurrentProcessId()
                && has_title(hwnd, &search.title)
                && IsWindowVisible(hwnd).as_bool()
        };
        if matches {
            search.found = Some(hwnd);
            false.into()
        } else {
            true.into()
        }
    }
    if title.is_empty() {
        return None;
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: None,
    };
    // SAFETY: `visit` only touches the `Search` behind `lparam`, which outlives the enumeration.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM((&raw mut search) as isize));
    }
    search.found
}

/// The corner in device pixels and the frame in 96-dpi lengths of a toolkit window that `fit`
/// places on the work `area` the root hands over. `None` when no monitor holds the area.
pub fn window_within(
    area: Rect,
    fit: impl FnOnce(Rect) -> Option<Rect>,
) -> Option<(tessera_core::geometry::Point, Rect)> {
    pick_stage(area)?.window(fit)
}

/// The monitor stage of the work `area`.
fn pick_stage(work_area: Rect) -> Option<Stage> {
    let mut monitors: Vec<Monitor> = Vec::new();
    // SAFETY: `collect_monitor` only pushes into `monitors`, which outlives the enumeration.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&raw mut monitors as isize),
        );
    }
    Stage::within(work_area, &monitors)
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _clip: *mut RECT,
    list: LPARAM,
) -> BOOL {
    if let Some(found) = report(monitor) {
        // SAFETY: `list` is the `&mut Vec<Monitor>` `pick_stage` passes, alive for the call.
        let list = unsafe { &mut *(list.0 as *mut Vec<Monitor>) };
        list.push(found);
    }
    true.into()
}

/// `monitor` as the stage sees it; `None` when the system cannot report it.
fn report(monitor: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;
    let (mut dpi_x, mut dpi_y) = (0, 0);
    // SAFETY: out-pointers.
    let dpi = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) }
        .map_or(0, |()| dpi_x);
    let screen = Rect::new(
        info.rcMonitor.left,
        info.rcMonitor.top,
        u32::try_from(info.rcMonitor.right - info.rcMonitor.left).ok()?,
        u32::try_from(info.rcMonitor.bottom - info.rcMonitor.top).ok()?,
    )?;
    Some(Monitor {
        screen,
        dpi,
        primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
    })
}

/// The colour a role of the card names, in the HUD's dark palette.
fn hud_color(spec: ColorSpec) -> HudColor {
    if !matches!(
        spec.role,
        Role::Overlay
            | Role::OnOverlay
            | Role::OverlayAccent
            | Role::Accent
            | Role::Warning
            | Role::Danger
    ) {
        unreachable!("the HUD does not name {:?}", spec.role);
    }
    of_bgr(
        tessera_ui_tables::windows::Win32Translation::role(spec.role, true),
        spec.alpha,
    )
}

/// `bgr` as Windows writes a colour (`0x00BBGGRR`), at `alpha_percent`.
const fn of_bgr(bgr: u32, alpha_percent: u8) -> HudColor {
    HudColor {
        red: (bgr & 0xff) as u8,
        green: (bgr >> 8 & 0xff) as u8,
        blue: (bgr >> 16 & 0xff) as u8,
        alpha_percent,
    }
}

/// The colour of a text or a line of the card. A contrast theme gives its own, whole: the person
/// chose it.
fn ink(spec: ColorSpec, contrast: Option<ContrastTheme>) -> HudColor {
    contrast.map_or_else(
        || hud_color(spec),
        |theme| of_bgr(theme.ink(spec.role), 100),
    )
}

/// The colour of the ground of the card, from the contrast theme like [`ink`].
fn ground(spec: ColorSpec, contrast: Option<ContrastTheme>) -> HudColor {
    contrast.map_or_else(|| hud_color(spec), |theme| of_bgr(theme.fill(spec), 100))
}

/// The sign of `level`, in the colours the card has now.
fn sign_picture(level: Level, card: &HudCard, contrast: Option<ContrastTheme>) -> String {
    sign_svg(card, level, &|spec| {
        if spec.role == card.background.role {
            ground(spec, contrast)
        } else {
            ink(spec, contrast)
        }
    })
}

/// The icon of Tessera in a square of `side`.
fn mark_image(frame: &'static [u8], side: u32) -> Image {
    Image::new()
        .automation_id("BrandMark")
        .source_data(EncodedImage::from_static(frame))
        .width(f64::from(side))
        .height(f64::from(side))
        .stretch(Stretch::Uniform)
        .horizontal_alignment(HorizontalAlignment::Left)
        .vertical_alignment(VerticalAlignment::Top)
}

fn brush(color: HudColor) -> Color {
    let alpha = (u32::from(color.alpha_percent.min(100)) * 255 + 50) / 100;
    Color::argb(alpha as u8, color.red, color.green, color.blue)
}

fn card_style(style: isize, buttons: bool) -> isize {
    use windows::Win32::UI::WindowsAndMessaging::{WS_EX_NOACTIVATE, WS_EX_TRANSPARENT};
    let style = style | WS_EX_NOACTIVATE.0 as isize;
    let mask = WS_EX_TRANSPARENT.0 as isize;
    if buttons { style & !mask } else { style | mask }
}

/// The timer that closes the window when the card's time is up; an empty input has none.
fn expiry(input: &HudInput, context: &ComponentContext<HudWindow>) -> Option<ComponentTimer> {
    let timeout = input
        .0
        .as_ref()
        .map_or(Duration::from_millis(1), |show| show.timeout);
    (timeout != Duration::MAX).then(|| context.set_timeout(timeout, Message::Expired))
}

/// The window of one card.
pub(crate) struct HudWindow {
    shown: Option<Arc<HudShow>>,
    /// The time left on the card; dropping it cancels the close.
    _timer: Option<ComponentTimer>,
    /// Applies the card's alpha right after the window opens.
    _present: ComponentTimer,
}

pub(crate) enum Message {
    /// The card's time is up.
    Expired,
    /// The card's window is open: compose it with the latest alpha.
    Present,
    Press(u64, usize),
}

impl Component for HudWindow {
    type Input = HudInput;
    type Message = Message;

    fn create(input: &HudInput, context: &ComponentContext<Self>) -> Self {
        Self {
            shown: input.0.clone(),
            _timer: expiry(input, context),
            _present: context.set_timeout(Duration::ZERO, Message::Present),
        }
    }

    fn input_changed(&mut self, input: &HudInput, context: &ComponentContext<Self>) {
        self.shown = input.0.clone();
        self._timer = expiry(input, context);
        self._present = context.set_timeout(Duration::ZERO, Message::Present);
        if input.0.is_none() {
            // The card was taken down: the window goes with it.
            let _ = context.close_window();
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Press(seq, index) => {
                if let Some(show) = &self.shown
                    && show.seq == seq
                    && show.press.activate_button(index)
                {
                    let _ = context.close_window();
                }
            }
            Message::Expired => {
                let _ = context.close_window();
            }
            // The window now exists: compose it with the frame the fade reached meanwhile.
            Message::Present => {
                if let Some(show) = &self.shown {
                    if let Some(hwnd) = card_window(&show.name) {
                        use windows::Win32::UI::WindowsAndMessaging::{
                            GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST,
                            SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                            SetWindowLongPtrW, SetWindowPos,
                        };
                        // SAFETY: the handle belongs to this process's overlay.
                        unsafe {
                            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            SetWindowLongPtrW(
                                hwnd,
                                GWL_EXSTYLE,
                                card_style(style, show.press.enabled()),
                            );
                            // Windows can put the window of a process in the background under the
                            // one in use. There it answers a request for the topmost place with
                            // success and does nothing, so the card first goes above the windows
                            // that are not topmost.
                            for place in [HWND_NOTOPMOST, HWND_TOPMOST] {
                                let _ = SetWindowPos(
                                    hwnd,
                                    Some(place),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                                );
                            }
                        }
                    }
                    let alpha = show.alpha.load(std::sync::atomic::Ordering::SeqCst);
                    set_opacity(&show.name, f64::from(alpha) / 255.0);
                }
            }
        }
    }

    fn view(&self, _input: &HudInput, context: &mut ViewContext<Self>) -> View {
        let Some(show) = &self.shown else {
            return StackPanel::new().into();
        };
        let card = &show.card;
        context.window_title(show.name.clone());
        context.window_visuals(
            WindowVisuals::new()
                .overlay(show.bounds.0, show.bounds.1, show.bounds.2, show.bounds.3)
                .always_on_top(true)
                .minimizable(false),
        );
        let text = ink(card.text, show.contrast);
        let detail = ink(card.detail, show.contrast);
        // The outline lies inside the card: the padding gives it its room.
        let border = f64::from(card.border_width);
        let title_size = f64::from(card.title_font_size);
        let mut title = vec![KeyedView::new(
            "words",
            TextBlock::new()
                // The spaces that make room for the sign are not read.
                .automation_name(&show.title)
                .text(format!("{}{}", show.lead, show.title))
                .text_wrapping(TextWrapping::Wrap)
                .font_size(title_size)
                .font_weight(
                    FontWeight::new(card.title_font_weight.css()).unwrap_or(FontWeight::NORMAL),
                )
                .foreground(brush(text)),
        )];
        if let Some((level, svg, above)) = &show.sign {
            let side = f64::from(card.sign);
            title.push(KeyedView::new(
                "sign",
                Image::new()
                    .automation_id(format!("{level:?}"))
                    .source_svg(EncodedImage::new(svg.clone().into_bytes()))
                    .width(side)
                    .height(side)
                    .stretch(Stretch::Uniform)
                    .horizontal_alignment(HorizontalAlignment::Left)
                    .vertical_alignment(VerticalAlignment::Top)
                    .margin(Thickness::new(0.0, *above, 0.0, 0.0)),
            ));
        }
        // A reader hears who speaks and how bad the news is with the text.
        let mut lines = vec![KeyedView::new(
            "title",
            Border::new()
                .automation_name(&show.name)
                .automation_live_setting(if show.speak {
                    AutomationLiveSetting::Polite
                } else {
                    AutomationLiveSetting::Off
                })
                .content(Grid::new().keyed_children(title)),
        )];
        if let Some(line) = &show.detail {
            lines.push(KeyedView::new(
                "detail",
                TextBlock::new()
                    .text(line.clone())
                    .text_wrapping(TextWrapping::Wrap)
                    .font_size(f64::from(card.detail_font_size))
                    .font_weight(
                        FontWeight::new(card.detail_font_weight.css())
                            .unwrap_or(FontWeight::NORMAL),
                    )
                    .foreground(brush(detail)),
            ));
        }
        let seq = show.seq;
        let least = f64::from(Win32Translation.metric(Measure::MinTarget));
        for (index, label) in show.buttons.iter().enumerate() {
            lines.push(KeyedView::new(
                format!("action-{index}"),
                Button::new()
                    .min_width(least)
                    .min_height(least)
                    .automation_name(label)
                    .content(TextBlock::new().text(label.clone()))
                    .on_click(context.callback(move |()| Message::Press(seq, index))),
            ));
        }
        let mut row = vec![];
        if let Some(svg) = &show.thumbnail {
            let mut picture = vec![KeyedView::new(
                "layout",
                Image::new()
                    .source_svg(EncodedImage::new(svg.clone().into_bytes()))
                    .stretch(Stretch::Uniform),
            )];
            if let Some(frame) = show.mark {
                let out = -f64::from(card.thumbnail_mark_offset);
                picture.push(KeyedView::new(
                    "mark",
                    mark_image(frame, card.thumbnail_mark)
                        .margin(Thickness::new(out, out, 0.0, 0.0)),
                ));
            }
            row.push(KeyedView::new(
                "thumbnail",
                Grid::new()
                    .width(f64::from(card.thumbnail_width))
                    .height(f64::from(card.thumbnail_height()))
                    .vertical_alignment(VerticalAlignment::Center)
                    .keyed_children(picture),
            ));
        } else if let Some(frame) = show.mark {
            let place = if show.mark_at_top {
                VerticalAlignment::Top
            } else {
                VerticalAlignment::Center
            };
            row.push(KeyedView::new(
                "mark",
                mark_image(frame, card.mark).vertical_alignment(place),
            ));
        }
        row.push(KeyedView::new(
            "lines",
            StackPanel::new()
                .max_width(f64::from(show.text_width))
                .vertical_alignment(VerticalAlignment::Center)
                .keyed_children(lines),
        ));
        Border::new()
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .vertical_alignment(VerticalAlignment::Stretch)
            .corner_radius(CornerRadius::uniform(f64::from(card.radius)))
            .background(brush(ground(card.background, show.contrast)))
            .border_brush(brush(text))
            .border_thickness(Thickness::uniform(border))
            .padding(Thickness::new(
                f64::from(card.padding_left) - border,
                f64::from(card.padding_top) - border,
                f64::from(card.padding_right) - border,
                f64::from(card.padding_bottom) - border,
            ))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .vertical_alignment(VerticalAlignment::Center)
                    .spacing(f64::from(card.spacing))
                    .keyed_children(row),
            )
            .into()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
        WS_EX_NOACTIVATE, WS_OVERLAPPED, WS_POPUP,
    };
    use windows::core::{HSTRING, w};

    #[test]
    fn a_button_only_changes_pointer_transparency() {
        use windows::Win32::UI::WindowsAndMessaging::{WS_EX_NOACTIVATE, WS_EX_TRANSPARENT};
        let passive = super::card_style(0, false);
        let active = super::card_style(passive, true);
        assert_ne!(active & WS_EX_NOACTIVATE.0 as isize, 0);
        assert_eq!(active & WS_EX_TRANSPARENT.0 as isize, 0);
        assert_eq!(passive ^ active, WS_EX_TRANSPARENT.0 as isize);
    }

    /// A theme with a white window: its colours stand in no table of Tessera.
    #[test]
    fn a_contrast_theme_gives_the_card_its_colours() {
        use super::{ColorScheme, Level, ground, hud_color, ink, of_bgr, picture_scheme};
        let theme = tessera_ui_tables::windows::ContrastTheme {
            window: 0x00FA_FFFF,
            window_text: 0x0003_0201,
            highlight: 0x0075_2D10,
            highlight_text: 0x00FF_FFFE,
            gray_text: 0x0000_7F00,
        };
        let normal = tessera_ui::hud::HUD_CARD;
        let card = normal.with_more_contrast();
        assert_eq!(
            ground(card.background, Some(theme)),
            of_bgr(theme.window, 100)
        );
        for spec in [card.text, card.detail] {
            assert_eq!(ink(spec, Some(theme)), of_bgr(theme.window_text, 100));
        }
        assert_eq!(picture_scheme(Some(theme)), ColorScheme::Light);
        for (level, own) in [
            (Level::Warning, "rgb(252,225,0)"),
            (Level::Failure, "rgb(255,153,164)"),
        ] {
            assert!(super::sign_picture(level, &normal, None).contains(own));
            let sign = super::sign_picture(level, &card, Some(theme));
            assert!(sign.contains("rgb(1,2,3)") && sign.contains("rgb(255,255,250)"));
        }

        assert_eq!(
            ground(normal.background, None),
            hud_color(normal.background)
        );
        assert_eq!(ink(normal.detail, None), hud_color(normal.detail));
        assert_eq!(picture_scheme(None), ColorScheme::Dark);
    }

    #[test]
    fn the_title_starts_where_the_sign_and_its_gap_end() {
        let card = tessera_ui::hud::HUD_CARD;
        let (size, weight) = (card.title_font_size, card.title_font_weight.css().into());
        let room = crate::render::text::text_width(&super::sign_room(&card), size, weight);
        assert!(room.abs_diff(card.sign + card.sign_gap) <= 1, "{room}");
    }

    #[test]
    fn a_card_is_found_by_its_whole_name_however_long_it_is() {
        // The last unit stands past the 512 the lookup once read; the emoji takes two units.
        // The name alone: without a desktop to show it, Windows calls no window visible.
        let name = format!("{}\u{1f600}!", "a very long announcement ".repeat(40));
        // SAFETY: a plain top-level `STATIC` window owned by this thread.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                &HSTRING::from(&name),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
        }
        .expect("a window of this thread");
        let units: Vec<u16> = name.encode_utf16().collect();
        let whole = super::has_title(window, &units);
        let shorter = super::has_title(window, &units[..units.len() - 1]);
        // SAFETY: the window belongs to this thread.
        let _ = unsafe { DestroyWindow(window) };
        assert!(whole);
        assert!(!shorter, "a longer title is not the name");
    }

    #[test]
    fn finding_the_card_waits_on_no_thread_of_this_process() {
        let (made, window_made) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // A top-level window whose thread waits without pumping messages.
        let owner = std::thread::spawn(move || {
            // SAFETY: a plain top-level `STATIC` window owned by this thread.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!("busy"),
                    WS_OVERLAPPED,
                    0,
                    0,
                    10,
                    10,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a window of this thread");
            made.send(()).expect("the test waits");
            let _ = released.recv();
            let mut message = MSG::default();
            // SAFETY: drains this thread's queue (and a message another thread sent) into `message`.
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {}
            // SAFETY: the window belongs to this thread.
            let _ = unsafe { DestroyWindow(window) };
        });
        window_made.recv().expect("the window is made");

        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(super::card_window("card").is_some());
        });
        let answered = finished.recv_timeout(Duration::from_secs(5));
        release.send(()).expect("the owner waits");
        owner.join().expect("the owner ends");
        assert!(
            answered.is_ok(),
            "the search waited on the thread of a window it read"
        );
    }
}
