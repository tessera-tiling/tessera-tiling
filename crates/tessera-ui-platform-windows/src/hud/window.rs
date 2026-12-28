// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card as a second window of the WinUI shell: borderless, click-through, topmost
//! (`WindowVisuals::overlay`), shown without taking the focus and closed when its time is up.
//! The core decides where it goes (`fit_card` on the work area the root hands over); this module
//! turns that into a window position and size and draws the card with the core's metrics.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::hud::{HUD_BUTTON, HudCard};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui_tables::windows::{ContrastTheme, Win32Translation};
use windows_reactor::{
    AutomationLiveSetting, Border, Button, Component, ComponentContext, ComponentTimer,
    CornerRadius, EncodedImage, FontWeight, Grid, HorizontalAlignment, Image, KeyedView,
    Orientation, ResourceOverrides, StackPanel, Stretch, TextBlock, TextWrapping, Thickness,
    VerticalAlignment, View, ViewContext, WindowBackdrop, WindowTheme, WindowVisuals,
};

use super::colors::{brush, ground, ink, picture_scheme, sign_picture};
use super::overlay::{card_style, card_window, set_opacity, shape_card};
use crate::render::miniature_svg;
use crate::render::text::text_size;
use crate::util::{scale_dpi, to_logical};
use monitor::pick_stage;

mod monitor;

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
struct Comparison {
    frames: Option<tessera_ui::preview::artwork::PreparedSwap<EncodedImage>>,
    captions: [String; 2],
    names: [String; 2],
    descriptions: [String; 2],
    width: u32,
    direction: TextDirection,
    reduced: bool,
}

fn encode_frame(frame: tessera_ui::preview::artwork::PaintedFrame) -> Option<EncodedImage> {
    let image = frame.pixels;
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(
            &mut bytes,
            image.width.try_into().ok()?,
            image.height.try_into().ok()?,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&image.rgba)
            .ok()?;
    }
    Some(EncodedImage::new(bytes))
}

fn comparison_of(
    parts: &tessera_ui::toolkit::hud::HudComparisonParts<'_>,
    localizer: &Localizer,
    drawn: &DrawnValues,
    room: u32,
    dpi: u32,
) -> Comparison {
    use tessera_ui::EnvironmentAppearance;
    let say = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let description = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.accessible_name
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let reduced =
        crate::appearance::WindowsEnvironmentAppearance::default().prefers_reduced_motion();
    let width = tessera_ui::hud::swap_picture_width(room).unwrap_or(0);
    let height = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
    let frames = parts
        .now
        .miniature
        .as_ref()
        .zip(parts.suggested.miniature.as_ref())
        .and_then(|(now, suggested)| {
            let width = u32::try_from(scale_dpi(width, dpi)).ok()?;
            let height = u32::try_from(scale_dpi(height, dpi)).ok()?;
            tessera_ui::preview::artwork::PreparedSwap::for_hud(
                now,
                suggested,
                drawn,
                (width, height),
                true,
                reduced,
            )
        })
        .and_then(|frames| frames.map(encode_frame));
    Comparison {
        frames,
        captions: [say(parts.now_caption), say(parts.suggested_caption)],
        names: [say(parts.now_name), say(parts.suggested_name)],
        descriptions: [description(parts.now), description(parts.suggested)],
        width,
        direction: localizer.text_direction(),
        reduced,
    }
}

/// What one card shows and where it goes, resolved on the owner thread.
pub(crate) struct HudShow {
    pub(crate) press: tessera_ui::hud::HudPress,
    name: String,
    title: String,
    detail: Option<String>,
    /// The miniature of the layout the card shows, drawn as an SVG image.
    thumbnail: Option<String>,
    comparison: Option<Comparison>,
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
    pub(crate) deadline: Option<Instant>,
    /// Tells two cards apart: the caller counts the cards.
    pub(crate) seq: u64,
    /// The layered alpha of the card's latest frame, applied once the window exists.
    pub(crate) alpha: Arc<std::sync::atomic::AtomicU8>,
}

/// The input of the HUD window: the card on screen.
#[derive(Clone)]
pub(crate) struct HudInput(pub(crate) Option<Arc<HudShow>>);

impl PartialEq for HudInput {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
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
    let room = if parts.comparison.is_some() {
        stage.swap_text_room(&card)
    } else {
        to_logical(
            u32::try_from(stage.text_room(&card, thumbnail.is_some())).unwrap_or(0),
            stage.dpi,
        )
    };
    let comparison = parts
        .comparison
        .as_ref()
        .map(|parts| comparison_of(parts, localizer, drawn, room, stage.dpi));
    let block_in = |text: &str, size: u32, weight: u16, room: u32| {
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
    let block = |text: &str, size: u32, weight: u16| block_in(text, size, weight, room);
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
    let comparison_height = comparison.as_ref().map_or(0, |comparison| {
        if comparison.frames.is_none() {
            return 0;
        }
        let image =
            (f64::from(comparison.width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
        let caption = comparison
            .captions
            .iter()
            .map(|text| {
                block_in(
                    text,
                    card.detail_font_size,
                    card.detail_font_weight.css(),
                    comparison.width,
                )
                .1
            })
            .max()
            .unwrap_or(0);
        let names = comparison
            .names
            .iter()
            .map(|text| {
                block_in(
                    text,
                    card.title_font_size,
                    card.title_font_weight.css(),
                    comparison.width,
                )
                .1
            })
            .max()
            .unwrap_or(0);
        image + caption + names + gap
    });
    let gaps = gap * (usize::from(detail.is_some()) + buttons.len()) as u32;
    let text_width = if comparison.is_some() {
        room
    } else {
        title_w.max(detail_w).max(button_width)
    };
    let height = title_h + detail_h + button_height + gaps + comparison_height;
    let frame = if comparison.is_some() {
        stage.swap_card(&card, height)?
    } else {
        stage.card(
            &card,
            thumbnail.is_some(),
            (device(text_width), device(height)),
        )?
    };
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
        comparison,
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
        deadline: Instant::now().checked_add(timeout),
        seq: 0,
        press: Default::default(),
        alpha: Arc::new(std::sync::atomic::AtomicU8::new(u8::MAX)),
    })
}
pub(crate) struct RefreshHandle {
    sender: std::sync::mpsc::Sender<(u64, Rect)>,
    generation: Arc<std::sync::atomic::AtomicU64>,
}

impl RefreshHandle {
    pub(crate) fn place(&self, area: Rect) {
        let revision = self
            .generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        let _ = self.sender.send((revision, area));
    }
}
impl Drop for RefreshHandle {
    fn drop(&mut self) {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

pub(crate) struct RefreshSource {
    pub(crate) tree: tessera_ui::toolkit::component::Tree,
    pub(crate) content: (String, Vec<String>, bool),
    pub(crate) localizer: Arc<Localizer>,
    pub(crate) drawn: DrawnValues,
    pub(crate) press: tessera_ui::hud::HudPress,
    pub(crate) alpha: Arc<std::sync::atomic::AtomicU8>,
    pub(crate) seq: u64,
    pub(crate) deadline: Option<Instant>,
}

fn display_state(
    area: Rect,
) -> (
    Option<super::stage::Stage>,
    Option<ContrastTheme>,
    tessera_ui::toolkit::names::ColorScheme,
    bool,
    [u8; 3],
) {
    use tessera_ui::EnvironmentAppearance;
    let appearance = crate::appearance::WindowsEnvironmentAppearance::default();
    let scheme = appearance.color_scheme();
    (
        pick_stage(area),
        crate::appearance::contrast_theme(),
        scheme,
        appearance.prefers_reduced_motion(),
        crate::appearance::system_raw_accent(scheme.is_dark()),
    )
}

pub(crate) fn refresh_worker(source: RefreshSource, initial: Rect) -> RefreshHandle {
    let (sender, receiver) = std::sync::mpsc::channel();
    let generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let worker_generation = Arc::clone(&generation);
    let initial_state = display_state(initial);
    std::thread::spawn(move || {
        use std::sync::atomic::Ordering;
        use std::sync::mpsc::RecvTimeoutError;
        let mut area = initial;
        let mut state = initial_state;
        let mut revision = 0;
        loop {
            if source
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                break;
            }
            match receiver.recv_timeout(Duration::from_millis(250)) {
                Ok((next, next_area)) => {
                    revision = next;
                    area = next_area;
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let next = display_state(area);
                    if next == state {
                        continue;
                    }
                    let Ok(_) = worker_generation.compare_exchange(
                        revision,
                        revision + 1,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) else {
                        continue;
                    };
                    revision += 1;
                }
            }
            if worker_generation.load(Ordering::Acquire) != revision {
                continue;
            }
            state = display_state(area);
            let Some(parts) = HudParts::of(&source.tree) else {
                break;
            };
            let appearance = crate::appearance::WindowsEnvironmentAppearance::default();
            let timeout = source.deadline.map_or(Duration::MAX, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            let Some(mut card) = plan_show(
                &parts,
                source.content.clone(),
                &source.localizer,
                &source.drawn.for_notice(&appearance),
                crate::appearance::contrast_theme(),
                Some(area),
                timeout,
            ) else {
                continue;
            };
            card.seq = source.seq;
            card.deadline = source.deadline;
            card.press = source.press.clone();
            card.alpha = Arc::clone(&source.alpha);
            crate::shell::refresh_hud(card, Arc::clone(&worker_generation), revision);
        }
    });
    RefreshHandle { sender, generation }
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

/// Arms the native timer for the expiry the HUD declares.
pub(super) fn expiry<C: Component<Message = Message>>(
    input: &HudInput,
    context: &ComponentContext<C>,
) -> Option<ComponentTimer> {
    let timeout = match &input.0 {
        Some(show) => show
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now())),
        None => tessera_ui::hud::expiry_after(None),
    };
    timeout.map(|timeout| context.set_timeout(timeout, Message::Expired))
}

/// The window of one card.
pub(crate) struct HudWindow {
    shown: Option<Arc<HudShow>>,
    /// The time left on the card; dropping it cancels the close.
    _timer: Option<ComponentTimer>,
    /// Applies the card's alpha right after the window opens.
    _present: ComponentTimer,
    started: Instant,
    animation: Option<ComponentTimer>,
}

pub(crate) enum Message {
    /// The card's time is up.
    Expired,
    /// The card's window is open: compose it with the latest alpha.
    Present,
    Animate,
    Press(u64, usize),
}

impl Component for HudWindow {
    type Input = HudInput;
    type Message = Message;

    fn create(input: &HudInput, context: &ComponentContext<Self>) -> Self {
        Self {
            shown: input.0.clone(),
            _timer: expiry(input, context),
            started: Instant::now(),
            animation: input
                .0
                .as_ref()
                .and_then(|show| show.comparison.as_ref())
                .and_then(|comparison| {
                    comparison
                        .frames
                        .as_ref()
                        .filter(|_| !comparison.reduced)
                        .map(|frames| {
                            context.set_timeout(
                                Duration::from_millis(u64::from(frames.frame_ms)),
                                Message::Animate,
                            )
                        })
                }),
            _present: context.set_timeout(Duration::ZERO, Message::Present),
        }
    }

    fn input_changed(&mut self, input: &HudInput, context: &ComponentContext<Self>) {
        let same_card = self
            .shown
            .as_ref()
            .zip(input.0.as_ref())
            .is_some_and(|(old, new)| old.seq == new.seq);
        self.shown = input.0.clone();
        self._timer = expiry(input, context);
        self._present = context.set_timeout(Duration::ZERO, Message::Present);
        if !same_card {
            self.started = Instant::now();
        }
        self.animation = input
            .0
            .as_ref()
            .and_then(|show| show.comparison.as_ref())
            .and_then(|comparison| {
                comparison
                    .frames
                    .as_ref()
                    .filter(|_| !comparison.reduced)
                    .map(|frames| {
                        context.set_timeout(
                            Duration::from_millis(u64::from(frames.frame_ms)),
                            Message::Animate,
                        )
                    })
            });
        if input.0.is_none() {
            // The card was taken down: the window goes with it.
            let _ = context.close_window();
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Animate => {
                let mut clock = tessera_ui::hud::SwapContentTimeline::new(false);
                clock.advance(self.started.elapsed());
                self.animation = self
                    .shown
                    .as_ref()
                    .and_then(|show| show.comparison.as_ref())
                    .and_then(|comparison| {
                        comparison
                            .frames
                            .as_ref()
                            .filter(|_| clock.needs_frame())
                            .map(|frames| {
                                context.set_timeout(
                                    Duration::from_millis(u64::from(frames.frame_ms)),
                                    Message::Animate,
                                )
                            })
                    });
            }
            Message::Press(seq, index) => {
                if let Some(show) = &self.shown
                    && show.seq == seq
                    && show.press.activate_button(index)
                {
                    self.animation = None;
                    let _ = context.close_window();
                    // The badge has a window of its own, which goes with the card.
                    crate::shell::hide_hud();
                }
            }
            Message::Expired => {
                self.animation = None;
                let _ = context.close_window();
            }
            // The window now exists: compose it with the frame the fade reached meanwhile.
            Message::Present => {
                if let Some(show) = &self.shown {
                    if let Some(hwnd) = card_window(&show.name) {
                        super::focus_guard::keep_inactive_under_pointer(hwnd);
                        shape_card(hwnd, show.press.enabled().then_some(show.card.radius));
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
        if let Some(comparison) = &show.comparison
            && let Some(frames) = &comparison.frames
        {
            let mut clock = tessera_ui::hud::SwapContentTimeline::new(comparison.reduced);
            clock.advance(self.started.elapsed());
            let pair = frames.at(clock.elapsed_ms());
            let column = |index: usize| {
                StackPanel::new()
                    .width(f64::from(comparison.width))
                    .keyed_children(vec![
                        KeyedView::new(
                            "image",
                            Image::new()
                                .automation_name(&comparison.descriptions[index])
                                .source_data(pair[index].clone())
                                .width(f64::from(comparison.width))
                                .height(
                                    f64::from(comparison.width)
                                        * tessera_ui::hud::SWAP_PICTURE_ASPECT,
                                )
                                .stretch(Stretch::Uniform),
                        ),
                        KeyedView::new(
                            "caption",
                            TextBlock::new()
                                .text(comparison.captions[index].clone())
                                .text_wrapping(TextWrapping::Wrap)
                                .font_size(f64::from(card.detail_font_size))
                                .foreground(brush(detail)),
                        ),
                        KeyedView::new(
                            "name",
                            TextBlock::new()
                                .text(comparison.names[index].clone())
                                .text_wrapping(TextWrapping::Wrap)
                                .font_size(f64::from(card.title_font_size))
                                .foreground(brush(text)),
                        ),
                    ])
            };
            let arrow = TextBlock::new()
                .text(tessera_ui::hud::swap_arrow(comparison.direction))
                .width(f64::from(tessera_ui::hud::SWAP_ARROW_WIDTH))
                .foreground(brush(detail));
            let order = if comparison.direction == TextDirection::Rtl {
                [1, 0]
            } else {
                [0, 1]
            };
            lines.push(KeyedView::new(
                "comparison",
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(tessera_ui::hud::SWAP_PICTURE_GAP))
                    .keyed_children(vec![
                        KeyedView::new("first", column(order[0])),
                        KeyedView::new("arrow", arrow),
                        KeyedView::new("second", column(order[1])),
                    ]),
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
            .padding(if show.comparison.is_some() {
                Thickness::new(
                    f64::from(tessera_ui::hud::SWAP_CARD_PADDING_X) - border,
                    f64::from(tessera_ui::hud::SWAP_CARD_PADDING_TOP) - border,
                    f64::from(tessera_ui::hud::SWAP_CARD_PADDING_X) - border,
                    f64::from(tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM) - border,
                )
            } else {
                Thickness::new(
                    f64::from(card.padding_left) - border,
                    f64::from(card.padding_top) - border,
                    f64::from(card.padding_right) - border,
                    f64::from(card.padding_bottom) - border,
                )
            })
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
