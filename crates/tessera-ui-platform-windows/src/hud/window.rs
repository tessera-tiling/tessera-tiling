// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card as a second window of the WinUI shell: borderless, click-through, topmost
//! (`WindowVisuals::overlay`), shown without taking the focus and closed when its time is up.
//! The core decides where it goes (`fit_card` on the work area the root hands over); this module
//! turns that into a window position and size and draws the card with the core's metrics.

use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::hud::{HUD_BUTTON, HudCard};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui_tables::windows::{ContrastTheme, Win32Translation};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::MONITORINFOF_PRIMARY;
use windows::core::BOOL;
use windows_reactor::{
    AutomationLiveSetting, Border, Button, Component, ComponentContext, ComponentTimer,
    CornerRadius, EncodedImage, FontWeight, Grid, HorizontalAlignment, Image, KeyedView,
    Orientation, ResourceOverrides, StackPanel, Stretch, TextBlock, TextWrapping, Thickness,
    VerticalAlignment, View, ViewContext, WindowBackdrop, WindowTheme, WindowVisuals,
};

use super::colors::{brush, ground, ink, picture_scheme, sign_picture};
use super::overlay::{card_style, card_window, set_opacity};
use super::stage::{Monitor, Stage};
use crate::render::miniature_svg;
use crate::render::text::text_size;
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

/// The button of the core in the names WinUI reads. A contrast theme keeps its own colours.
fn button_look(card: &HudCard, contrast: Option<ContrastTheme>) -> ResourceOverrides {
    let border = f64::from(card.border_width);
    let side = f64::from(HUD_BUTTON.padding) - border;
    let shape = ResourceOverrides::new()
        .set("ButtonPadding", Thickness::new(side, 0.0, side, 0.0))
        .set("ButtonBorderThemeThickness", Thickness::uniform(border))
        .set(
            "ControlCornerRadius",
            CornerRadius::uniform(f64::from(HUD_BUTTON.radius)),
        );
    if contrast.is_some() {
        return shape;
    }
    [
        ("", HUD_BUTTON.fill),
        ("PointerOver", HUD_BUTTON.hover),
        ("Pressed", HUD_BUTTON.hover),
    ]
    .into_iter()
    .fold(shape, |look, (state, fill)| {
        look.set(
            format!("ButtonBackground{state}"),
            brush(ground(fill, None)),
        )
        .set(
            format!("ButtonForeground{state}"),
            brush(ink(HUD_BUTTON.text, None)),
        )
        .set(
            format!("ButtonBorderBrush{state}"),
            brush(ink(card.text, None)),
        )
    })
}

/// The window around a card, which the card stands in.
pub(super) struct Around {
    /// On the desktop, as the bounds of the card are written.
    pub(super) bounds: (i32, i32, i32, i32),
    /// The size of the card in logical pixels.
    pub(super) card: (u32, u32),
    /// The badge in this window, in logical pixels; `None` when the card has no place for it.
    pub(super) badge: Option<Rect>,
}

/// What one card shows and where it goes, resolved on the owner thread.
pub(crate) struct HudShow {
    pub(crate) press: tessera_ui::hud::HudPress,
    name: String,
    title: String,
    detail: Option<String>,
    /// The miniature of the layout the card shows, drawn as an SVG image.
    thumbnail: Option<String>,
    /// The window of the shadow and the badge around the card.
    pub(super) around: Option<Around>,
    /// The sign of a warning or a failure, drawn as an SVG image before the title, and how far it
    /// stands below the top of the title: in the middle of its first line.
    sign: Option<(Level, String, f64)>,
    /// What starts the title: the room of the sign, if there is one.
    lead: String,
    /// The space between two lines of the card, in logical pixels.
    gap: u32,
    /// The width the text wraps at, in logical pixels.
    text_width: u32,
    pub(super) card: HudCard,
    /// The contrast theme that was on when the card opened.
    contrast: Option<ContrastTheme>,
    /// The card's window on the desktop: left, top, width, height in device pixels.
    bounds: (i32, i32, i32, i32),
    /// The label of each button and its width in logical pixels.
    buttons: Vec<(String, u32)>,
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
            let (width, _) = text_size(line, size, weight.into(), room);
            // GDI rounds each line to whole pixels, and WinUI cuts a line that lacks a part of one:
            // the height is read at a larger size and rounded up.
            const FINE: u32 = 8;
            let high_at = room.saturating_mul(FINE);
            let height = text_size(line, size * FINE, weight.into(), high_at)
                .1
                .div_ceil(FINE);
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
    let label_weight = HUD_BUTTON.font_weight.css();
    let buttons: Vec<(String, u32)> = buttons
        .into_iter()
        .map(|label| {
            let words = block(&label, HUD_BUTTON.font_size, label_weight).0;
            (label, HUD_BUTTON.width(words, room))
        })
        .collect();
    let button_width = buttons.iter().map(|(_, width)| *width).max().unwrap_or(0);
    let button_height = buttons.len() as u32 * HUD_BUTTON.height;
    let gap = parts.gap.map_or(0, |gap| Win32Translation.spacing(gap));
    let gaps = gap * (usize::from(detail.is_some()) + buttons.len()) as u32;
    let text_width = title_w.max(detail_w).max(button_width);
    let frame = stage.card(
        &card,
        thumbnail.is_some(),
        (
            device(text_width),
            device(title_h + detail_h + button_height + gaps),
        ),
    )?;
    let inside = |device: i32| to_logical(device.unsigned_abs(), stage.dpi);
    let size = (
        inside(frame.right - frame.left),
        inside(frame.bottom - frame.top),
    );
    let (top, side, bottom) = card.shadow_room();
    let around = Rect::new(side as i32, top as i32, size.0, size.1).map(|place| Around {
        bounds: (
            frame.left - device(side),
            frame.top - device(top),
            frame.right - frame.left + 2 * device(side),
            frame.bottom - frame.top + device(top) + device(bottom),
        ),
        card: size,
        badge: card.badge(place, localizer.text_direction()),
    });
    Some(HudShow {
        name,
        title,
        detail,
        thumbnail,
        around,
        sign,
        lead,
        gap,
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

/// The corner in device pixels and the frame in 96-dpi lengths of a toolkit window that `fit`
/// places on the work `area` the root hands over. `None` when no monitor holds the area.
pub fn window_within(
    area: Rect,
    fit: impl FnOnce(Rect) -> Option<Rect>,
) -> Option<(tessera_core::geometry::Point, Rect)> {
    pick_stage(area)?.window(fit)
}

/// The window of the badge of the frame that `fit` places on `area`: left, top, width and height
/// in device pixels.
pub fn badge_within(
    area: Rect,
    direction: TextDirection,
    fit: impl FnOnce(Rect) -> Option<Rect>,
) -> Option<(i32, i32, i32, i32)> {
    let stage = pick_stage(area)?;
    let (corner, frame) = stage.window(|area| {
        let place = tessera_ui::hud::HUD_CARD.badge(fit(area)?, direction)?;
        let edge = super::badge_window::EDGE as i32;
        let side = super::badge_window::WINDOW;
        Rect::new(place.x() - edge, place.y() - edge, side, side)
    })?;
    let side = scale_dpi(frame.width(), stage.dpi);
    Some((corner.x, corner.y, side, side))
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

/// The timer that closes the window when the card's time is up; an empty input has none.
pub(super) fn expiry<C: Component<Message = Message>>(
    input: &HudInput,
    context: &ComponentContext<C>,
) -> Option<ComponentTimer> {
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
                    // The badge has a window of its own, which goes with the card.
                    crate::shell::hide_hud();
                }
            }
            Message::Expired => {
                let _ = context.close_window();
            }
            // The window now exists: compose it with the frame the fade reached meanwhile.
            Message::Present => {
                if let Some(show) = &self.shown {
                    if let Some(hwnd) = card_window(&show.name) {
                        super::focus_guard::keep_inactive_under_pointer(hwnd);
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
                .backdrop(WindowBackdrop::Clear)
                // The card is dark in both schemes, and so are the buttons on it.
                .theme(WindowTheme::Dark)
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
        for (index, (label, width)) in show.buttons.iter().enumerate() {
            lines.push(KeyedView::new(
                format!("action-{index}"),
                Button::new()
                    .width(f64::from(*width))
                    .height(f64::from(HUD_BUTTON.height))
                    .resource_overrides(button_look(card, show.contrast))
                    .automation_name(label)
                    .content(
                        TextBlock::new()
                            .text(label.clone())
                            .font_size(f64::from(HUD_BUTTON.font_size))
                            .font_weight(
                                FontWeight::new(HUD_BUTTON.font_weight.css())
                                    .unwrap_or(FontWeight::NORMAL),
                            ),
                    )
                    .on_click(context.callback(move |()| Message::Press(seq, index))),
            ));
        }
        let mut row = vec![];
        if let Some(svg) = &show.thumbnail {
            row.push(KeyedView::new(
                "thumbnail",
                Image::new()
                    .automation_id("Layout")
                    .source_svg(EncodedImage::new(svg.clone().into_bytes()))
                    .stretch(Stretch::Uniform)
                    .width(f64::from(card.thumbnail_width))
                    .height(f64::from(card.thumbnail_height()))
                    .vertical_alignment(VerticalAlignment::Center),
            ));
        }
        row.push(KeyedView::new(
            "lines",
            StackPanel::new()
                .max_width(f64::from(show.text_width))
                .spacing(f64::from(show.gap))
                .vertical_alignment(VerticalAlignment::Center)
                .keyed_children(lines),
        ));
        let body = Border::new()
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
            );
        body.into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_title_starts_where_the_sign_and_its_gap_end() {
        let card = tessera_ui::hud::HUD_CARD;
        let (size, weight) = (card.title_font_size, card.title_font_weight.css().into());
        let room = crate::render::text::text_width(&super::sign_room(&card), size, weight);
        assert!(room.abs_diff(card.sign + card.sign_gap) <= 1, "{room}");
    }
}
