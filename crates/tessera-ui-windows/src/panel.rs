// SPDX-License-Identifier: GPL-3.0-or-later
//! WinUI guide window on the existing shell.
#![cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use std::time::Duration;
use tessera_core::geometry::Rect;
use tessera_ui::panel::{Contrast, Panel, PanelEvent, PanelSurface, Picture, Scene};
use tessera_ui_platform_windows::hud::{PanelBadge, PanelBadgeInput, badge_within, window_within};
use tessera_ui_platform_windows::render::{SvgPainter, document};
use tessera_ui_tables::windows::ContrastTheme;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetActiveWindow, GetAsyncKeyState, INPUT, INPUT_MOUSE, SendInput, VK_CONTROL, VK_LBUTTON,
        VK_LWIN, VK_MBUTTON, VK_MENU, VK_RBUTTON, VK_RWIN, VK_SHIFT, VK_XBUTTON1, VK_XBUTTON2,
    },
    WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow},
};
use windows_reactor::{
    Border, Button, ButtonStyle, Canvas, Color, Component, ComponentContext, ComponentTimer,
    ElementRef, EncodedImage, FontWeight, HorizontalAlignment, Image, KeyEventInfo, RoutedCallback,
    ScreenPoint, ScrollBarVisibility, ScrollViewer, Stretch, TextAlignment, TextBlock,
    TextWrapping, Thickness, VerticalAlignment, View, ViewContext, WindowBackdrop, WindowVisuals,
};

use crate::peers::tree::badged;
use crate::preferences::svg::plan_badge;

#[cfg(test)]
mod observation;

const KEY: &str = "shortcuts";
const BADGE_KEY: &str = "shortcuts-badge";
#[derive(Clone)]
struct Input {
    scene: Scene,
    title: String,
    card_names: Vec<String>,
    result: Arc<AtomicU8>,
    area: Option<Rect>,
    before: isize,
}
fn card_names(panel: &Panel) -> Vec<String> {
    panel
        .bands
        .iter()
        .flat_map(|band| &band.cards)
        .map(|card| card.accessible.clone())
        .collect()
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.scene == other.scene
            && self.card_names == other.card_names
            && Arc::ptr_eq(&self.result, &other.result)
    }
}
/// For how many checks after it opened the panel may ask for the front.
const ASKS: u8 = 10;

/// The answer of the window, its work area, and the window in front before the panel opened.
pub struct Guide(Arc<AtomicU8>, Option<Rect>, Option<isize>);
impl Guide {
    pub fn new() -> Self {
        Self(Arc::default(), None, None)
    }
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.1 = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        // Read once: `show` comes again with each change of the held keys.
        // SAFETY: a plain query.
        let front = || unsafe { GetForegroundWindow() }.0 as isize;
        let opens = self.2.is_none();
        let before = *self.2.get_or_insert_with(front);
        let input = Input {
            scene: panel.scene_in(
                &[],
                tessera_ui_platform_windows::contrast_theme().map(contrast),
            ),
            card_names: card_names(panel),
            title: panel.title.clone(),
            result: self.0.clone(),
            area: self.1,
            before,
        };
        let badge = self
            .1
            .filter(|_| opens)
            .and_then(|area| badge_within(area, panel.direction, |area| input.scene.within(area)))
            .map(|bounds| PanelBadgeInput {
                bounds,
                ended: self.0.clone(),
            });
        if tessera_ui_platform_windows::shell::open_window(
            KEY,
            Box::new(move || Box::new(move |view| view.window::<Window>(KEY, input.clone()))),
        )
        .is_err()
        {
            self.close();
        } else if let Some(badge) = badge {
            // Without its badge the panel still does its work.
            let _ = tessera_ui_platform_windows::shell::open_window(
                BADGE_KEY,
                Box::new(move || {
                    Box::new(move |view| view.window::<PanelBadge>(BADGE_KEY, badge.clone()))
                }),
            );
        }
    }
    fn close(&mut self) {
        self.0.store(1, Ordering::Release);
    }
    fn event(&mut self) -> Option<PanelEvent> {
        match self.0.load(Ordering::Acquire) {
            1 => Some(PanelEvent::Closed),
            2 => Some(PanelEvent::Change),
            _ => Some(PanelEvent::Held(tessera_ui::panel::Held {
                ctrl: down(VK_CONTROL.0),
                alt: down(VK_MENU.0),
                shift: down(VK_SHIFT.0),
                meta: down(VK_LWIN.0) || down(VK_RWIN.0),
            })),
        }
    }
}
struct Window {
    result: Arc<AtomicU8>,
    timer: ComponentTimer,
    active: Option<isize>,
    before: isize,
    asks: u8,
}
impl Drop for Window {
    fn drop(&mut self) {
        let _ = self
            .result
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire);
    }
}
enum Message {
    Check,
    Close,
    Change,
}
fn down(key: u16) -> bool {
    // SAFETY: Each caller names a valid virtual key. Read only the high (down) bit.
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

fn should_close(active: Option<isize>, before: isize, current: isize, front: isize) -> bool {
    // During a handoff Windows can report no foreground window.
    if front == 0 {
        return false;
    }
    match active {
        Some(panel) => front != panel,
        // The previous window (including a notification) may still hold the keyboard.
        None => front != current && front != before,
    }
}

/// Whether a panel that is not in front asks for it at this check, which uses up one of `asks`.
/// It takes the front only from the window it had `before`: the user chose any other one.
fn asks_for_front(asks: &mut u8, before: isize, front: isize, button_held: bool) -> bool {
    if front != 0 && front != before {
        *asks = 0;
    }
    let left = *asks > 0;
    *asks = asks.saturating_sub(1);
    left && front != 0 && !button_held
}
/// Asks Windows to put `window` in front. Windows allows it to the program of the last input, and
/// the shortcut does not count as one of this program, so this sends an input that does nothing.
fn take_front(window: HWND) {
    let nothing = INPUT {
        r#type: INPUT_MOUSE,
        ..INPUT::default()
    };
    // SAFETY: one initialized `INPUT` of the size given, and the live window of this thread.
    unsafe {
        SendInput(&[nothing], size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(window);
    }
}
/// The colours of the panel in a contrast theme: all of them are colours of that theme.
fn contrast(theme: ContrastTheme) -> Contrast {
    let rgb = |bgr: u32| [bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8];
    Contrast {
        ground: rgb(theme.window),
        text: rgb(theme.window_text),
        soft: rgb(theme.window_text),
        line: 1,
        accent: Some((rgb(theme.highlight), rgb(theme.highlight_text))),
    }
}
/// The picture of a layout as an image of `width` by `height`.
fn drawing(picture: &Picture, width: f64, height: f64) -> View {
    let mut painter = SvgPainter::default();
    picture.paint(&mut painter);
    let svg = document(width, height, painter.body());
    let image = Image::new()
        .source_svg(EncodedImage::new(svg.into_bytes()))
        .width(width)
        .height(height)
        .stretch(Stretch::Uniform);
    badged(image, plan_badge(&picture.plan, &picture.palette))
}
fn color([r, g, b]: [u8; 3]) -> Color {
    Color::argb(255, r, g, b)
}
impl Component for Window {
    type Input = Input;
    type Message = Message;
    fn create(input: &Input, ctx: &ComponentContext<Self>) -> Self {
        Self {
            result: input.result.clone(),
            active: None,
            before: input.before,
            asks: ASKS,
            timer: ctx.set_timeout(Duration::from_millis(32), Message::Check),
        }
    }
    fn input_changed(&mut self, input: &Input, _: &ComponentContext<Self>) {
        self.result = input.result.clone();
    }
    fn update(&mut self, message: Message, ctx: &ComponentContext<Self>) {
        // The first answer stays: "Change" also takes the focus away.
        let answer = |with| {
            let _ = self
                .result
                .compare_exchange(0, with, Ordering::AcqRel, Ordering::Acquire);
        };
        match message {
            Message::Change => answer(2),
            Message::Close => answer(1),
            Message::Check => {
                #[cfg(test)]
                observation::on_tick();
                // SAFETY: These accessors return borrowed handles. Compare only their identities
                // on the window thread and never close or dereference them.
                let (current, foreground) = unsafe { (GetActiveWindow(), GetForegroundWindow()) };
                let front = foreground.0 as isize;
                if should_close(self.active, self.before, current.0 as isize, front) {
                    answer(1);
                } else if self.active.is_none() && !current.0.is_null() {
                    if current == foreground {
                        tracing::debug!(asks_left = self.asks, "the shortcuts panel is in front");
                        self.active = Some(front);
                    } else {
                        let held = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
                            .iter()
                            .any(|button| down(button.0));
                        if asks_for_front(&mut self.asks, self.before, front, held) {
                            take_front(current);
                        }
                    }
                }
            }
        }
        if self.result.load(Ordering::Acquire) != 0 {
            let _ = ctx.close_window();
        } else {
            self.timer = ctx.set_timeout(Duration::from_millis(32), Message::Check);
        }
    }
    fn view(&self, input: &Input, ctx: &mut ViewContext<Self>) -> View {
        let scene = &input.scene;
        ctx.window_title(input.title.clone());
        let mut visuals = WindowVisuals::new()
            .always_on_top(true)
            .backdrop(WindowBackdrop::Clear);
        visuals = if let Some((corner, frame)) = input
            .area
            .and_then(|area| window_within(area, |area| scene.within(area)))
        {
            visuals
                .client_size(frame.width().into(), frame.height().into())
                .initial_position(ScreenPoint::new(corner.x, corner.y))
        } else {
            visuals.client_size(scene.width.into(), scene.height.into())
        };
        ctx.window_visuals(visuals);
        let mut cells: Vec<View> = vec![];
        for c in &scene.cells {
            let mut tile = Border::new()
                .canvas_left(c.x.into())
                .canvas_top(c.y.into())
                .width(c.width.into())
                .height(c.height.into())
                .corner_radius(f64::from(c.radius))
                .automation_name(c.name.clone());
            if let Some(fill) = c.fill {
                tile = tile.background(color(fill));
            }
            if let Some((width, line)) = c.line {
                tile = tile
                    .border_thickness(Thickness::uniform(width.into()))
                    .border_brush(color(line));
            }
            let cap = c.fill.is_some() && !c.text.is_empty();
            let mut text = TextBlock::new()
                .text(c.text.clone())
                .text_wrapping(if c.centers() {
                    TextWrapping::NoWrap
                } else {
                    TextWrapping::Wrap
                })
                .vertical_alignment(VerticalAlignment::Center)
                .foreground(color(c.ink))
                .font_size(c.size.into());
            if cap || c.name == input.title || input.card_names.contains(&c.name) {
                text = text.font_weight(FontWeight::SEMI_BOLD);
            }
            if c.centers() {
                text = text.text_alignment(TextAlignment::Center);
            }
            let tile = if let Some(picture) = &c.picture {
                tile.content(drawing(picture, c.width.into(), c.height.into()))
            } else if c.edit {
                tile.content(
                    Button::new()
                        .style(ButtonStyle::TextLink)
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Center)
                        .vertical_content_alignment(VerticalAlignment::Center)
                        .content(text)
                        .on_click(ctx.callback(|()| Message::Change)),
                )
            } else {
                tile.content(text)
            };
            cells.push(tile.into());
        }
        let sender = ctx.sender();
        // Esc reaches the panel only while the keyboard is in it. Only the opening moves the
        // focus: a new scene leaves it where the user put it.
        let panel = ElementRef::<Border>::new();
        let target = panel.clone();
        ctx.use_effect("panel-focus", (), move || {
            let _ = target.request_focus();
            None
        });
        Border::new()
            .element_ref(&panel)
            .is_tab_stop(true)
            .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                info.key.0 == 27 && sender.send(Message::Close)
            }))
            .content(
                ScrollViewer::new()
                    .horizontal_scroll_bar_visibility(ScrollBarVisibility::Auto)
                    .content(
                        Canvas::new()
                            .width(scene.width.into())
                            .height(scene.height.into())
                            .children(cells),
                    ),
            )
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_window_before_the_first_check_closes_the_panel() {
        let (before, panel, other) = (7, 8, 9);
        assert!(should_close(None, before, panel, other));
        assert!(should_close(None, before, 0, other));
    }

    #[test]
    fn a_notification_that_keeps_the_keyboard_leaves_the_panel_open() {
        let (notification, panel) = (7, 8);
        assert!(!should_close(None, notification, panel, notification));
        assert!(!should_close(None, notification, 0, notification));
    }

    #[test]
    fn the_panel_stays_open_during_handoff_and_closes_on_return_to_the_previous_window() {
        let (before, panel) = (7, 8);
        assert!(!should_close(None, before, panel, 0));
        assert!(!should_close(None, before, panel, panel));
        assert!(!should_close(Some(panel), before, 0, 0));
        assert!(!should_close(Some(panel), before, panel, panel));
        assert!(should_close(Some(panel), before, 0, before));
    }

    #[test]
    fn the_panel_asks_for_the_front_of_the_window_before_it_only() {
        let (before, other, none) = (7, 8, 0);
        let mut asks = 2;
        assert!(asks_for_front(&mut asks, before, before, false));
        assert!(asks_for_front(&mut asks, before, before, false));
        assert!(!asks_for_front(&mut asks, before, before, false), "used up");

        let mut asks = ASKS;
        assert!(!asks_for_front(&mut asks, before, other, false));
        assert!(
            !asks_for_front(&mut asks, before, before, false),
            "for good"
        );

        let mut asks = 3;
        assert!(!asks_for_front(&mut asks, before, before, true));
        assert!(!asks_for_front(&mut asks, before, none, false));
        assert_eq!(asks, 1, "each check uses one up");
        assert!(asks_for_front(&mut asks, before, before, false));
    }

    #[test]
    fn a_contrast_theme_gives_the_panel_its_colours() {
        let night = ContrastTheme {
            window: 0x0000_0000,
            window_text: 0x00ff_ffff,
            highlight: 0x00fd_b4d6,
            highlight_text: 0x0052_1f2b,
            gray_text: 0x00b3_a6a6,
        };
        assert_eq!(
            contrast(night),
            Contrast {
                ground: [0; 3],
                text: [255; 3],
                soft: [255; 3],
                line: 1,
                accent: Some(([0xd6, 0xb4, 0xfd], [0x2b, 0x1f, 0x52])),
            }
        );
    }

    #[test]
    fn panel_centers_caps_and_stretches_the_edit_button() {
        use windows_reactor::{
            component,
            test::{
                ComponentHost, ObjectType, PropertyId, PropertyValue, RecordingAdapter, RelationId,
            },
        };
        let panel = tessera_ui_test_support::conformance::guide::fixture("dark");
        let scene = panel.scene(&[]);
        let names = panel.bands.iter().map(|b| b.cards.len()).sum::<usize>();
        let caps = scene
            .cells
            .iter()
            .filter(|c| c.fill.is_some() && !c.text.is_empty() && !c.edit)
            .count();
        assert!(caps > 0);
        let badged =
            |c: &&tessera_ui::panel::Cell| c.plan().is_some_and(|plan| plan.badge.is_some());
        let badges = scene.cells.iter().filter(badged).count();
        let input = Input {
            scene,
            card_names: card_names(&panel),
            title: panel.title,
            result: Arc::default(),
            area: None,
            before: 0,
        };
        let host = ComponentHost::mount(
            RecordingAdapter::new(),
            [component::<Window>("panel", input)],
        );
        let graph = host.runtime().graph();
        let aligned = |id, property, value: &str| {
            graph.properties(id).unwrap_or_default().iter().any(|p| {
                p.id == property
                    && matches!(&p.value, PropertyValue::Enum {variant,..} if *variant == value)
            })
        };
        // The badge has a window of its own.
        let badge = ComponentHost::mount(
            RecordingAdapter::new(),
            [component::<PanelBadge>(
                "badge",
                PanelBadgeInput {
                    bounds: (0, 0, 50, 50),
                    ended: Arc::default(),
                },
            )],
        );
        let marks = [&host, &badge].map(|host| {
            let graph = host.runtime().graph();
            let known = |id| graph.properties(id).unwrap_or_default();
            graph
                .objects()
                .filter(|&id| {
                    let mut known = known(id).iter();
                    known.any(|p| format!("{:?}", p.value).contains("BrandMark"))
                })
                .count()
        });
        assert_eq!(marks, [0, 1], "one badge, in its own window");
        let button = graph
            .objects()
            .find(|&id| graph.kind(id) == Some(ObjectType::Button))
            .unwrap();
        assert!(aligned(button, PropertyId::HorizontalAlignment, "Stretch"));
        assert!(aligned(button, PropertyId::VerticalAlignment, "Stretch"));
        assert!(aligned(
            button,
            PropertyId::VerticalContentAlignment,
            "Center"
        ));
        let semibold = graph.objects().filter(|&id| {
            graph.kind(id) == Some(ObjectType::TextBlock)
                && graph.properties(id).unwrap_or_default().iter().any(|p| {
                    p.id == PropertyId::FontWeight && matches!(&p.value,
                        PropertyValue::FontWeight(weight) if *weight == windows_reactor::FontWeight::SEMI_BOLD)
                })
        }).count();
        assert_eq!(semibold, caps + names + 1);
        let label = graph.child(button, RelationId::Content).unwrap();
        assert!(aligned(label, PropertyId::TextAlignment, "Center"));
        let centered = graph
            .objects()
            .filter(|&id| {
                graph.kind(id) == Some(ObjectType::TextBlock)
                    && aligned(id, PropertyId::TextAlignment, "Center")
            })
            .count();
        assert_eq!(centered, caps + badges + 1);
    }
}
