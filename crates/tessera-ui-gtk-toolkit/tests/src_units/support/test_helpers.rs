// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style.rs: pub mod test_helpers {
use std::panic::UnwindSafe;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use tessera_ui::Design;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::{DrawnValues, ToastColors};
use tessera_ui::toolkit::names::{Color, ColorSpec};

use tessera_ui_gtk_toolkit::preferences::style::{WINDOW_CLASS, stylesheet};
use tessera_ui_linux_test_support::gtk::display_available;
use tessera_ui_tables::gtk::DARK_CLASS;
use tessera_ui_tables::gtk::GnomeHig;

pub const THEME_COLORS: &str = "\
@define-color window_fg_color rgb(30, 34, 38);
@define-color window_bg_color rgb(250, 250, 250);
";

pub const DARK_THEME_COLORS: &str = "\
@define-color window_fg_color rgb(242, 244, 246);
@define-color window_bg_color rgb(36, 38, 40);
";

use tessera_ui_linux_test_support::gtk::settle_until as pump_until;

pub struct StyleProviderGuard {
    display: gtk4::gdk::Display,
    theme_provider: Option<gtk4::CssProvider>,
    provider: gtk4::CssProvider,
}

impl StyleProviderGuard {
    /// Installs `css` at application priority, optionally paired with theme-priority color
    /// definitions (`@window_fg_color`, `@window_bg_color`) when the test runs without libadwaita.
    pub fn install_with_theme(css: &str, theme_css: Option<&str>) -> Self {
        // Above `scheme::install`'s APPLICATION + 1 provider: it stays on the display for
        // the process once any test calls it, and would then shadow this test's CSS.
        Self::install_at(
            css,
            theme_css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
        )
    }

    /// [`Self::install_with_theme`] with `css` at `priority`.
    pub fn install_at(css: &str, theme_css: Option<&str>, priority: u32) -> Self {
        gtk4::init().expect("GTK display required");
        let display = gtk4::gdk::Display::default().expect("a display");
        let theme_provider = theme_css.map(|theme| {
            let p = gtk4::CssProvider::new();
            p.load_from_string(theme);
            gtk4::style_context_add_provider_for_display(
                &display,
                &p,
                // Above any accent the session itself sets, so the test colors are fixed.
                gtk4::STYLE_PROVIDER_PRIORITY_USER,
            );
            p
        });
        let prov = gtk4::CssProvider::new();
        prov.load_from_string(css);
        gtk4::style_context_add_provider_for_display(&display, &prov, priority);
        Self {
            display,
            theme_provider,
            provider: prov,
        }
    }
}

impl Drop for StyleProviderGuard {
    fn drop(&mut self) {
        gtk4::style_context_remove_provider_for_display(&self.display, &self.provider);
        if let Some(theme) = &self.theme_provider {
            gtk4::style_context_remove_provider_for_display(&self.display, theme);
        }
    }
}

pub struct TestWindow {
    pub window: gtk4::Window,
}

impl TestWindow {
    pub fn new(classes: &[&str]) -> Self {
        gtk4::init().expect("GTK display required");
        let window = gtk4::Window::builder()
            .default_width(360)
            .default_height(240)
            .build();
        for class in classes {
            window.add_css_class(class);
        }
        Self { window }
    }

    pub fn present_and_settle(&self) {
        self.window.present();
        pump_until("the test window to map, activate and size", || {
            self.window.is_mapped() && self.window.is_active() && self.window.width() > 0
        });
        settle_frames();
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        self.window.destroy();
        settle();
    }
}

/// Runs what the main context has ready, at most 64 rounds. Bounded: under the GL
/// renderer on Xvfb a mapped window keeps a frame ready, so `pending()` may never
/// go false (measured: a 900x1600 window on a 1920x1080 screen never drained).
pub fn settle() {
    let context = gtk4::glib::MainContext::default();
    for _ in 0..64 {
        if !context.pending() {
            break;
        }
        context.iteration(false);
    }
}

/// Lets four frame periods pass with the main context running, so a change the
/// frame clock draws (the focus ring) is painted before the test reads it. Frames have
/// no other observable, so this waits out the frame budget while pumping instead of
/// freezing the context the way a thread sleep did.
pub fn settle_frames() {
    let start = Instant::now();
    pump_until("four frame periods to settle", || {
        start.elapsed() >= Duration::from_millis(64)
    });
    settle();
}

/// Renders `widget` into BGRA bytes (`(bytes, width, height)`).
pub fn paint_widget(
    window: &gtk4::Window,
    widget: &impl IsA<gtk4::Widget>,
) -> (Vec<u8>, usize, usize) {
    use gtk4::gdk::prelude::PaintableExt;
    let widget = widget.upcast_ref::<gtk4::Widget>();
    let (w, h) = (widget.width().max(1), widget.height().max(1));
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(&snapshot, f64::from(w), f64::from(h));
    let Some(node) = snapshot.to_node() else {
        return (vec![0; (w * h * 4) as usize], w as usize, h as usize);
    };
    let texture = window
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
    (bytes, tw, th)
}

pub fn pixel_bgra(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let idx = (y * width + x) * 4;
    [bytes[idx], bytes[idx + 1], bytes[idx + 2], bytes[idx + 3]]
}

pub fn pixel_rgb(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 3] {
    let px = pixel_bgra(bytes, width, x, y);
    [px[2], px[1], px[0]]
}

/// The sRGB value the provider's table gives a role spec, as the colour a test compares to.
pub fn resolved(spec: ColorSpec, dark: bool) -> PreviewColor {
    let c = GnomeHig::resolve(spec, dark);
    PreviewColor(c.red, c.green, c.blue)
}

pub fn assert_rgb_near(actual: [u8; 3], expected: PreviewColor, context: &str) {
    assert!(
        actual[0].abs_diff(expected.0) <= 3
            && actual[1].abs_diff(expected.1) <= 3
            && actual[2].abs_diff(expected.2) <= 3,
        "{context}: expected {:?}, got {:?}",
        (expected.0, expected.1, expected.2),
        (actual[0], actual[1], actual[2]),
    );
}

pub fn assert_rgba_near(actual: gtk4::gdk::RGBA, expected: PreviewColor, context: &str) {
    let rgb = [actual.red(), actual.green(), actual.blue()];
    assert_rgb_near(rgb.map(|v| (v * 255.0).round() as u8), expected, context);
}

pub fn scheme_window(dark: bool) -> TestWindow {
    let classes: &[&str] = &[WINDOW_CLASS, if dark { DARK_CLASS } else { WINDOW_CLASS }];
    TestWindow::new(classes)
}

pub fn default_guard(theme: Option<&str>) -> StyleProviderGuard {
    StyleProviderGuard::install_with_theme(
        &stylesheet(&DrawnValues::for_design(Design::Xfce)),
        theme,
    )
}

pub fn display_test(test: &str, body: impl FnOnce() + Send + UnwindSafe + 'static) {
    if !display_available(test) {
        return;
    }
    gtk4::test_synced(body);
}
pub fn custom_drawn() -> DrawnValues {
    let mut drawn = DrawnValues::for_design(Design::Xfce);
    drawn.light.toast = ToastColors {
        background: ColorSpec::role(Color::Overlay),
        error_background: ColorSpec::role(Color::Danger),
        text: ColorSpec::role(Color::OnOverlay),
    };
    drawn.dark.toast = ToastColors {
        background: ColorSpec::role(Color::Text),
        error_background: ColorSpec::role(Color::Danger),
        text: ColorSpec::role(Color::Overlay),
    };
    drawn.light.danger = ColorSpec::role(Color::Danger);
    drawn.dark.danger = ColorSpec::role(Color::Danger);
    drawn
}

pub fn rgb_f64(c: [u8; 3]) -> [f64; 3] {
    [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]
}
pub fn rgba_f64(c: gtk4::gdk::RGBA) -> [f64; 3] {
    [c.red(), c.green(), c.blue()].map(|v| f64::from(v) * 255.0)
}
