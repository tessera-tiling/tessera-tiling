// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

use gtk4::gdk::prelude::PaintableExt;
use gtk4::prelude::*;

pub fn hud_count(name: &str) -> Option<bool> {
    match name {
        "10-aviso-na-tela-troca-de-layout" => Some(false),
        "10-aviso-na-tela-com-contagem-de-janelas" => Some(true),
        _ => None,
    }
}

/// The notice is a separate native window, outside the preferences widget tree.
pub fn dump_hud(
    window: &gtk4::Window,
    path: &Path,
    count: bool,
    design: tessera_ui::Design,
    lang: &str,
) {
    use std::time::Duration;
    use tessera_core::{geometry::Rect, layout::LayoutId};
    use tessera_ui::{
        HudSurface,
        hud::{Hud, HudNotice},
        toolkit::drawn::DrawnValues,
    };
    use tessera_ui_gtk_toolkit::GtkHud;

    let app = window
        .application()
        .expect("the preview belongs to an application");
    let localizer = tessera_i18n::Localizer::with_locale(lang);
    let kind = std::env::var("TESSERA_NOTICE_CAPTURE_KIND").ok();
    let notice = kind
        .as_deref()
        .and_then(|kind| tessera_ui_test_support::conformance::preview_notice(kind, &localizer))
        .unwrap_or_else(|| {
            HudNotice::layout_card(LayoutId::Tall, None, count.then_some(3), &localizer)
        });
    let ignored = kind.is_some();
    let hud = GtkHud::with_options(
        &app,
        DrawnValues::for_design(design),
        Duration::from_secs(30),
        &localizer,
    );
    hud.place_within(
        Rect::new(0, 0, window.width() as u32, window.height() as u32).expect("nonempty preview"),
    );
    hud.show(&Hud::tree(&notice));
    super::preferences_state_driver::settle_rounds(10, Duration::from_millis(50));
    let card = hud.window();
    let present = card.is_mapped() && card.width() > 0 && card.height() > 0;
    if ignored {
        assert!(present, "the ignored-settings notice is mapped");
        let widget: &gtk4::Widget = card.upcast_ref();
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(widget)).snapshot(
            &snapshot,
            f64::from(card.width()),
            f64::from(card.height()),
        );
        let node = snapshot.to_node().expect("the notice has a render node");
        let renderer = card
            .native()
            .and_then(|native| native.renderer())
            .expect("notice renderer");
        let texture = renderer.render_texture(&node, None);
        texture
            .save_to_png(path.with_extension("notice.png"))
            .expect("notice PNG");
    }
    std::fs::write(
        path.with_extension("state.json"),
        format!(r#"{{"present":{present}}}"#),
    )
    .expect("the notice measurement is written");
    hud.destroy();
}

/// Writes live widget geometry, computed text color, and rendered surface/radius samples, with
/// each widget's parent, mapped state, whether it answers a press, icon name, whether that icon
/// loaded, and scroll offset.
pub fn dump(root: &gtk4::Widget, path: &Path) {
    let owner = root
        .root()
        .and_then(|root| root.downcast::<gtk4::Window>().ok())
        .expect("the measured widget has a window root");
    let width = root.width().max(1);
    let height = root.height().max(1);
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(root)).snapshot(&snapshot, f64::from(width), f64::from(height));
    let node = snapshot.to_node().expect("the preview has a render node");
    let renderer = owner
        .native()
        .and_then(|native| native.renderer())
        .expect("the preview has a renderer");
    let texture = renderer.render_texture(
        &node,
        Some(&gtk4::graphene::Rect::new(
            0.0,
            0.0,
            width as f32,
            height as f32,
        )),
    );
    let (pixel_width, pixel_height) = (texture.width() as usize, texture.height() as usize);
    let (scale_x, scale_y) = (
        pixel_width as f64 / f64::from(width),
        pixel_height as f64 / f64::from(height),
    );
    let mut pixels = vec![0; pixel_width * pixel_height * 4];
    texture.download(&mut pixels, pixel_width * 4);

    let dpi = gtk4::Settings::default()
        .map(|settings| f64::from(settings.gtk_xft_dpi()) / 1024.0)
        .filter(|dpi| *dpi > 0.0)
        .unwrap_or(96.0);
    let settings = gtk4::Settings::default().expect("the preview has a display");
    let animated = settings.is_gtk_enable_animations();
    settings.set_gtk_enable_animations(false);
    let mut entries = Vec::new();
    // The box and the own paint of each entry; a parent always stands before its children.
    let mut faces: Vec<Face> = Vec::new();
    for (widget, parent) in descendants(root) {
        let description = widget.pango_context().font_description();
        let font_px = description.map(|description| {
            let size = f64::from(description.size()) / f64::from(gtk4::pango::SCALE);
            if description.is_size_absolute() {
                size
            } else {
                size * dpi / 72.0
            }
        });
        let text = widget
            .downcast_ref::<gtk4::Label>()
            .map(|label| label.text().to_string())
            .or_else(|| {
                widget
                    .downcast_ref::<gtk4::Window>()
                    .and_then(|window| window.title())
                    .map(Into::into)
            })
            .or_else(|| {
                widget
                    .downcast_ref::<gtk4::Button>()
                    .and_then(|button| button.label())
                    .map(Into::into)
            });
        // The border box, as the prototype measures it: `Widget::width` leaves out CSS padding.
        let (x, y, box_width, box_height) =
            widget
                .compute_bounds(root)
                .map_or((0.0, 0.0, 0.0, 0.0), |bounds| {
                    (
                        f64::from(bounds.x()),
                        f64::from(bounds.y()),
                        f64::from(bounds.width()),
                        f64::from(bounds.height()),
                    )
                });
        let classes: Vec<String> = widget
            .css_classes()
            .iter()
            .map(|class| json_str(class))
            .collect();
        let css_name = widget.css_name();
        // Labels and separators carry the sidebar pills, keycaps, tags and rules, painted by CSS alone.
        let painted = matches!(
            css_name.as_str(),
            "button" | "spinbutton" | "label" | "separator"
        );
        // Any other widget reports the ground its own style paints, as a card does. A layout box
        // paints none: a pixel inside it belongs to a child or to the surface behind.
        let (fill, corner) = if widget.is_mapped() {
            control_paint(&widget, box_width, box_height, &renderer)
        } else {
            (None, None)
        };
        let painted = painted || fill.is_some_and(|[.., alpha]| alpha > 0);
        let bounds = [x, y, x + box_width, y + box_height];
        let (own_fill, radius) = if painted {
            (fill, corner)
        } else if widget.is_mapped() && widget.has_css_class("tessera-drawn-card") {
            group_paint(&faces, parent, bounds)
        } else {
            (None, None)
        };
        faces.push(Face {
            parent,
            bounds,
            paint: painted.then_some((fill, corner)),
        });
        let surface = if css_name == "window" {
            // Left of the scrollbar, which fades in over the right edge after a change of page.
            // Client-side decorations may leave a translucent shadow there: then nearer the edge.
            [
                (12.0, f64::from(height) / 2.0),
                (2.0, f64::from(height) - 2.0),
            ]
            .into_iter()
            .find_map(|(right_inset, sample_y)| {
                pixel_rgba(
                    &pixels,
                    pixel_width,
                    (f64::from(width) - right_inset) * scale_x,
                    sample_y * scale_y,
                )
                .filter(|rgba| rgba[3] == 255)
            })
        } else if widget.has_css_class("tessera-sidebar") {
            pixel_rgba(
                &pixels,
                pixel_width,
                (x + 2.0) * scale_x,
                (y + box_height / 2.0) * scale_y,
            )
        } else if ["tessera-group-frame", "boxed-list", "card"]
            .iter()
            .any(|class| widget.has_css_class(class))
        {
            // The gate measures the card itself. Keep a transparent style sample without
            // treating this widget as an opaque ancestor of a card inside it.
            own_fill.or(fill)
        } else {
            own_fill
        };
        let foreground = widget
            .is::<gtk4::Label>()
            .then(|| rgba_json(widget.color()));
        let label = widget.downcast_ref::<gtk4::Label>();
        let text_need = label.map(|label| text_need(label) + box_width - f64::from(label.width()));
        let text_at = label.map(|label| {
            let (at, width) = text_at(label);
            (x + (box_width - f64::from(label.width())) / 2.0 + at, width)
        });
        let image = widget.downcast_ref::<gtk4::Image>();
        let icon = image
            .and_then(|image| image.icon_name())
            .map(|name| json_str(&name));
        let icon_loaded = image.and_then(icon_loaded);
        let scroll = widget
            .downcast_ref::<gtk4::ScrolledWindow>()
            .map(|scrolled| scrolled.vadjustment().value());
        let radius = match css_name.as_str() {
            "button" | "spinbutton" => radius,
            _ if painted && widget.is_mapped() => Some(radius.unwrap_or(0.0)),
            _ => radius,
        };
        let state = widget.state_flags();
        entries.push(format!(
            "{{\"type\":{},\"css_name\":{},\"classes\":[{}],\"x\":{x},\"y\":{y},\"width\":{},\"height\":{},\"font_px\":{},\"text\":{},\"surface_rgba\":{},\"foreground_rgba\":{},\"border_radius_px\":{},\"parent\":{},\"mapped\":{},\"hovered\":{},\"pressed\":{},\"press\":{},\"icon\":{},\"icon_loaded\":{},\"scroll\":{},\"text_need_px\":{},\"text_x\":{},\"text_width\":{}}}",
            json_str(widget.type_().name()),
            json_str(&css_name),
            classes.join(","),
            box_width,
            box_height,
            font_px.map_or("null".to_owned(), |px| format!("{px:.2}")),
            text.map_or("null".to_owned(), |text| json_str(&text)),
            surface.map_or("null".to_owned(), rgba_array),
            foreground.unwrap_or_else(|| "null".to_owned()),
            radius.map_or("null".to_owned(), |px| format!("{px:.2}")),
            parent.map_or("null".to_owned(), |index| index.to_string()),
            widget.is_mapped(),
            state.contains(gtk4::StateFlags::PRELIGHT),
            state.contains(gtk4::StateFlags::ACTIVE),
            answers_a_press(&widget),
            icon.unwrap_or_else(|| "null".to_owned()),
            icon_loaded_json(icon_loaded),
            scroll.map_or("null".to_owned(), |value| format!("{value:.1}")),
            text_need.map_or("null".to_owned(), |px| format!("{px:.1}")),
            text_at.map_or("null".to_owned(), |(at, _)| format!("{at:.1}")),
            text_at.map_or("null".to_owned(), |(_, width)| format!("{width:.1}")),
        ));
    }
    settings.set_gtk_enable_animations(animated);
    std::fs::write(path, format!("[\n{}\n]\n", entries.join(",\n")))
        .expect("the measure file is written");
}

/// The width that Pango needs to draw the text of `label` whole. A wrapped text needs the lines it has.
fn text_need(label: &gtk4::Label) -> f64 {
    let layout = label.layout().copy();
    if !label.wraps() || layout.is_ellipsized() {
        layout.set_ellipsize(gtk4::pango::EllipsizeMode::None);
        layout.set_width(-1);
    }
    f64::from(layout.pixel_size().0)
}

/// Where `label` draws its text, from the left edge of the label, and how wide.
fn text_at(label: &gtk4::Label) -> (f64, f64) {
    let (_, text) = label.layout().pixel_extents();
    let at = label.layout_offsets().0 + text.x();
    (f64::from(at), f64::from(text.width()))
}

/// Whether a card or a row answers a click and a key as a button does. A real button is told by its type.
fn answers_a_press(widget: &gtk4::Widget) -> bool {
    let has = |kind: gtk4::glib::Type| {
        widget
            .observe_controllers()
            .into_iter()
            .flatten()
            .any(|controller| controller.type_().is_a(kind))
    };
    !widget.is::<gtk4::Button>()
        && widget.is_focusable()
        && has(gtk4::GestureClick::static_type())
        && has(gtk4::EventControllerKey::static_type())
}

/// Inspect GTK's own CSS render nodes for the control, including controls below the viewport.
#[allow(deprecated)] // Snapshot CSS rendering takes the widget's live style context.
fn control_paint(
    widget: &gtk4::Widget,
    width: f64,
    height: f64,
    renderer: &gtk4::gsk::Renderer,
) -> (Option<[u8; 4]>, Option<f64>) {
    if width <= 0.0 || height <= 0.0 {
        return (None, None);
    }
    let style = widget.style_context();
    let background = gtk4::Snapshot::new();
    background.render_background(&style, 0.0, 0.0, width, height);
    let frame = gtk4::Snapshot::new();
    frame.render_frame(&style, 0.0, 0.0, width, height);

    let background = background.to_node();
    let fill = match &background {
        Some(node) => {
            // Sample the style layer without glyphs, including theme gradients and images.
            let viewport =
                gtk4::graphene::Rect::new(width as f32 / 2.0, height as f32 / 2.0, 1.0, 1.0);
            let pixel = renderer.render_texture(node, Some(&viewport));
            let mut bytes = [0; 4];
            pixel.download(&mut bytes, 4);
            let alpha = u16::from(bytes[3]);
            let channel = |value| {
                (u16::from(value) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0) as u8
            };
            Some([
                channel(bytes[2]),
                channel(bytes[1]),
                channel(bytes[0]),
                bytes[3],
            ])
        }
        None => Some([0, 0, 0, 0]),
    };
    let mut radius = corner([background, frame.to_node()]);
    if radius.is_none() && fill.is_some_and(|[.., alpha]| alpha > 0) {
        // A face with neither a rounded clip nor a border is a plain rectangle.
        radius = Some(0.0);
    }
    if radius.is_none() && widget.is::<gtk4::Button>() {
        radius = [gtk4::StateFlags::PRELIGHT, gtk4::StateFlags::CHECKED]
            .into_iter()
            .find_map(|state| lit_corner(widget, state, width, height));
    }
    (fill, radius)
}

/// The corner of the face that a flat button draws only in `state`: under the pointer, or when a
/// toggle is on. The widget itself takes the state, because a saved style context is a child node
/// of the button, which the rules of its parent do not match. It takes that state alone: a disabled
/// button lights no face, and its corner is the one it has when enabled. [`dump`] holds the
/// animations, so the state shows at once.
#[allow(deprecated)] // The same live style context as `control_paint`.
fn lit_corner(
    widget: &gtk4::Widget,
    state: gtk4::StateFlags,
    width: f64,
    height: f64,
) -> Option<f64> {
    let rest = widget.state_flags();
    widget.set_state_flags(state, true);
    let style = widget.style_context();
    let face = gtk4::Snapshot::new();
    face.render_background(&style, 0.0, 0.0, width, height);
    let edge = gtk4::Snapshot::new();
    edge.render_frame(&style, 0.0, 0.0, width, height);
    widget.set_state_flags(rest, true);
    let face = face.to_node();
    let square = face.is_some().then_some(0.0);
    corner([face, edge.to_node()]).or(square)
}

/// The corner radius of the first rounded clip or border that the render nodes hold.
fn corner(layers: [Option<gtk4::gsk::RenderNode>; 2]) -> Option<f64> {
    let mut radius = None;
    let mut nodes: Vec<_> = layers.into_iter().flatten().collect();
    while let Some(node) = nodes.pop() {
        use gtk4::gsk::{BorderNode, ContainerNode, RenderNodeType, RoundedClipNode};
        match node.node_type() {
            RenderNodeType::ContainerNode => {
                let container = node.downcast::<ContainerNode>().expect("container node");
                nodes.extend(
                    (0..container.n_children())
                        .rev()
                        .map(|i| container.child(i)),
                );
            }
            RenderNodeType::RoundedClipNode => {
                let clip = node
                    .downcast::<RoundedClipNode>()
                    .expect("rounded clip node");
                radius = Some(f64::from(clip.clip().corner()[0].width()));
                nodes.push(clip.child());
            }
            RenderNodeType::BorderNode => {
                let border = node.downcast::<BorderNode>().expect("border node");
                radius.get_or_insert_with(|| f64::from(border.outline().corner()[0].width()));
            }
            _ => {}
        }
    }
    radius
}

/// The box of an entry and the ground and corner its own style paints.
struct Face {
    parent: Option<usize>,
    /// Left, top, right and bottom edge in the window.
    bounds: [f64; 4],
    paint: Option<(Option<[u8; 4]>, Option<f64>)>,
}

/// The ground and the corner that show in a card that paints none: a list draws them once, around
/// the card that holds its rows. The nearest painted box counts only when the card fills its width
/// and reaches its top or its bottom, give or take the border of the box; any other surface behind
/// the card is not its face.
fn group_paint(
    faces: &[Face],
    mut parent: Option<usize>,
    card: [f64; 4],
) -> (Option<[u8; 4]>, Option<f64>) {
    while let Some(face) = parent.map(|index| &faces[index]) {
        if let Some(paint) = face.paint {
            let [left, top, right, bottom] =
                std::array::from_fn(|edge| (face.bounds[edge] - card[edge]).abs() <= 1.0);
            let fills = left && right && (top || bottom);
            return if fills { paint } else { (None, None) };
        }
        parent = face.parent;
    }
    (None, None)
}

/// Every widget under `root`, with the index of its parent in the returned list.
fn descendants(root: &gtk4::Widget) -> Vec<(gtk4::Widget, Option<usize>)> {
    let mut stack = vec![(root.clone(), None)];
    let mut entries = Vec::new();
    while let Some((widget, parent)) = stack.pop() {
        let index = entries.len();
        let mut child = widget.first_child();
        while let Some(next) = child {
            child = next.next_sibling();
            stack.push((next, Some(index)));
        }
        entries.push((widget, parent));
    }
    entries
}

fn pixel_rgba(pixels: &[u8], width: usize, x: f64, y: f64) -> Option<[u8; 4]> {
    let x = x.round() as usize;
    let y = y.round() as usize;
    if x >= width || (y * width + x) * 4 + 3 >= pixels.len() {
        return None;
    }
    let index = (y * width + x) * 4;
    Some([
        pixels[index + 2],
        pixels[index + 1],
        pixels[index],
        pixels[index + 3],
    ])
}

fn rgba_json(color: gtk4::gdk::RGBA) -> String {
    format!(
        "[{}, {}, {}, {}]",
        channel(color.red()),
        channel(color.green()),
        channel(color.blue()),
        channel(color.alpha())
    )
}

fn rgba_array(color: [u8; 4]) -> String {
    format!("[{}, {}, {}, {}]", color[0], color[1], color[2], color[3])
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}
/// `None` means GTK cannot establish an icon load state for the stored representation.
fn icon_loaded(image: &gtk4::Image) -> Option<bool> {
    match image.storage_type() {
        gtk4::ImageType::Empty => Some(false),
        gtk4::ImageType::IconName => image
            .icon_name()
            .map(|name| gtk4::IconTheme::for_display(&image.display()).has_icon(&name)),
        gtk4::ImageType::Gicon => image.gicon().and_then(|icon| {
            icon.downcast::<gtk4::gio::ThemedIcon>()
                .ok()
                .map(|icon| gtk4::IconTheme::for_display(&image.display()).has_gicon(&icon))
        }),
        gtk4::ImageType::Paintable => None,
        _ => None,
    }
}

fn icon_loaded_json(loaded: Option<bool>) -> &'static str {
    match loaded {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    }
}

fn json_str(text: &str) -> String {
    let mut out = String::from("\"");
    for character in text.chars() {
        match character {
            '\"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            character if character < ' ' => out.push_str(&format!("\\u{:04x}", character as u32)),
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use gtk4::prelude::*;

    use super::{dump, icon_loaded, icon_loaded_json};

    #[test]
    fn notice_states_request_the_right_card() {
        assert_eq!(
            super::hud_count("10-aviso-na-tela-troca-de-layout"),
            Some(false)
        );
        assert_eq!(
            super::hud_count("10-aviso-na-tela-com-contagem-de-janelas"),
            Some(true)
        );
        assert_eq!(super::hud_count("unknown"), None);
    }

    #[test]
    fn empty_paintable_is_reported_as_unmeasured() {
        gtk4::init().expect("GTK display is available");
        let paintable = gtk4::gdk::Paintable::new_empty(16, 16);
        let image = gtk4::Image::from_paintable(Some(&paintable));

        assert_eq!(icon_loaded_json(icon_loaded(&image)), "null");
    }

    #[test]
    fn file_gicon_is_reported_as_unmeasured() {
        gtk4::init().expect("GTK display is available");
        let icon = gtk4::gio::FileIcon::new(&gtk4::gio::File::for_path("/tmp/icon.png"));
        let image = gtk4::Image::from_gicon(&icon);

        assert_eq!(icon_loaded_json(icon_loaded(&image)), "null");
    }

    #[test]
    fn icon_loaded_reports_missing_gicon_as_unloaded() {
        gtk4::init().expect("GTK display is available");
        let icon = gtk4::gio::ThemedIcon::new("tessera-test-icon-that-does-not-exist");
        let image = gtk4::Image::from_gicon(&icon);

        assert_eq!(icon_loaded_json(icon_loaded(&image)), "false");
    }

    /// Shows `child` in a window styled by `css` and returns the line of `class` in its dump.
    fn entry_of(css: &str, child: &impl IsA<gtk4::Widget>, class: &str) -> String {
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(css);
        let window = gtk4::Window::new();
        let display = gtk4::prelude::WidgetExt::display(&window);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        window.set_title(Some("A measured title"));
        window.set_child(Some(child));
        window.present();
        while !child.is_mapped() || child.width() == 0 {
            gtk4::glib::MainContext::default().iteration(true);
        }
        let file = tempfile::NamedTempFile::new().expect("a dump file");
        dump(window.upcast_ref(), file.path());
        gtk4::style_context_remove_provider_for_display(&display, &provider);
        window.destroy();
        let written = std::fs::read_to_string(file.path()).expect("the dump is written");
        written
            .lines()
            .find(|line| line.contains(&format!("\"{class}\"")))
            .unwrap_or_else(|| panic!("no {class} in {written}"))
            .to_owned()
    }

    #[test]
    fn window_text_reports_the_native_title() {
        gtk4::init().expect("GTK display is available");
        let entry = entry_of("", &gtk4::Label::new(Some("Other")), "GtkWindow");
        assert!(entry.contains(r#""text":"A measured title""#));
    }

    #[test]
    fn a_scrollbar_at_the_right_edge_is_not_the_ground_of_the_window() {
        gtk4::init().expect("GTK display is available");
        let bar = gtk4::Box::builder()
            .halign(gtk4::Align::End)
            .width_request(9)
            .css_classes(["test-bar"])
            .build();
        let page = gtk4::Overlay::builder()
            .width_request(200)
            .height_request(100)
            .build();
        page.add_overlay(&bar);
        let css = "window { background-color: #3b3e3f; } .test-bar { background-color: #6d7273; }";
        let entry = entry_of(css, &page, "GtkWindow");
        assert!(
            entry.contains(r#""surface_rgba":[59, 62, 63, 255]"#),
            "{entry}"
        );
    }

    #[test]
    fn a_card_that_answers_a_click_and_a_key_says_so_and_a_button_or_a_plain_card_does_not() {
        gtk4::init().expect("GTK display is available");
        let plain = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let pressed = gtk4::Box::builder().focusable(true).build();
        pressed.add_controller(gtk4::GestureClick::new());
        pressed.add_controller(gtk4::EventControllerKey::new());
        for (widget, press) in [
            (plain.upcast::<gtk4::Widget>(), false),
            (pressed.upcast(), true),
            (gtk4::Button::new().upcast(), false),
        ] {
            widget.add_css_class("test-press");
            widget.set_size_request(40, 40);
            let entry = entry_of("", &widget, "test-press");
            assert!(entry.contains(&format!("\"press\":{press},")), "{entry}");
        }
    }

    fn assert_paint(entry: &str, ground: &str, corner: &str) {
        for field in [
            format!("\"surface_rgba\":{ground},"),
            format!("\"border_radius_px\":{corner},"),
        ] {
            assert!(entry.contains(&field), "no {field} in {entry}");
        }
    }

    /// The box around a key cap paints nothing, so it reports nothing: the ground behind the key is
    /// read from the card, with the corner of the card, and not from a pixel of the key.
    #[test]
    fn only_a_widget_that_paints_a_ground_reports_it() {
        gtk4::init().expect("GTK display is available");
        let css = ".test-card { background-color: #343437; border-radius: 6px; }";
        for (class, ground, corner) in [
            ("test-card", "[52, 52, 55, 255]", "6.00"),
            ("test-around", "null", "null"),
        ] {
            let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            card.add_css_class("test-card");
            let around_the_key = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            around_the_key.add_css_class("test-around");
            around_the_key.append(&gtk4::Label::new(Some("Shift")));
            card.append(&around_the_key);
            assert_paint(&entry_of(css, &card, class), ground, corner);
        }
    }

    #[test]
    fn a_transparent_group_frame_reports_its_measured_alpha() {
        gtk4::init().expect("GTK display is available");
        let frame = gtk4::Frame::new(None);
        frame.add_css_class("tessera-group-frame");
        frame.set_child(Some(&gtk4::Label::new(Some("Row"))));
        let entry = entry_of(
            ".tessera-group-frame { background: transparent; }",
            &frame,
            "tessera-group-frame",
        );
        assert!(entry.contains(r#""surface_rgba":[0, 0, 0, 0]"#));
    }

    #[test]
    fn a_transparent_boxed_list_reports_its_measured_alpha() {
        gtk4::init().expect("GTK display is available");
        let list = gtk4::ListBox::new();
        list.add_css_class("boxed-list");
        list.append(&gtk4::Label::new(Some("Row")));
        let entry = entry_of(
            ".boxed-list { background: transparent; }",
            &list,
            "boxed-list",
        );
        assert!(entry.contains(r#""surface_rgba":[0, 0, 0, 0]"#));
    }

    /// The list draws the ground and the corner once, around the card that holds the rows. A card
    /// on a larger surface shows no face of its own and stays unmeasured.
    #[test]
    fn a_bare_card_reports_the_group_drawn_around_it_and_no_other_surface() {
        gtk4::init().expect("GTK display is available");
        let css =
            ".test-group { background: #343437; border: 1px solid #111; border-radius: 6px; }";
        for (inset, ground, corner) in [(0, "[52, 52, 55, 255]", "6.00"), (20, "null", "null")] {
            let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            card.add_css_class("tessera-drawn-card");
            card.set_margin_start(inset);
            card.append(&gtk4::Label::new(Some("Row")));
            let group = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            group.add_css_class("test-group");
            group.append(&card);
            // One more row below the card, as the preset list has: the card is a slice of the group.
            group.append(&gtk4::Label::new(Some("Add")));
            assert_paint(&entry_of(css, &group, "tessera-drawn-card"), ground, corner);
        }
    }

    /// A flat button shows its corner when the pointer lights its face, and a toggle when it is on;
    /// a rule of its parent holds in that state too; a plain fill is square; a button whose style
    /// draws no face in any state has no corner to report. The state of the button stays.
    #[test]
    fn a_button_reports_the_corner_of_the_face_that_its_style_draws() {
        gtk4::init().expect("GTK display is available");
        let css = "button.test-key { all: unset; }
            button.test-flat:hover, button.test-toggle:checked { background: #343437; border-radius: 6px; }
            button.test-child { border-radius: 9px; }
            box > button.test-child { border-radius: 0; }
            button.test-child:hover:not(:disabled) { background: #343437; }
            button.test-square { background: #343437; }";
        for (class, ground, corner) in [
            ("test-flat", "[0, 0, 0, 0]", "6.00"),
            ("test-toggle", "[0, 0, 0, 0]", "6.00"),
            ("test-child", "[0, 0, 0, 0]", "0.00"),
            ("test-square", "[52, 52, 55, 255]", "0.00"),
            ("test-none", "[0, 0, 0, 0]", "null"),
        ] {
            let button = gtk4::ToggleButton::with_label("Remove");
            button.set_css_classes(&["test-key", class]);
            button.set_sensitive(class != "test-child");
            let parent = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            parent.append(&button);
            let entry = entry_of(css, &parent, class);
            assert_paint(&entry, ground, corner);
            let lit = gtk4::StateFlags::PRELIGHT | gtk4::StateFlags::CHECKED;
            assert!(!button.state_flags().intersects(lit), "{class} stays lit");
            assert_eq!(button.is_sensitive(), class != "test-child", "{class}");
        }
    }

    #[test]
    fn icon_loaded_serializes_without_a_display() {
        assert_eq!(icon_loaded_json(None), "null");
        assert_eq!(icon_loaded_json(Some(true)), "true");
        assert_eq!(icon_loaded_json(Some(false)), "false");
    }
}
