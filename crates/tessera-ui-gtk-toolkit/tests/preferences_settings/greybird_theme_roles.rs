// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use crate::support::{OpenPreferences, settle_until};

fn rgb8(color: &gtk4::gdk::RGBA) -> [u8; 3] {
    [color.red(), color.green(), color.blue()].map(|v| (v * 255.0).round() as u8)
}

/// What the XFCE window paints under the installed theme `name`: its ground pixel and its
/// text colour, next to the theme's own `@theme_bg_color` and `@theme_fg_color`.
#[allow(deprecated)]
fn under_theme(name: &str) -> ([u8; 3], [u8; 3], [u8; 3], [u8; 3]) {
    let settings = gtk4::Settings::default().expect("GTK settings");
    settings.set_gtk_theme_name(Some(name));
    let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
        .id(&format!("settings.theme.{name}"))
        .open();
    let root = open.window.upcast_ref::<gtk4::Widget>();
    let context = root.style_context();
    let theme_bg = rgb8(
        &context
            .lookup_color("theme_bg_color")
            .expect("theme_bg_color"),
    );
    let theme_fg = rgb8(
        &context
            .lookup_color("theme_fg_color")
            .expect("theme_fg_color"),
    );
    let provider = gtk4::CssProvider::new();
    provider.load_from_data("@define-color session_sidebar shade(@theme_bg_color, 1.07);");
    context.add_provider(&provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let card = rgb8(&context.lookup_color("theme_base_color").unwrap());
    let sidebar = rgb8(&context.lookup_color("session_sidebar").unwrap());
    let fixture = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let dim = gtk4::Label::new(Some("Dim"));
    dim.add_css_class("dim-label");
    let secondary = gtk4::Label::new(Some("Secondary"));
    secondary.add_css_class("tessera-secondary");
    let group = gtk4::Label::new(Some("Group"));
    group.add_css_class("tessera-group-title");
    let list = gtk4::ListBox::new();
    let group_header = group.clone();
    list.set_header_func(move |row, _| row.set_header(Some(&group_header)));
    list.append(&gtk4::Label::new(Some("Row")));
    let sidebar_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    sidebar_box.add_css_class("tessera-sidebar");
    sidebar_box.append(&list);
    fixture.append(&dim);
    fixture.append(&secondary);
    fixture.append(&sidebar_box);
    let fixture_window = gtk4::Window::new();
    fixture_window.add_css_class(tessera_ui_gtk_toolkit::preferences::style::WINDOW_CLASS);
    fixture_window.add_css_class(tessera_ui_gtk_toolkit::preferences::style::XFCE_CLASS);
    if name.ends_with("-dark") {
        fixture_window.add_css_class(tessera_ui_tables::gtk::DARK_CLASS);
    }
    fixture_window.set_child(Some(&fixture));
    fixture_window.present();
    settle_until("the role labels to map", || {
        dim.is_mapped() && group.is_mapped()
    });
    for (label, ground) in [(&dim, theme_bg), (&secondary, card), (&group, sidebar)] {
        let color = label.color();
        let alpha = f64::from(color.alpha());
        let bg = ground.map(f64::from);
        let fg = rgb8(&color).map(f64::from);
        let ink = std::array::from_fn(|i| bg[i] + alpha * (fg[i] - bg[i]));
        let ratio = tessera_ui::wcag::contrast_ratio(ink, bg);
        assert!(
            ratio >= 4.5,
            "{name} {:?} {ground:?}: {ratio}",
            label.css_classes()
        );
    }
    fixture_window.destroy();
    // An allocated, mapped window has no render node until its first frame draws it, and a
    // `WidgetPaintable` of it snapshots nothing until then.
    let mut painted = None;
    settle_until("the XFCE window to paint its theme", || {
        if !(root.is_mapped() && root.width() > 0 && rgb8(&root.color()) == theme_fg) {
            return false;
        }
        let snapshot = gtk4::Snapshot::new();
        gtk4::gdk::prelude::PaintableExt::snapshot(
            &gtk4::WidgetPaintable::new(Some(root)),
            &snapshot,
            f64::from(root.width()),
            f64::from(root.height()),
        );
        painted = snapshot.to_node();
        painted.is_some()
    });
    let node = painted.expect("the window painted");
    let (w, h) = (root.width().max(1), root.height().max(1));
    let texture = open
        .window
        .native()
        .and_then(|native| native.renderer())
        .expect("a renderer")
        .render_texture(
            &node,
            Some(&gtk4::graphene::Rect::new(0.0, 0.0, w as f32, h as f32)),
        );
    let (tw, th) = (texture.width() as usize, texture.height() as usize);
    let mut bytes = vec![0u8; tw * th * 4];
    texture.download(&mut bytes, tw * 4);
    let idx = ((th - 3) * tw + (tw - 3)) * 4;
    let ground = [bytes[idx + 2], bytes[idx + 1], bytes[idx]];
    let text = rgb8(&root.color());
    open.window.destroy();
    (ground, text, theme_bg, theme_fg)
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 3)
}

/// Switching the installed theme from Greybird to Greybird-dark changes the window ground
/// and text to the roles of that theme, with no rebuild.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_window_roles_follow_greybird_and_greybird_dark() {
    if !crate::test_env::require_profile(
        "xfce_window_roles_follow_greybird_and_greybird_dark",
        &["x11-bare", "x11", "all"],
    ) {
        crate::test_env::unrun(
            "xfce_window_roles_follow_greybird_and_greybird_dark",
            "x11-bare|x11|all",
            "unsupported session profile",
        );
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let original = gtk4::Settings::default().and_then(|s| s.gtk_theme_name());
        let (light_ground, light_text, light_bg, light_fg) = under_theme("Greybird");
        let (dark_ground, dark_text, dark_bg, dark_fg) = under_theme("Greybird-dark");
        gtk4::Settings::default()
            .expect("GTK settings")
            .set_gtk_theme_name(original.as_deref());

        assert_ne!(light_bg, dark_bg, "the two themes name different grounds");
        assert!(
            near(light_ground, light_bg),
            "Greybird ground {light_ground:?} vs {light_bg:?}"
        );
        // Greybird-dark ships no GTK 4 files: `dark_bg` is what GTK resolves for it, not #3b3e3f.
        assert!(
            near(dark_ground, dark_bg),
            "Greybird-dark ground {dark_ground:?} vs {dark_bg:?}"
        );
        assert!(
            near(light_text, light_fg),
            "Greybird text {light_text:?} vs {light_fg:?}"
        );
        assert!(
            near(dark_text, dark_fg),
            "Greybird-dark text {dark_text:?} vs {dark_fg:?}"
        );
        assert_ne!(
            light_ground, dark_ground,
            "the ground follows the theme switch"
        );
    });
}
