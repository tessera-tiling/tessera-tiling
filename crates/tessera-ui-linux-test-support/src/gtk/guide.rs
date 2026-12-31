// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect the fixed canvas, including cells outside the viewport.
use gtk4::{self as gtk, gdk, gsk, prelude::*};
use serde_json::{Value, json};
use tessera_i18n::TextDirection;
use tessera_ui::hud::{HUD_CARD, HudCard};
use tessera_ui::{AppLifecycle, HudHost};
use tessera_ui_gtk_toolkit::{GtkRuntimeAdapter, preferences::set_provider_high_contrast};
use tessera_ui_test_support::conformance::guide::{fixture, strong, verify_for_surface};

fn rgb(c: gdk::RGBA) -> [u8; 3] {
    [c.red(), c.green(), c.blue()].map(|v| (v * 255.).round() as u8)
}

#[derive(Default)]
struct Surface {
    fill: Option<[u8; 3]>,
    radius: i32,
    line: Option<(i32, [u8; 3])>,
}
impl Surface {
    fn read(&mut self, node: &gsk::RenderNode) {
        if let Some(group) = node.downcast_ref::<gsk::ContainerNode>() {
            for i in 0..group.n_children() {
                self.read(&group.child(i));
            }
        } else if let Some(clip) = node.downcast_ref::<gsk::RoundedClipNode>() {
            self.radius = clip.clip().corner()[0].width().round() as i32;
            self.read(&clip.child());
        } else if let Some(bg) = node.downcast_ref::<gsk::ColorNode>() {
            self.fill = Some(rgb(bg.color()));
        } else if let Some(edge) = node.downcast_ref::<gsk::InsetShadowNode>() {
            self.line = Some((edge.spread().round() as i32, rgb(edge.color())));
        } else {
            panic!("unexpected background node {:?}", node.node_type());
        }
    }
}

#[allow(deprecated)]
fn cell(canvas: &gtk::Fixed, w: &gtk::Widget) -> Value {
    let (x, y) = canvas.child_position(w);
    let edit = w.is::<gtk::Button>();
    let content = if edit {
        w.first_child().unwrap()
    } else {
        w.clone()
    };
    let drawing = content.is::<gtk::DrawingArea>();
    let text = if drawing {
        String::new()
    } else if !edit && content.is::<gtk::Box>() {
        assert!(content.first_child().is_none(), "a fill has no children");
        String::new()
    } else {
        content
            .downcast_ref::<gtk::Label>()
            .unwrap()
            .text()
            .to_string()
    };
    let size = content.pango_context().font_description().unwrap().size() / gtk::pango::SCALE;
    let mut surface = Surface::default();
    let snapshot = gtk::Snapshot::new();
    snapshot.render_background(
        &w.style_context(),
        0.,
        0.,
        w.width().into(),
        w.height().into(),
    );
    if let Some(node) = snapshot.to_node() {
        surface.read(&node);
    }
    let name =
        super::accessible_property_text(w, gtk::AccessibleProperty::Label).expect("cell name");
    let mut cell = json!({"x":x.round() as i32,"y":y.round() as i32,"width":w.width(),"height":w.height(),
        "text":text,"name":name,"edit":edit,"size":size,"ink":rgb(content.color()),
        "fill":surface.fill,"radius":surface.radius,"line":surface.line,"drawing":drawing});
    if drawing {
        let cell = cell.as_object_mut().unwrap();
        cell.retain(|field, _| field != "size" && field != "ink");
    }
    cell
}

fn window() -> gtk::Window {
    gtk::Window::list_toplevels()
        .into_iter()
        .find(|w| w.is_visible() && w.is::<gtk::Window>())
        .unwrap()
        .downcast()
        .unwrap()
}

/// The panel under its badge, which stands on the top edge at the core's place, whole in the
/// window and outside the part that scrolls.
fn panel_under_badge(window: &gtk::Window, look: HudCard) -> gtk::ScrolledWindow {
    let over = window.child().and_downcast::<gtk::Overlay>().unwrap();
    let scroll = over.child().and_downcast::<gtk::ScrolledWindow>().unwrap();
    let badge = over.last_child().and_downcast::<gtk::Image>().unwrap();
    assert_eq!(
        badge.icon_name().as_deref(),
        Some(tessera_ui::hud::BADGE_ICON_NAME)
    );
    assert!(
        gtk::IconTheme::for_display(&badge.display()).has_icon(tessera_ui::hud::BADGE_ICON_NAME)
    );
    assert_eq!(badge.accessible_role(), gtk::AccessibleRole::Presentation);
    assert!(!badge.can_target(), "the badge takes no press");
    let window: &gtk::Widget = window.upcast_ref();
    let place = super::bounds_in(badge.upcast_ref(), window);
    let panel = super::bounds_in(scroll.upcast_ref(), window);
    assert_eq!(Some(place), look.badge(panel, TextDirection::Ltr));
    let whole = super::bounds_in(window, window);
    assert_eq!(whole.intersection(place), Some(place), "the badge is cut");
    scroll
}

fn observe(window: &gtk::Window) -> (Value, gtk::Button) {
    super::settle_layout();
    let look = HUD_CARD.gtk_surface(WidgetExt::display(window).is_composited(), false);
    let scroll = panel_under_badge(window, look);
    let canvas = scroll
        .child()
        .unwrap()
        .first_child()
        .unwrap()
        .downcast::<gtk::Fixed>()
        .unwrap();
    let widgets: Vec<_> =
        std::iter::successors(canvas.first_child(), WidgetExt::next_sibling).collect();
    let mut cells: Vec<_> = widgets.iter().map(|w| cell(&canvas, w)).collect();
    // The room the core puts over the parts where the badge stands inside the panel.
    let room = (look.padding_top - HUD_CARD.padding_top) as i32;
    for (at, cell) in cells.iter_mut().enumerate() {
        let moved = if at == 0 { "height" } else { "y" };
        cell[moved] = json!(cell[moved].as_i64().unwrap() - i64::from(room));
    }
    let button = widgets
        .into_iter()
        .find_map(|w| w.downcast::<gtk::Button>().ok())
        .unwrap();
    let role = window.accessible_role();
    (
        json!({"role":if role==gtk::AccessibleRole::Dialog{"dialog"}else{"other"},
        "title":window.title().unwrap().as_str(),"width":canvas.width_request(),"height":canvas.height_request() - room,"cells":cells}),
        button,
    )
}

fn keys(window: &gtk::Window) -> gtk::EventControllerKey {
    let all = window.observe_controllers();
    (0..all.n_items())
        .find_map(|i| all.item(i)?.downcast().ok())
        .unwrap()
}

/// Each provider supplies its own runtime and look.
#[allow(deprecated)]
pub fn check(runtime: GtkRuntimeAdapter, provider: &str) {
    use gdk::ModifierType as M;
    runtime.register().unwrap();
    assert!(!runtime.is_remote());
    for mode in ["light", "dark", "contrast"] {
        gtk::Settings::default()
            .unwrap()
            .set_gtk_application_prefer_dark_theme(mode != "light");
        let high = mode == "contrast";
        set_provider_high_contrast(high);
        let mut guide = runtime.create_panel().unwrap();
        let mut panel = fixture(mode);
        guide.show(&panel);
        let first = window();
        let (idle, _) = observe(&first);
        let key = keys(&first);
        let chord = panel.bands[0].chord;
        let chord_keys: Vec<_> = [
            (chord.ctrl, gdk::Key::Control_L, M::CONTROL_MASK),
            (chord.alt, gdk::Key::Alt_L, M::ALT_MASK),
            (chord.shift, gdk::Key::Shift_L, M::SHIFT_MASK),
            (chord.meta, gdk::Key::Super_L, M::SUPER_MASK),
        ]
        .into_iter()
        .filter_map(|(held, name, mask)| held.then_some((name, mask)))
        .collect();
        // GDK gives each event the modifiers from just before it.
        let mut before = M::empty();
        for (name, mask) in &chord_keys {
            key.emit_by_name::<bool>("key-pressed", &[name, &0u32, &before]);
            before |= *mask;
        }
        let held = guide.event().unwrap();
        panel.held = chord;
        guide.show(&panel);
        let (lit, _) = observe(&first);
        for (name, mask) in &chord_keys {
            key.emit_by_name::<()>("key-released", &[name, &0u32, &before]);
            before -= *mask;
        }
        let released = guide.event().unwrap();
        panel.held = Default::default();
        guide.show(&panel);
        let (plain, button) = observe(&first);
        button.emit_clicked();
        let change = guide.event().unwrap();
        guide.close();
        let mut second = runtime.create_panel().unwrap();
        second.show(&panel);
        super::settle_layout();
        keys(&window())
            .emit_by_name::<bool>("key-pressed", &[&gdk::Key::Escape, &0u32, &M::empty()]);
        let closed = second.event().unwrap();
        second.close();
        set_provider_high_contrast(false);
        verify_for_surface(
            provider,
            mode,
            high.then(strong),
            [idle, lit, plain],
            [held, released, change, closed],
            (!WidgetExt::display(&first).is_composited()).then_some(tessera_ui::Platform::Linux),
        );
    }
}
