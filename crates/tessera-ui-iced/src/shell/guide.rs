// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use iced::keyboard::key::{Key, Named};
use iced::widget::{operation, scrollable};
use tessera_i18n::TextDirection;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::panel::Picture;
use tessera_ui::panel::{LINE, Panel, Scene as GuideScene};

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
        let line = LINE as f32;
        let page = line * 10.;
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
            GuideKey::Press if self.focused => Task::done(change),
            GuideKey::Press => Task::none(),
            GuideKey::Scroll(x, y) => {
                operation::scroll_by(SCROLL, scrollable::AbsoluteOffset { x, y })
            }
        }
    }
}

/// The frame of the guide in its work area, or its whole size where none is known.
pub(crate) fn frame(canvas: &GuideScene, area: Option<Rect>) -> (iced::Size, Option<iced::Point>) {
    area.and_then(|area| canvas.within(area)).map_or(
        (
            iced::Size::new(canvas.width as f32, canvas.height as f32),
            None,
        ),
        |f| {
            (
                iced::Size::new(f.width() as f32, f.height() as f32),
                Some(iced::Point::new(f.x() as f32, f.y() as f32)),
            )
        },
    )
}

/// The clear room above the guide for its badge. The same room under it keeps the guide in the
/// centre where a compositor centres the whole window.
pub(crate) fn room(look: &HudCard) -> iced::Padding {
    iced::Padding::default().vertical(look.badge_room() as f32)
}

/// The window of the guide: its frame and the clear room.
pub(crate) fn window_frame(
    canvas: &GuideScene,
    area: Option<Rect>,
    look: &HudCard,
) -> (iced::Size, Option<iced::Point>) {
    let (size, origin) = frame(canvas, area);
    let room = hud_draw::own_room(room(look));
    let origin = origin.map(|at| at - iced::Vector::new(room.left, room.top));
    (size.expand(room), origin)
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
    canvas: &GuideScene,
    area: Option<Rect>,
    look: &HudCard,
    scale: f32,
) -> Task<Message> {
    let area = area.and_then(|area| logical(area, scale));
    let (size, origin) = window_frame(canvas, area, look);
    window::resize(window, size)
        .chain(origin.map_or_else(Task::none, |at| window::move_to(window, at)))
}

pub(super) fn apply_guide(
    state: &mut State,
    placed: Option<Placed>,
    shared: &Arc<Shared>,
) -> Task<Message> {
    let Some((panel, area)) = placed else {
        return state.guide.take().map_or_else(Task::none, |g| {
            a11y::adapter::detach(g.id);
            card_window::close(g.id, g.badge)
        });
    };
    let (look, canvas) = if platform::clear_window() {
        (HUD_CARD, panel.scene(&[]))
    } else {
        let canvas = panel.scene(&[]).without_clear_window(platform::HERE);
        (HUD_CARD.without_clear_window(platform::HERE), canvas)
    };
    let tree = a11y::guide(
        &panel.title,
        &canvas,
        state.guide.as_ref().is_some_and(|g| g.focused),
    );
    if let Some(g) = &mut state.guide {
        a11y::adapter::update(g.id, tree);
        g.canvas = canvas;
        g.title = panel.title;
        g.direction = panel.direction;
        return Task::none();
    }
    let (id, task) = window::open(window::Settings {
        size: window_frame(&canvas, area, &look).0,
        position: window::Position::Centered,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        // Until the accessibility adapter is attached, as for a pane window.
        visible: false,
        ..Default::default()
    });
    a11y::adapter::expect(id, tree);
    let mut guide = GuideWindow::new(id, panel.title, canvas.clone(), look);
    let (badge, badge_opens) = card_window::open_badge(room(&look));
    guide.badge = badge;
    guide.direction = panel.direction;
    state.guide = Some(guide);
    let shared = Arc::clone(shared);
    let shown = task.then(move |window| {
        let (shared, canvas) = (Arc::clone(&shared), canvas.clone());
        window::run(window, move |handle| {
            a11y::adapter::attach(handle, window, shared);
        })
        .then(move |()| window::scale_factor(window))
        .then(move |scale| place(window, &canvas, area, &look, scale))
        .chain(window::set_mode(window, window::Mode::Windowed))
        .chain(window::gain_focus(window))
        .chain(Task::done(Message::Hold(window)))
    });
    Task::batch([badge_opens, shown])
}

pub(crate) fn guide_view<M: Clone + 'static>(g: &GuideWindow, change: M) -> Element<'_, M> {
    let room = room(&g.look);
    iced::widget::stack![
        iced::widget::container(render(g, change, |picture| {
            iced::widget::canvas(crate::picture::CardPicture(picture.clone()))
                .width(iced::Fill)
                .height(iced::Fill)
                .into()
        }))
        .padding(hud_draw::own_room(room)),
        (g.badge.is_none()).then(|| badge_view(g)),
    ]
    .into()
}

#[cfg(test)]
mod observation;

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
        let ring = if c.edit && g.focused { 2. } else { 0. };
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
mod tests {
    use super::*;

    fn guide() -> GuideWindow {
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        GuideWindow::new(
            window::Id::unique(),
            String::new(),
            panel.scene(&[]),
            HUD_CARD,
        )
    }

    /// Tab reaches the control of the guide, and only then a press works.
    #[test]
    fn the_keyboard_reaches_the_control_of_the_guide() {
        let mut g = guide();
        let press = GuideKey::of(&Key::Named(Named::Enter)).unwrap();
        assert_eq!(g.key(press, ()).units(), 0);
        let _ = g.key(GuideKey::of(&Key::Named(Named::Tab)).unwrap(), ());
        assert!(g.focused);
        assert_eq!(g.key(press, ()).units(), 1);
    }

    /// "The shortcuts panel SHALL be a dialog with a name", with each line whole.
    #[test]
    fn a_screen_reader_finds_a_dialog_with_the_name_of_each_line() {
        use accesskit::{Action, Role};
        let g = guide();
        let tree = a11y::guide("Shortcuts", &g.canvas, false);
        assert_eq!(tree.focus, a11y::ROOT);
        let (_, root) = &tree.nodes[0];
        assert_eq!(
            (root.role(), root.label()),
            (Role::Dialog, Some("Shortcuts"))
        );
        let lines: Vec<_> = root
            .children()
            .iter()
            .map(|child| {
                let (_, node) = tree
                    .nodes
                    .iter()
                    .find(|(id, _)| id == child)
                    .expect("the dialog points to a line in this tree");
                (node.role(), node.label())
            })
            .collect();
        let expected: Vec<_> = g
            .canvas
            .cells
            .iter()
            .filter(|cell| !cell.name.is_empty())
            .map(|cell| {
                let role = if cell.edit { Role::Button } else { Role::Label };
                (role, Some(cell.name.as_str()))
            })
            .collect();
        assert_eq!(lines, expected, "each named line in reading order");
        let pressed: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(id, _)| a11y::guide_press(&g.canvas, *id, Action::Click))
            .map(|(_, node)| node.role())
            .collect();
        assert_eq!(pressed, [Role::Button]);
        let focus = a11y::guide("Shortcuts", &g.canvas, true).focus;
        assert!(a11y::guide_press(&g.canvas, focus, Action::Click));
    }

    /// The work area of a desktop at 200 % is twice as large as the units of its windows.
    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_scaled_desktop_holds_the_whole_window() {
        let area = logical(Rect::new(3840, 0, 3840, 2160).unwrap(), 2.);
        assert_eq!(area, Rect::new(1920, 0, 1920, 1080));
    }

    #[test]
    fn a_small_work_area_holds_the_whole_window() {
        let g = guide();
        let (size, origin) = frame(&g.canvas, Rect::new(1920, 30, 1024, 640));
        let origin = origin.unwrap();
        assert!(size.width <= 1024. && size.height <= 640.);
        assert!(origin.x >= 1920. && origin.x + size.width <= 2944.);
        assert!(origin.y >= 30. && origin.y + size.height <= 670.);
    }

    /// The badge stands whole on the top edge of the guide, which keeps its place; it does not
    /// scroll with the guide.
    #[test]
    fn the_badge_stands_on_the_edge_of_the_guide() {
        use iced::advanced::{layout, renderer::Headless as _, widget::Tree};
        let mut g = guide();
        g.badge = platform::OWN_BADGE.then(window::Id::unique);
        let area = Rect::new(1920, 30, 1024, 640);
        let (panel, at) = frame(&g.canvas, area);
        let (size, window) = window_frame(&g.canvas, area, &g.look);
        let renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("tiny-skia lays out without a display");
        let mut view = guide_view(&g, ());
        let mut tree = Tree::new(&view);
        let node = view.as_widget_mut().layout(
            &mut tree,
            &renderer,
            &layout::Limits::new(iced::Size::ZERO, size),
        );
        let layout = iced::advanced::Layout::new(&node);
        let mut parts = hud_draw::Parts::default();
        view.as_widget_mut()
            .operate(&mut tree, layout, &renderer, &mut parts);
        let scroll = parts.scroll.expect("the guide scrolls");
        assert_eq!(scroll.size(), panel);
        assert_eq!(
            window.unwrap() + (scroll.position() - iced::Point::ORIGIN),
            at.unwrap()
        );
        let room = room(&g.look);
        if g.badge.is_some() {
            assert_eq!(parts.of(hud_draw::MARK), None, "one badge");
            let mut view: Element<'_, ()> = badge_view(&g);
            let mut tree = Tree::new(&view);
            let limits = layout::Limits::new(iced::Size::ZERO, panel.expand(room));
            let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let layout = iced::advanced::Layout::new(&node);
            view.as_widget_mut()
                .operate(&mut tree, layout, &renderer, &mut parts);
        }
        let mark = parts.of(hud_draw::MARK).expect("the badge");
        let top = room.top as i32;
        let edge = Rect::new(0, top, panel.width as u32, panel.height as u32).unwrap();
        assert_eq!(Some(mark), HUD_CARD.badge(edge, TextDirection::Ltr));
        assert!(mark.y() >= 0, "the window does not cut it: {mark:?}");
    }

    #[test]
    fn opening_the_guide_registers_its_dialog_before_paint() {
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        let mut state = State::default();
        let _ = apply_guide(&mut state, Some((panel, None)), &Shared::new());
        let guide = state.guide.unwrap();
        let tree = a11y::adapter::initial_tree(guide.id).expect("missing guide accessibility tree");
        a11y::adapter::detach(guide.id);
        let root = &tree.nodes[0].1;
        assert_eq!(root.role(), accesskit::Role::Dialog);
        assert_eq!(root.label(), Some(guide.title.as_str()));
    }
}
