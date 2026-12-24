// SPDX-License-Identifier: GPL-3.0-or-later
//! WinUI guide window on the existing shell.
#![cfg(windows)]
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use std::time::Duration;
use tessera_core::geometry::Rect;
use tessera_ui::panel::{Contrast, Panel, PanelEvent, PanelSurface, Scene};
use tessera_ui_tables::windows::ContrastTheme;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{
        GetActiveWindow, GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    },
    WindowsAndMessaging::GetForegroundWindow,
};
use windows_reactor::{
    Border, Button, Canvas, Color, Component, ComponentContext, ComponentTimer, ElementRef,
    HorizontalAlignment, KeyEventInfo, RoutedCallback, ScreenPoint, ScrollBarVisibility,
    ScrollViewer, TextAlignment, TextBlock, TextWrapping, Thickness, VerticalAlignment, View,
    ViewContext, WindowVisuals,
};

#[cfg(test)]
mod observation;

const KEY: &str = "shortcuts";
#[derive(Clone)]
struct Input {
    scene: Scene,
    title: String,
    result: Arc<AtomicU8>,
    area: Option<Rect>,
}
impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.scene == other.scene && Arc::ptr_eq(&self.result, &other.result)
    }
}
/// What the window takes from a work area for its title bar and its frame.
const FRAME: u32 = 48;

pub struct Guide(Arc<AtomicU8>, Option<Rect>);
impl Guide {
    pub fn new() -> Self {
        Self(Arc::default(), None)
    }
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.1 = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        let input = Input {
            scene: panel.scene_in(
                &[],
                tessera_ui_platform_windows::contrast_theme().map(contrast),
            ),
            title: panel.title.clone(),
            result: self.0.clone(),
            area: self.1,
        };
        if tessera_ui_platform_windows::shell::open_window(
            KEY,
            Box::new(move || Box::new(move |view| view.window::<Window>(KEY, input.clone()))),
        )
        .is_err()
        {
            self.close();
        }
    }
    fn close(&mut self) {
        self.0.store(1, Ordering::Release);
    }
    fn event(&mut self) -> Option<PanelEvent> {
        match self.0.load(Ordering::Acquire) {
            1 => Some(PanelEvent::Closed),
            2 => Some(PanelEvent::Change),
            _ => {
                // SAFETY: Each constant is a valid virtual key. Read only the high (down) bit.
                let down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) < 0 };
                Some(PanelEvent::Held(tessera_ui::panel::Held {
                    ctrl: down(VK_CONTROL.0),
                    alt: down(VK_MENU.0),
                    shift: down(VK_SHIFT.0),
                    meta: down(VK_LWIN.0) || down(VK_RWIN.0),
                }))
            }
        }
    }
}
struct Window {
    result: Arc<AtomicU8>,
    timer: ComponentTimer,
    active: Option<isize>,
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
                if let Some(active) = self.active {
                    if active != foreground.0 as isize {
                        answer(1);
                    }
                } else if !current.0.is_null() && current == foreground {
                    self.active = Some(current.0 as isize);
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
        let mut visuals = WindowVisuals::new().always_on_top(true);
        let fit = |area: Rect| {
            let room = area.height().saturating_sub(FRAME);
            scene.within(Rect::new(area.x(), area.y(), area.width(), room)?)
        };
        visuals = if let Some((corner, frame)) = input
            .area
            .and_then(|area| tessera_ui_platform_windows::hud::window_within(area, fit))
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
            let text = TextBlock::new()
                .text(c.text.clone())
                .text_wrapping(TextWrapping::Wrap)
                .vertical_alignment(VerticalAlignment::Center)
                .foreground(color(c.ink))
                .font_size(c.size.into());
            let text = if c.fill.is_some() && !c.text.is_empty() {
                text.text_alignment(TextAlignment::Center)
            } else {
                text
            };
            let tile = if c.edit {
                tile.content(
                    Button::new()
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .vertical_alignment(VerticalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Center)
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
        let scene = tessera_ui_test_support::conformance::guide::fixture().scene(&[]);
        let caps = scene
            .cells
            .iter()
            .filter(|c| c.fill.is_some() && !c.text.is_empty() && !c.edit)
            .count();
        assert!(caps > 0);
        let input = Input {
            scene,
            title: String::new(),
            result: Arc::default(),
            area: None,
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
        let button = graph
            .objects()
            .find(|&id| graph.kind(id) == Some(ObjectType::Button))
            .unwrap();
        assert!(aligned(button, PropertyId::HorizontalAlignment, "Stretch"));
        let label = graph.child(button, RelationId::Content).unwrap();
        assert!(aligned(label, PropertyId::TextAlignment, "Center"));
        let centered = graph
            .objects()
            .filter(|&id| {
                graph.kind(id) == Some(ObjectType::TextBlock)
                    && aligned(id, PropertyId::TextAlignment, "Center")
            })
            .count();
        assert_eq!(centered, caps + 1);
    }
}
