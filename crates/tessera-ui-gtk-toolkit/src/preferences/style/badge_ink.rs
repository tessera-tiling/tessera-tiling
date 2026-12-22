// SPDX-License-Identifier: GPL-3.0-or-later
//! The text of the conflict badge of the sidebar, kept legible: the warning colour of the theme,
//! moved by [`tessera_ui::accent::legible_text`] until it reads on the fill the pill paints over
//! the sidebar and over the selected row. The fill keeps the colour of the theme.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::gdk::RGBA;
use gtk4::prelude::*;
use tessera_ui::accent::{legible_text, to_hex};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::{Color, ColorScheme};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::chrome::{TINT_LINE, TINT_SIDEBAR};
use tessera_ui_tables::gtk::{DARK_CLASS, GnomeHig};

use super::rules::{XFCE_RAISE, XFCE_SELECTED_TINT, XFCE_SIDEBAR, XFCE_SINK};
use super::{SYSTEM_ACCENT_CLASS, WINDOW_CLASS, XFCE_CLASS};
use crate::peers::factory::nav_badge_class;
use crate::platform::{after_reload, rgba_bytes};

/// The class a layer of the badge is read through: no real widget carries it.
const PROBE_CLASS: &str = "tessera-badge-probe";

thread_local! {
    /// The provider holding the probe rules and the rule of the text, and what it holds.
    static STATE: RefCell<Option<(gtk4::CssProvider, String)>> = const { RefCell::new(None) };
}

/// What the stylesheets of `window` paint under the badge, bottom layer first: on a row that is
/// not selected, then on the selected one (at both ends of the shine of the Xfce row).
fn grounds(window: &gtk4::Widget) -> Vec<Vec<String>> {
    if window.has_css_class(SYSTEM_ACCENT_CLASS) {
        let sidebar = Libadwaita.color(Color::Sidebar);
        let selected = Libadwaita.fill_lengths("%SIDEBAR_SELECTED_TINT%");
        return vec![vec![sidebar.clone()], vec![sidebar, selected]];
    }
    if window.has_css_class(XFCE_CLASS) {
        let selected = |shine: &str| {
            [
                XFCE_SIDEBAR,
                XFCE_SELECTED_TINT,
                &format!("alpha({shine}, 0.5)"),
            ]
            .map(str::to_owned)
            .to_vec()
        };
        return vec![
            vec![XFCE_SIDEBAR.to_owned()],
            selected(XFCE_RAISE),
            selected(XFCE_SINK),
        ];
    }
    let ink = GnomeHig.color(Color::Text);
    // The theme's own window: `window_bg_color` is a light fallback on a plain theme.
    let sidebar = vec![
        "@theme_bg_color".to_owned(),
        format!("alpha({ink}, {TINT_SIDEBAR})"),
    ];
    let mut selected = sidebar.clone();
    selected.push(format!("alpha({ink}, {TINT_LINE})"));
    vec![sidebar, selected]
}

/// `layer` painted over the opaque `ground`.
fn over(ground: RGBA, layer: RGBA) -> RGBA {
    let mix = |back: f32, front: f32| back + (front - back) * layer.alpha();
    RGBA::new(
        mix(ground.red(), layer.red()),
        mix(ground.green(), layer.green()),
        mix(ground.blue(), layer.blue()),
        1.0,
    )
}

/// Paints the text of the badge legible in the theme and the scheme `window` shows now.
fn sync(window: &gtk4::Widget, drawn: &DrawnValues) {
    let grounds = grounds(window);
    let probes: String = [
        GnomeHig.color(Color::Warning),
        GnomeHig::spec_theme_css(drawn.nav_badge.fill(Level::Warning)),
    ]
    .iter()
    .chain(grounds.iter().flatten())
    .enumerate()
    .map(|(index, color)| format!(".{PROBE_CLASS}-{index} {{ color: {color}; }}\n"))
    .collect();
    STATE.with_borrow_mut(|state| {
        let (provider, loaded) = state.get_or_insert_with(|| {
            let provider = gtk4::CssProvider::new();
            // Above the stylesheet of the peers, whose rule paints the plain warning colour.
            gtk4::style_context_add_provider_for_display(
                &window.display(),
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
            (provider, String::new())
        });
        if !loaded.starts_with(&probes) {
            provider.load_from_string(&probes);
            loaded.clone_from(&probes);
        }
        let mut layers = (0..).map(|index| {
            let probe = gtk4::Label::new(None);
            probe.add_css_class(&format!("{PROBE_CLASS}-{index}"));
            probe.color()
        });
        let mut next = || layers.next().expect("one probe for each layer");
        let (warning, fill) = (next(), next());
        let fills: Vec<[u8; 3]> = grounds
            .iter()
            .map(|ground| {
                let bottom = next();
                let row = ground
                    .iter()
                    .skip(1)
                    .fold(bottom, |under, _| over(under, next()));
                rgba_bytes(&over(row, fill))
            })
            .collect();
        let scheme = if window.has_css_class(DARK_CLASS) {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        let css = format!(
            "{probes}window.{WINDOW_CLASS} .{} {{ color: {}; }}\n",
            nav_badge_class(Level::Warning),
            to_hex(legible_text(rgba_bytes(&warning), &fills, scheme))
        );
        if *loaded != css {
            provider.load_from_string(&css);
            *loaded = css;
        }
    });
}

/// Paints the text of the badge of `window` and keeps it in step with the scheme of the window.
/// The answer paints it again, for the caller that hears the theme change.
pub(super) fn install(window: &gtk4::Widget, drawn: &DrawnValues) -> impl Fn() + Clone + 'static {
    sync(window, drawn);
    let (weak, drawn) = (window.downgrade(), *drawn);
    let repaint = after_reload(Rc::new(move || {
        if let Some(window) = weak.upgrade() {
            sync(&window, &drawn);
        }
    }));
    let follow = repaint.clone();
    window.connect_css_classes_notify(move |_| follow());
    repaint
}
