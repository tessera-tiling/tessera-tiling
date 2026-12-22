// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

use gtk4::gdk::prelude::PaintableExt;
use gtk4::prelude::*;

/// Writes live widget geometry, computed text color, and rendered surface/radius samples, with
/// each widget's parent, mapped state, icon name, whether that icon loaded, and scroll offset.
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
    let rendered = Rendered {
        pixels: &pixels,
        width: pixel_width,
        height: pixel_height,
        scale_x,
        scale_y,
    };

    let dpi = gtk4::Settings::default()
        .map(|settings| f64::from(settings.gtk_xft_dpi()) / 1024.0)
        .filter(|dpi| *dpi > 0.0)
        .unwrap_or(96.0);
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
        let (button_fill, button_radius) = if painted {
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
            // Client-side decorations may leave a translucent shadow at the outer corner.
            [
                (2.0, f64::from(height) - 2.0),
                (12.0, f64::from(height) / 2.0),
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
        } else {
            button_fill
        };
        let foreground = widget
            .is::<gtk4::Label>()
            .then(|| rgba_json(widget.color()));
        let image = widget.downcast_ref::<gtk4::Image>();
        let icon = image
            .and_then(|image| image.icon_name())
            .map(|name| json_str(&name));
        let icon_loaded = image.and_then(icon_loaded);
        let scroll = widget
            .downcast_ref::<gtk4::ScrolledWindow>()
            .map(|scrolled| scrolled.vadjustment().value());
        let radius = if matches!(css_name.as_str(), "button" | "spinbutton") {
            button_radius.or_else(|| rendered.border_radius_px(x, y, box_width))
        } else if painted && widget.is_mapped() {
            Some(button_radius.unwrap_or(0.0))
        } else {
            button_radius
        };
        let state = widget.state_flags();
        entries.push(format!(
            "{{\"type\":{},\"css_name\":{},\"classes\":[{}],\"x\":{x},\"y\":{y},\"width\":{},\"height\":{},\"font_px\":{},\"text\":{},\"surface_rgba\":{},\"foreground_rgba\":{},\"border_radius_px\":{},\"parent\":{},\"mapped\":{},\"hovered\":{},\"pressed\":{},\"icon\":{},\"icon_loaded\":{},\"scroll\":{}}}",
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
            icon.unwrap_or_else(|| "null".to_owned()),
            icon_loaded_json(icon_loaded),
            scroll.map_or("null".to_owned(), |value| format!("{value:.1}")),
        ));
    }
    std::fs::write(path, format!("[\n{}\n]\n", entries.join(",\n")))
        .expect("the measure file is written");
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
    let mut radius = None;
    let mut nodes: Vec<_> = [background, frame.to_node()]
        .into_iter()
        .flatten()
        .collect();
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
    (fill, radius)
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

/// The rendered surface a radius probe reads: its pixels with their size and scale.
struct Rendered<'a> {
    pixels: &'a [u8],
    width: usize,
    height: usize,
    scale_x: f64,
    scale_y: f64,
}

impl Rendered<'_> {
    /// The corner radius at (`x`, `y`) for a widget `widget_width` wide, if the pixels show one.
    fn border_radius_px(&self, x: f64, y: f64, widget_width: f64) -> Option<f64> {
        let left = (x * self.scale_x).round() as usize;
        let top = (y * self.scale_y).round() as usize;
        let row = (y * self.scale_y).round() as usize;
        let span = (widget_width * self.scale_x).round() as usize;
        if left >= self.width || row >= self.height || span < 2 {
            return None;
        }
        let corner = pixel_rgb(self.pixels, self.width, left, top)?;
        let middle = pixel_rgb(self.pixels, self.width, left + span / 2, row)?;
        let contrast = color_distance(corner, middle);
        if contrast < 8 {
            return None;
        }
        let threshold = contrast / 2;
        (1..span / 2)
            .find(|offset| {
                pixel_rgb(self.pixels, self.width, left + offset, row)
                    .is_some_and(|pixel| color_distance(corner, pixel) >= threshold)
            })
            .map(|offset| ((offset as f64 / self.scale_x) * 100.0).round() / 100.0)
    }
}

fn pixel_rgb(pixels: &[u8], width: usize, x: usize, y: usize) -> Option<[u8; 3]> {
    if x >= width || (y * width + x) * 4 + 3 >= pixels.len() {
        return None;
    }
    let index = (y * width + x) * 4;
    Some([pixels[index + 2], pixels[index + 1], pixels[index]])
}

fn color_distance(left: [u8; 3], right: [u8; 3]) -> u8 {
    left.into_iter()
        .zip(right)
        .map(|(left, right)| left.abs_diff(right))
        .max()
        .unwrap_or(0)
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

    #[test]
    fn icon_loaded_serializes_without_a_display() {
        assert_eq!(icon_loaded_json(None), "null");
        assert_eq!(icon_loaded_json(Some(true)), "true");
        assert_eq!(icon_loaded_json(Some(false)), "false");
    }
}
