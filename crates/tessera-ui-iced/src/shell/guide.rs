// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::panel::{Panel, Scene as GuideScene};
pub(crate) struct GuideWindow {
    pub id: window::Id,
    pub title: String,
    pub canvas: GuideScene,
}
pub(super) fn apply_guide(state: &mut State, panel: Option<Panel>) -> Task<Message> {
    let Some(panel) = panel else {
        return state
            .guide
            .take()
            .map_or_else(Task::none, |g| window::close(g.id));
    };
    let canvas = panel.scene(&[]);
    if let Some(g) = &mut state.guide {
        g.canvas = canvas;
        g.title = panel.title;
        return Task::none();
    }
    let (id, task) = window::open(window::Settings {
        size: iced::Size::new(canvas.width as f32, canvas.height as f32),
        position: window::Position::Centered,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        ..Default::default()
    });
    state.guide = Some(GuideWindow {
        id,
        title: panel.title,
        canvas,
    });
    task.map(|_| Message::Sink)
}
pub(crate) fn guide_view<M: Clone + 'static>(g: &GuideWindow, change: M) -> Element<'_, M> {
    use iced::widget::{Stack, container, mouse_area, scrollable, text};
    let color = |[r, g, b]: [u8; 3]| iced::Color::from_rgb8(r, g, b);
    let mut layers = Stack::new()
        .width(g.canvas.width as f32)
        .height(g.canvas.height as f32);
    for c in &g.canvas.cells {
        let label = text(c.text.as_str())
            .size(c.size as f32)
            .color(color(c.ink));
        let tile = container(label)
            .center_y(c.height as f32)
            .width(c.width as f32)
            .style(move |_| container::Style {
                background: c.fill.map(|rgb| iced::Background::Color(color(rgb))),
                border: iced::Border::default().rounded(c.radius as f32),
                ..Default::default()
            });
        let tile: Element<'_, M> = if c.edit {
            mouse_area(tile).on_press(change.clone()).into()
        } else {
            tile.into()
        };
        layers = layers.push(
            container(tile).padding(iced::Padding::default().top(c.y as f32).left(c.x as f32)),
        );
    }
    scrollable(layers).into()
}
