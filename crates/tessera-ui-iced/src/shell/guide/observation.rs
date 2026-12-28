// SPDX-License-Identifier: GPL-3.0-or-later
//! Record the actual layout and renderer calls for the entire scrollable stack.
use super::*;
use iced::advanced::{Layout, image, layout, mouse, renderer, text, widget::Tree};
use iced::{Background, Color, Font, Pixels, Point, Rectangle, Size, Theme, Transformation};
use tessera_ui_test_support::conformance::guide::{Value, fixture, json, verify};

/// The canvas of a picture needs the renderer of the window, so the recorder sees this text.
const DRAWING: &str = "\u{fffc}";

#[derive(Default)]
struct Recorder {
    cells: Vec<Value>,
    quad: Option<(renderer::Quad, Background)>,
}

impl renderer::Renderer for Recorder {
    fn start_layer(&mut self, _: Rectangle) {}
    fn end_layer(&mut self) {}
    fn start_transformation(&mut self, t: Transformation) {
        assert_eq!(t, Transformation::IDENTITY);
    }
    fn end_transformation(&mut self) {}
    fn fill_quad(&mut self, q: renderer::Quad, b: impl Into<Background>) {
        assert!(self.quad.replace((q, b.into())).is_none());
    }
    fn reset(&mut self, _: Rectangle) {
        *self = Self::default();
    }
    fn allocate_image(
        &mut self,
        _: &image::Handle,
        _: impl FnOnce(Result<image::Allocation, image::Error>) + Send + 'static,
    ) {
        unreachable!()
    }
}

fn rgb(c: Color) -> [u8; 3] {
    let [r, g, b, a] = c.into_rgba8();
    assert_eq!(a, 255);
    [r, g, b]
}

impl text::Renderer for Recorder {
    type Font = Font;
    type Paragraph = iced_graphics::text::Paragraph;
    type Editor = iced_graphics::text::Editor;
    const ICON_FONT: Font = Font::DEFAULT;
    const CHECKMARK_ICON: char = ' ';
    const ARROW_DOWN_ICON: char = ' ';
    const SCROLL_UP_ICON: char = ' ';
    const SCROLL_DOWN_ICON: char = ' ';
    const SCROLL_LEFT_ICON: char = ' ';
    const SCROLL_RIGHT_ICON: char = ' ';
    const ICED_LOGO: char = ' ';
    fn default_font(&self) -> Font {
        Font::DEFAULT
    }
    fn default_size(&self) -> Pixels {
        Pixels(16.)
    }
    fn fill_paragraph(&mut self, p: &Self::Paragraph, _: Point, c: Color, _: Rectangle) {
        use text::Paragraph;
        let text = p
            .buffer()
            .lines
            .iter()
            .map(|l| l.text())
            .collect::<Vec<_>>()
            .join("\n");
        let mut cell = json!({"text":text,"ink":rgb(c),"size":p.size().0 as i32,"fill":null,"radius":0,"line":null,"drawing":false});
        if text == DRAWING {
            cell = json!({"text":"","fill":null,"radius":0,"line":null,"drawing":true});
        }
        if let Some((q, b)) = self.quad.take() {
            let Background::Color(fill) = b else {
                panic!("unexpected gradient")
            };
            cell["fill"] = json!(rgb(fill));
            cell["radius"] = json!(q.border.radius.top_left as i32);
            if q.border.width > 0. {
                cell["line"] = json!([q.border.width as i32, rgb(q.border.color)]);
            }
        }
        self.cells.push(cell);
    }
    fn fill_editor(&mut self, _: &Self::Editor, _: Point, _: Color, _: Rectangle) {
        unreachable!()
    }
    fn fill_text(&mut self, _: text::Text<String, Font>, _: Point, _: Color, _: Rectangle) {
        unreachable!()
    }
}

fn observe(g: &GuideWindow, whole: &GuideScene, theme: &Theme) -> Value {
    let mut view = render::<_, Recorder>(g, (), |_| iced::widget::text(DRAWING).into());
    let mut tree = Tree::new(&view);
    let mut recorder = Recorder::default();
    let node = view.as_widget_mut().layout(
        &mut tree,
        &recorder,
        &layout::Limits::new(Size::ZERO, Size::new(16384., 65536.)),
    );
    let layout = Layout::new(&node);
    view.as_widget().draw(
        &tree,
        &mut recorder,
        theme,
        &renderer::Style::default(),
        layout,
        mouse::Cursor::Unavailable,
        &layout.bounds(),
    );
    let stack = layout.children().next().unwrap();
    let ax = a11y::adapter::initial_tree(g.id).unwrap();
    let root = &ax.nodes[0].1;
    assert_eq!(stack.children().len(), recorder.cells.len());
    for (i, (layer, cell)) in stack.children().zip(&mut recorder.cells).enumerate() {
        let bounds = layer.children().next().unwrap().bounds();
        let node = ax
            .nodes
            .iter()
            .find(|(id, _)| id.0 == a11y::ROOT.0 + 1 + i as u64)
            .map(|(_, n)| n);
        cell["name"] = json!(node.and_then(|n| n.label()).unwrap_or_default());
        cell["edit"] = json!(node.is_some_and(|n| n.role() == accesskit::Role::Button));
        for (field, n) in [
            ("x", bounds.x),
            ("y", bounds.y),
            ("width", bounds.width),
            ("height", bounds.height),
        ] {
            cell[field] = json!(n as i32);
        }
    }
    // The reference is the guide with the badge on its edge. A guide with the badge inside is
    // higher by the room of the core, and every part on its ground stands lower by it.
    let room = (g.look.padding_top - HUD_CARD.padding_top) as i32;
    let moved = |value: &Value| json!(value.as_i64().expect("a length") as i32 - room);
    if let Some((ground, parts)) = recorder.cells.split_first_mut() {
        ground["height"] = moved(&ground["height"]);
        // The core may also take the corners from a window without a clear part.
        assert_eq!(ground["radius"], json!(g.canvas.cells[0].radius));
        ground["radius"] = json!(whole.cells[0].radius);
        for part in parts {
            part["y"] = moved(&part["y"]);
        }
    }
    json!({"title":root.label(),"role":if root.role()==accesskit::Role::Dialog{"dialog"}else{"other"},
        "width":stack.bounds().width as i32,"height":stack.bounds().height as i32 - room,"cells":recorder.cells})
}

pub(crate) fn assert_next_panel_accent(raw: [u8; 3]) {
    use tessera_ui::panel::PanelSurface;
    let shared = Shared::new();
    let mut guide = crate::panel::Guide::new(Arc::clone(&shared));
    let mut panel = fixture("dark");
    assert_eq!(guide.accent(), Some(raw));
    panel.paint_with(raw);
    let face = panel.fill;
    guide.show(&panel);
    let mut state = State::default();
    let _ = update(
        &mut state,
        Message::Tick(std::time::Instant::now()),
        &shared,
    );
    let native = state.guide.as_ref().expect("the shortcuts panel is shown");
    let painted = observe(native, &panel.scene(&[]), &Theme::Dark);
    assert!(
        painted["cells"]
            .as_array()
            .expect("drawn cells")
            .iter()
            .any(|cell| cell["fill"] == json!(face)),
        "the next shortcuts panel must paint {face:?}"
    );
}

#[test]
fn shortcuts_panel_reads_draw_calls() {
    use iced::keyboard::Modifiers as M;
    for (mode, theme) in [("light", Theme::Light), ("dark", Theme::Dark)] {
        let shared = Shared::new();
        let mut state = State::default();
        let mut panel = fixture(mode);
        let show = |state: &mut State, p: &Panel| {
            let _ = apply_guide(state, Some((p.clone(), None)), &shared);
            observe(state.guide.as_ref().unwrap(), &p.scene(&[]), &theme)
        };
        let event = |state: &mut State, message| {
            let _ = update(state, message, &shared);
            shared.guide_event.lock().unwrap().take().unwrap()
        };
        let idle = show(&mut state, &panel);
        let k = panel.bands[0].chord;
        let mut flags = M::empty();
        flags.set(M::CTRL, k.ctrl);
        flags.set(M::SHIFT, k.shift);
        flags.set(M::ALT, k.alt);
        flags.set(M::LOGO, k.meta);
        let held = event(&mut state, Message::Held(flags));
        panel.held = k;
        let lit = show(&mut state, &panel);
        let released = event(&mut state, Message::Held(M::empty()));
        panel.held = Default::default();
        let plain = show(&mut state, &panel);
        let change = event(&mut state, Message::ChangeKeys);
        let _ = show(&mut state, &panel);
        let closed = event(&mut state, Message::Escape);
        verify(
            "iced",
            mode,
            None,
            [idle, lit, plain],
            [held, released, change, closed],
        );
    }
}
