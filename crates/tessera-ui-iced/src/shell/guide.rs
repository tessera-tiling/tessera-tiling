// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use iced::keyboard::key::{Key, Named};
use iced::widget::{operation, scrollable};
use tessera_i18n::TextDirection;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::panel::{
    GUIDE_ABOVE_WINDOWS, GUIDE_FOCUS_OUTLINE, GuideScroll, Panel, PanelEvent, Picture,
    Scene as GuideScene,
};

/// The guide and the work area it stands in, when the session knows one.
pub(crate) type Placed = (Panel, Option<Rect>);

const SCROLL: &str = "guide";

pub(crate) struct GuideWindow {
    pub id: window::Id,
    pub title: String,
    pub direction: TextDirection,
    pub canvas: GuideScene,
    /// The values of the badge, for a window with or without a clear part.
    pub look: HudCard,
    pub(super) shaped: bool,
    /// A new native window can report that it has lost focus before it is shown.
    pub(super) received_focus: bool,
    /// Whether the keyboard is on the one control of the guide.
    pub focused: bool,
    /// The window of the badge, where it has one of its own.
    pub badge: Option<window::Id>,
}

/// What a key does in the guide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum GuideKey {
    Focus,
    Press,
    Scroll(f32, f32),
}

impl GuideKey {
    pub(crate) fn of(key: &Key) -> Option<Self> {
        let line = GuideScroll::Line.distance(0., 0.) as f32;
        let page = GuideScroll::Page.distance(GuideScroll::ICED_PAGE, 0.) as f32;
        Some(match key {
            Key::Named(Named::Tab) => Self::Focus,
            Key::Named(Named::Enter | Named::Space) => Self::Press,
            Key::Named(Named::ArrowUp) => Self::Scroll(0., -line),
            Key::Named(Named::ArrowDown) => Self::Scroll(0., line),
            Key::Named(Named::ArrowLeft) => Self::Scroll(-line, 0.),
            Key::Named(Named::ArrowRight) => Self::Scroll(line, 0.),
            Key::Named(Named::PageUp) => Self::Scroll(0., -page),
            Key::Named(Named::PageDown) => Self::Scroll(0., page),
            _ => return None,
        })
    }
}

impl GuideWindow {
    pub(crate) fn new(id: window::Id, title: String, canvas: GuideScene, look: HudCard) -> Self {
        Self {
            id,
            title,
            direction: TextDirection::Ltr,
            canvas,
            look,
            shaped: false,
            received_focus: false,
            focused: false,
            badge: None,
        }
    }

    /// Obeys `key`; `change` is the message of the control, for a press while it has the focus.
    pub(crate) fn key<M: Send + 'static>(&mut self, key: GuideKey, change: M) -> Task<M> {
        match key {
            GuideKey::Focus => {
                self.focused = !self.focused;
                a11y::adapter::update_focused(
                    self.id,
                    a11y::guide(&self.title, &self.canvas, self.focused),
                );
                // The control stands at the foot of the guide.
                operation::snap_to_end(SCROLL)
            }
            GuideKey::Press => PanelEvent::edit_activation(self.focused)
                .map_or_else(Task::none, |_| Task::done(change)),
            GuideKey::Scroll(x, y) => {
                operation::scroll_by(SCROLL, scrollable::AbsoluteOffset { x, y })
            }
        }
    }
}

/// The frame of the guide in its work area, or its whole size where none is known.
fn frame(
    (width, height): (i32, i32),
    area: Option<Rect>,
    look: &HudCard,
) -> Option<(iced::Size, Option<iced::Point>)> {
    if let Some(area) = area {
        let f =
            GuideScene::frame_with_badge(area, width.unsigned_abs(), height.unsigned_abs(), look)?;
        Some((
            iced::Size::new(f.width() as f32, f.height() as f32),
            Some(iced::Point::new(f.x() as f32, f.y() as f32)),
        ))
    } else {
        Some((iced::Size::new(width as f32, height as f32), None))
    }
}

/// The clear room above the guide for its badge. The same room under it keeps the guide in the
/// centre where a compositor centres the whole window.
pub(crate) fn room(look: &HudCard) -> iced::Padding {
    iced::Padding::default().vertical(look.badge_room() as f32)
}

/// The window of the guide: its frame and the clear room.
pub(crate) fn window_frame(
    dimensions: (i32, i32),
    area: Option<Rect>,
    look: &HudCard,
) -> Option<(iced::Size, Option<iced::Point>)> {
    let (size, origin) = frame(dimensions, area, look)?;
    let room = hud_draw::own_room(room(look));
    let origin = origin.map(|at| at - iced::Vector::new(room.left, room.top));
    Some((size.expand(room), origin))
}

/// `area` in the units of a window position. X11 and Windows give the work area in the pixels of
/// the device; macOS gives points.
fn logical(area: Rect, scale: f32) -> Option<Rect> {
    let scale = if cfg!(target_os = "macos") { 1. } else { scale };
    let down = |v: f32| (v / scale) as i32;
    Rect::new(
        down(area.x() as f32),
        down(area.y() as f32),
        down(area.width() as f32).unsigned_abs(),
        down(area.height() as f32).unsigned_abs(),
    )
}

/// Puts the guide in its work area: only an open window knows the scale of its desktop.
fn place(
    window: window::Id,
    dimensions: (i32, i32),
    area: Option<Rect>,
    look: &HudCard,
    scale: f32,
) -> Option<Task<Message>> {
    let area = match area {
        Some(area) => Some(logical(area, scale)?),
        None => None,
    };
    let (size, origin) = window_frame(dimensions, area, look)?;
    Some(
        window::resize(window, size)
            .chain(origin.map_or_else(Task::none, |at| window::move_to(window, at))),
    )
}

fn appearance(panel: &Panel, clear: bool) -> (HudCard, GuideScene, bool) {
    let canvas = panel.scene(&[]);
    if clear {
        (HUD_CARD, canvas, false)
    } else if cfg!(target_os = "linux") {
        (HUD_CARD.for_shaped_window(), canvas, true)
    } else {
        (
            HUD_CARD.without_clear_window(platform::HERE),
            canvas.without_clear_window(platform::HERE),
            false,
        )
    }
}

fn close(state: &mut State) -> Task<Message> {
    state.guide.take().map_or_else(Task::none, |g| {
        a11y::adapter::detach(g.id);
        card_window::close(g.id, g.badge)
    })
}

pub(super) fn apply_guide(
    state: &mut State,
    placed: Option<Placed>,
    shared: &Arc<Shared>,
) -> Task<Message> {
    let Some((panel, area)) = placed else {
        return close(state);
    };
    let (look, canvas, shaped) = appearance(&panel, platform::clear_window());
    let dimensions = (canvas.width, canvas.height);
    let Some((size, _)) = window_frame(dimensions, area, &look) else {
        return close(state);
    };
    let tree = a11y::guide(
        &panel.title,
        &canvas,
        state.guide.as_ref().is_some_and(|g| g.focused),
    );
    if let Some(g) = &mut state.guide {
        a11y::adapter::update(g.id, tree);
        g.title = panel.title;
        g.direction = panel.direction;
        g.look = look;
        g.shaped = shaped;
        let id = g.id;
        let task = if area.is_some() {
            window::scale_factor(id).then(move |scale| {
                place(id, dimensions, area, &look, scale).unwrap_or_else(|| window::close(id))
            })
        } else {
            Task::none()
        };
        g.canvas = canvas;
        return task.chain(Task::done(Message::Hold(id)));
    }
    let (id, task) = window::open(window::Settings {
        size,
        position: window::Position::Centered,
        decorations: false,
        transparent: true,
        level: if GUIDE_ABOVE_WINDOWS {
            window::Level::AlwaysOnTop
        } else {
            window::Level::Normal
        },
        // Until the accessibility adapter is attached, as for a pane window.
        visible: false,
        ..Default::default()
    });
    a11y::adapter::expect(id, tree);
    let mut guide = GuideWindow::new(id, panel.title, canvas, look);
    guide.shaped = shaped;
    let (badge, badge_opens) = card_window::open_badge(room(&look));
    guide.badge = badge;
    guide.direction = panel.direction;
    state.guide = Some(guide);
    let shared = Arc::clone(shared);
    let direction = panel.direction;
    let shown = task.then(move |window| {
        a11y::adapter::attach(window, Arc::clone(&shared)).then(move |scale| {
            let Some(placement) = place(window, dimensions, area, &look, scale) else {
                return window::close(window);
            };
            #[cfg(target_os = "linux")]
            let placement = placement.chain(
                window::run(window, move |handle| {
                    platform::pass_room(
                        handle,
                        room(&look),
                        scale,
                        shaped.then_some((look, direction)),
                    );
                })
                .discard(),
            );
            #[cfg(not(target_os = "linux"))]
            let _ = direction;
            placement
                .chain(window::set_mode(window, window::Mode::Windowed))
                .chain(window::gain_focus(window))
                .chain(Task::done(Message::Hold(window)))
        })
    });
    Task::batch([badge_opens, shown])
}

pub(crate) fn guide_view<M: Clone + 'static>(g: &GuideWindow, change: M) -> Element<'_, M> {
    let room = room(&g.look);
    let panel = iced::widget::container(render(g, change, |picture| {
        iced::widget::canvas(crate::picture::CardPicture(picture.clone()))
            .width(iced::Fill)
            .height(iced::Fill)
            .into()
    }));
    let ground = g
        .shaped
        .then(|| g.canvas.cells.first().and_then(|cell| cell.fill))
        .flatten();
    let panel = panel.style(move |_| iced::widget::container::Style {
        background: ground.map(|[r, g, b]| iced::Color::from_rgb8(r, g, b).into()),
        ..Default::default()
    });
    iced::widget::stack![
        iced::widget::container(panel).padding(hud_draw::own_room(room)),
        (g.badge.is_none()).then(|| badge_view(g)),
    ]
    .into()
}

#[cfg(test)]
mod observation;
#[cfg(test)]
pub(crate) use observation::assert_next_panel_accent;

/// The badge of the guide in a window with its clear room.
pub(crate) fn badge_view<M: 'static>(g: &GuideWindow) -> Element<'static, M> {
    hud_draw::around(g.look, room(&g.look), g.direction, false, 1.)
}

fn render<M: Clone + 'static, R: iced::advanced::text::Renderer<Font = iced::Font> + 'static>(
    g: &GuideWindow,
    change: M,
    drawing: impl Fn(&Picture) -> Element<'static, M, iced::Theme, R>,
) -> Element<'_, M, iced::Theme, R> {
    use iced::widget::{Stack, container, mouse_area, text};
    let color = |[r, g, b]: [u8; 3]| iced::Color::from_rgb8(r, g, b);
    let mut layers = Stack::new()
        .width(g.canvas.width as f32)
        .height(g.canvas.height as f32);
    for c in &g.canvas.cells {
        let label: Element<'_, M, iced::Theme, R> = if let Some(picture) = &c.picture {
            drawing(picture)
        } else {
            text(c.text.as_str())
                .size(c.size as f32)
                .color(color(c.ink))
                .into()
        };
        let ring = if c.edit && g.focused {
            GUIDE_FOCUS_OUTLINE as f32
        } else {
            0.
        };
        let tile = container(label)
            .center_y(c.height as f32)
            .width(c.width as f32)
            .style(move |_| container::Style {
                background: c.fill.map(|rgb| iced::Background::Color(color(rgb))),
                border: iced::Border::default()
                    .rounded(c.radius as f32)
                    .width(ring)
                    .color(color(c.ink)),
                ..Default::default()
            });
        let tile = if c.centers() {
            tile.center_x(c.width as f32)
        } else {
            tile
        };
        let tile: Element<'_, M, iced::Theme, R> = if c.edit {
            mouse_area(tile).on_press(change.clone()).into()
        } else {
            tile.into()
        };
        layers = layers.push(
            container(tile).padding(iced::Padding::default().top(c.y as f32).left(c.x as f32)),
        );
    }
    let bar = scrollable::Scrollbar::default();
    scrollable(layers)
        .id(SCROLL)
        .direction(scrollable::Direction::Both {
            vertical: bar,
            horizontal: bar,
        })
        .into()
}

#[cfg(test)]
mod tests;
