// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/segmented_search.rs: mod tests {
use crate::support::test_helpers::{
    TestWindow, assert_rgb_near, default_guard, display_test, paint_widget, pixel_rgb, resolved,
};
use gtk4::prelude::*;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color, ColorSpec, Spacing};
use tessera_ui_gtk_toolkit::preferences::style::{WINDOW_CLASS, XFCE_CLASS};
use tessera_ui_tables::gtk::XfceGreybird;

const THEME: &str = "\
@define-color theme_bg_color rgb(236, 236, 236);
@define-color theme_base_color rgb(255, 255, 255);
@define-color theme_fg_color rgb(60, 60, 60);
@define-color theme_selected_fg_color rgb(255, 255, 255);
@define-color borders rgb(186, 186, 186);
/* A large radio: the 1 px arc then covers the pixel at its widest point whole, so the ring
   keeps its colour instead of blending with the fill (a 14 px circle reaches 87 % at best). */
radio { min-width: 120px; min-height: 120px; }
";

/// A checked radio uses a light dot, dark fill, and the Greybird border.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_checked_radio_is_a_grey_ring_around_an_ink_dot() {
    display_test(
        "xfce_checked_radio_is_a_grey_ring_around_an_ink_dot",
        || {
            let _guard = default_guard(None);
            // Above the theme's own definitions of these names.
            let theme = gtk4::CssProvider::new();
            theme.load_from_string(THEME);
            let display = gtk4::gdk::Display::default().expect("a display");
            gtk4::style_context_add_provider_for_display(
                &display,
                &theme,
                gtk4::STYLE_PROVIDER_PRIORITY_USER,
            );
            let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
            let check = gtk4::CheckButton::new();
            let other = gtk4::CheckButton::new();
            other.set_group(Some(&check));
            check.set_active(true);
            win.window.set_child(Some(&check));
            win.present_and_settle();
            let radio = check.first_child().expect("the radio node");
            let (bytes, w, h) = paint_widget(&win.window, &radio);
            let mid = h / 2;
            // An unchecked radio keeps the Greybird border: some pixel of
            // its arc is the theme's grey, as on the checked ring.
            win.window.set_child(Some(&other));
            win.present_and_settle();
            let bare = other.first_child().expect("the bare radio node");
            let (bare_bytes, bare_w, bare_h) = paint_widget(&win.window, &bare);
            gtk4::style_context_remove_provider_for_display(&display, &theme);
            let bare_border = (0..bare_h).any(|y| {
                (0..bare_w).any(|x| {
                    pixel_rgb(&bare_bytes, bare_w, x, y)
                        .iter()
                        .all(|channel| (182..=188).contains(channel))
                })
            });
            let probe = |x, y| pixel_rgb(&bare_bytes, bare_w, x, y);
            assert!(
                bare_border,
                "unchecked radio keeps the grey border: {bare_w}x{bare_h} edge {:?} {:?} {:?} {:?}",
                probe(0, bare_h / 2),
                probe(1, bare_h / 2),
                probe(bare_w / 2, 0),
                probe(bare_w / 2, 1)
            );
            let grey_ring = (0..h).any(|y| {
                (0..w).any(|x| {
                    pixel_rgb(&bytes, w, x, y)
                        .iter()
                        .all(|channel| (182..=190).contains(channel))
                })
            });
            assert!(grey_ring, "grey ring near RGB 186");
            assert_rgb_near(
                pixel_rgb(&bytes, w, w / 2, mid),
                PreviewColor(255, 255, 255),
                "dot",
            );
            assert_rgb_near(
                pixel_rgb(&bytes, w, w / 2, 2),
                PreviewColor(60, 60, 60),
                "fill",
            );
        },
    );
}

/// The nodes of a `GtkToggleButton` are `button.toggle`: the folds and the segmented tabs
/// must take the XFCE rules from the computed style, not from a `togglebutton` node.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_toggle_buttons_take_the_fold_and_segment_rules() {
    display_test(
        "xfce_toggle_buttons_take_the_fold_and_segment_rules",
        || {
            let _guard = default_guard(None);
            let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
            let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            let card = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            card.add_css_class("tessera-fold-card");
            let fold = gtk4::ToggleButton::with_label("Fold");
            fold.add_css_class("tessera-fold");
            card.append(&fold);
            let segc = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            segc.add_css_class("tessera-area-segc");
            let first = gtk4::ToggleButton::with_label("A");
            let second = gtk4::ToggleButton::with_label("B");
            for tab in [&first, &second] {
                let cell = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                cell.add_css_class("tessera-seg-cell");
                cell.append(tab);
                segc.append(&cell);
            }
            root.append(&card);
            root.append(&segc);
            win.window.set_child(Some(&root));
            win.present_and_settle();

            // The fold padding and the tab divider live in the stylesheet: the
            // declaration carries the table's related spacing and a left hairline
            // (none on the first tab), while the painted tab below proves the
            // realized widget honors them.
            let css =
                tessera_ui_gtk_toolkit::preferences::style::segmented_search::xfce_segmented_rules(
                );
            let toggle_pad = XfceGreybird.spacing(Spacing::Related);
            assert!(
                css.contains(&format!(
                    "button.toggle.tessera-fold {{ padding: 0 {toggle_pad}px;"
                )) && css.contains("border-left:")
                    && css.contains("button.toggle:first-child { border-left: none; }"),
                "the fold keeps its padding and the second tab its divider"
            );
            // The accent ring of the GNOME segment does not reach the Greybird one.
            second.set_active(true);
            win.present_and_settle();
            let (bytes, w, h) = paint_widget(&win.window, &second);
            let teal = resolved(ColorSpec::role(Color::Accent), false);
            // The ring of the GNOME segment sits on the inner edge: no pixel of it is the brand.
            for (x, y) in [(w / 2, 0), (w / 2, h - 1), (w - 1, h / 2)] {
                let px = pixel_rgb(&bytes, w, x, y);
                assert!(
                    px[0].abs_diff(teal.0) > 12 || px[1].abs_diff(teal.1) > 12,
                    "a checked tab has no accent ring at ({x}, {y}): {px:?}"
                );
            }
        },
    );
}

/// A grey `@theme_bg_color`: `shade()` then scales the grey alone, so each shade and alpha
/// of the Greybird segment has one expected value per pixel.
const GREY_THEME: &str = "\
@define-color theme_bg_color rgb(100, 100, 100);
@define-color borders rgb(186, 186, 186);
";
const GREY: u8 = 100;

/// `shade(@theme_bg_color, factor)` of [`GREY_THEME`].
fn shade(factor: f32) -> f32 {
    (f32::from(GREY) * factor).min(255.0)
}

fn grey(value: f32) -> PreviewColor {
    let v = value.round() as u8;
    PreviewColor(v, v, v)
}

/// The segmented filter paints the shades and alphas of the named Greybird table: the rest
/// gradient under a white highlight, the checked gradient under a dark inset, and the dark
/// scheme's checked gradient. The gradients are read back from the painted pixels, the inset
/// from the render nodes, since the renderer decides whether a 1 px blur is drawn.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_segment_paints_the_named_greybird_mix() {
    use tessera_ui_tables::gtk::DARK_CLASS;
    use tessera_ui_tables::gtk::XfceGreybird;

    display_test("xfce_segment_paints_the_named_greybird_mix", || {
        let _guard = default_guard(None);
        let theme = gtk4::CssProvider::new();
        theme.load_from_string(GREY_THEME);
        let display = gtk4::gdk::Display::default().expect("a display");
        gtk4::style_context_add_provider_for_display(
            &display,
            &theme,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );
        let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
        let segc = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        segc.add_css_class("tessera-area-segc");
        let first = gtk4::ToggleButton::with_label("A");
        let second = gtk4::ToggleButton::with_label("B");
        segc.append(&first);
        segc.append(&second);
        win.window.set_child(Some(&segc));
        win.present_and_settle();

        let (top, bottom) = XfceGreybird::SEGMENT_REST_SHADES;
        let (bytes, w, h) = paint_widget(&win.window, &segc);
        // The middle of the first tab: no divider, no rounded corner.
        let x = w / 4;
        // Row 1 is under the top border: the gradient's top under the white highlight.
        let lit = XfceGreybird::SEGMENT_HIGHLIGHT_ALPHA;
        let near_top = shade(top) + (shade(bottom) - shade(top)) * 1.5 / h as f32;
        assert_rgb_near(
            pixel_rgb(&bytes, w, x, 1),
            grey(near_top * (1.0 - lit) + 255.0 * lit),
            "rest gradient top under the highlight",
        );
        let near_bottom = shade(bottom) + (shade(top) - shade(bottom)) * 1.5 / h as f32;
        assert_rgb_near(
            pixel_rgb(&bytes, w, x, h - 2),
            grey(near_bottom),
            "rest gradient bottom",
        );

        second.set_active(true);
        win.present_and_settle();
        let checked_bottom = |bytes: &[u8], w: usize, h: usize, shades: (f32, f32)| {
            let end = shade(shades.1) + (shade(shades.0) - shade(shades.1)) * 0.5 / h as f32;
            assert_rgb_near(
                pixel_rgb(bytes, w, w / 2, h - 1),
                grey(end),
                "checked gradient bottom",
            );
        };
        let (bytes, w, h) = paint_widget(&win.window, &second);
        checked_bottom(&bytes, w, h, XfceGreybird::SEGMENT_CHECKED_SHADES);
        // The dark inset over the top of a checked tab is read from the render nodes the tab
        // hands the renderer: a 1 px blur is drawn by the GL renderers and dropped by cairo.
        let insets = inset_shadows(&second);
        assert!(
            insets.iter().any(|inset| {
                let color = inset.color();
                (color.alpha() - XfceGreybird::SEGMENT_PRESSED_ALPHA).abs() < 0.01
                    && color.red() < 0.5
                    && inset.dy() > 0.0
                    && inset.blur_radius() > 0.0
            }),
            "a checked tab is pressed in by a dark inset of the named alpha: {:?}",
            insets
                .iter()
                .map(|inset| (inset.color(), inset.dy(), inset.blur_radius()))
                .collect::<Vec<_>>()
        );

        win.window.add_css_class(DARK_CLASS);
        win.present_and_settle();
        let (bytes, w, h) = paint_widget(&win.window, &second);
        checked_bottom(&bytes, w, h, XfceGreybird::SEGMENT_CHECKED_DARK_SHADES);
        gtk4::style_context_remove_provider_for_display(&display, &theme);
    });
}

/// The inset shadows `widget` paints, read from its render nodes.
fn inset_shadows(widget: &impl IsA<gtk4::Widget>) -> Vec<gtk4::gsk::InsetShadowNode> {
    use gtk4::gdk::prelude::PaintableExt;
    use gtk4::gsk;
    fn walk(node: &gsk::RenderNode, found: &mut Vec<gsk::InsetShadowNode>) {
        if let Some(inset) = node.downcast_ref::<gsk::InsetShadowNode>() {
            found.push(inset.clone());
        } else if let Some(container) = node.downcast_ref::<gsk::ContainerNode>() {
            for index in 0..container.n_children() {
                walk(&container.child(index), found);
            }
        } else if let Some(child) = node
            .downcast_ref::<gsk::TransformNode>()
            .map(|node| node.child())
            .or_else(|| {
                node.downcast_ref::<gsk::ClipNode>()
                    .map(|node| node.child())
            })
            .or_else(|| {
                node.downcast_ref::<gsk::RoundedClipNode>()
                    .map(|node| node.child())
            })
            .or_else(|| {
                node.downcast_ref::<gsk::OpacityNode>()
                    .map(|node| node.child())
            })
            .or_else(|| {
                node.downcast_ref::<gsk::DebugNode>()
                    .map(|node| node.child())
            })
        {
            walk(&child, found);
        }
    }
    let widget = widget.upcast_ref::<gtk4::Widget>();
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(
        &snapshot,
        f64::from(widget.width().max(1)),
        f64::from(widget.height().max(1)),
    );
    let mut found = Vec::new();
    if let Some(node) = snapshot.to_node() {
        walk(&node, &mut found);
    }
    found
}
