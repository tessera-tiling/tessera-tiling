// SPDX-License-Identifier: GPL-3.0-or-later
mod accent_ring;

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::{
    ChromeParts, ChromeWindow, GtkLook, PlainLook, WindowChrome, use_system_accent,
};

use support::{
    OpenPreferences, descendants, find_typed, find_widget, pump_frames, search_results_list,
    sidebar, sidebar_rows,
};

/// The brand token the plain look paints its accent with.
fn brand(dark: bool) -> PreviewColor {
    let c = tessera_ui_tables::gtk::GnomeHig::resolve(
        tessera_ui::toolkit::names::ColorSpec::role(tessera_ui::toolkit::names::Color::Accent),
        dark,
    );
    PreviewColor(c.red, c.green, c.blue)
}

/// The soft tint the plain look paints behind a brand mark with.
fn brand_soft() -> PreviewColor {
    let c =
        tessera_ui_tables::gtk::GnomeHig::resolve(DrawnValues::DEFAULT.light.accent_soft, false);
    PreviewColor(c.red, c.green, c.blue)
}

fn settle_frames(window: &impl IsA<gtk4::Window>) {
    pump_frames(window, 4);
}

/// The theme colours the stylesheet names, for a run without libadwaita loaded.
fn install_theme_colors() {
    support::light_theme();
    let display = gtk4::gdk::Display::default().expect("a display");
    let theme = gtk4::CssProvider::new();
    theme.load_from_string(
        "\
@define-color window_fg_color rgb(30, 34, 38);
@define-color window_bg_color rgb(250, 250, 250);
@define-color accent_bg_color rgb(210, 44, 118);
@define-color accent_color rgb(30, 100, 200);
",
    );
    gtk4::style_context_add_provider_for_display(
        &display,
        &theme,
        gtk4::STYLE_PROVIDER_PRIORITY_THEME,
    );
    // GTK's built-in theme paints a switch that is on in a fixed blue, the same as the brand,
    // so a look that leaves the switch alone could not be told from one that paints the brand.
    // The stand-in follows its accent there, as a theme with an accent does, above the built-in
    // theme and below the stylesheet of the look.
    let switch = gtk4::CssProvider::new();
    switch.load_from_string(
        "switch:checked { background-color: @accent_bg_color; border-color: @accent_bg_color; }",
    );
    gtk4::style_context_add_provider_for_display(
        &display,
        &switch,
        gtk4::STYLE_PROVIDER_PRIORITY_SETTINGS,
    );
}

/// Renders `widget` into BGRA bytes (`(bytes, width, height)`).
pub(crate) fn paint(
    what: &str,
    window: &impl IsA<gtk4::Window>,
    widget: &impl IsA<gtk4::Widget>,
) -> (Vec<u8>, usize, usize) {
    use gtk4::gdk::prelude::PaintableExt;
    let window = window.as_ref();
    let widget = widget.upcast_ref::<gtk4::Widget>();
    // The paintable draws the widget's bounds, padding and border included; painted at the
    // content size it would be squeezed, and a 2 px ring would read thinner.
    let (w, h) = widget
        .compute_bounds(widget)
        .map_or((widget.width(), widget.height()), |bounds| {
            (bounds.width().ceil() as i32, bounds.height().ceil() as i32)
        });
    let (w, h) = (w.max(1), h.max(1));
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(widget)).snapshot(&snapshot, f64::from(w), f64::from(h));
    let node = snapshot
        .to_node()
        .unwrap_or_else(|| panic!("{what} painted nothing ({w}x{h})"));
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

pub(crate) fn pixel_rgb(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 3] {
    let idx = (y * width + x) * 4;
    [bytes[idx + 2], bytes[idx + 1], bytes[idx]]
}

fn any_pixel_near(bytes: &[u8], target: PreviewColor, tolerance: u8) -> bool {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[3] > 200)
        .any(|px| {
            px[2].abs_diff(target.0) <= tolerance
                && px[1].abs_diff(target.1) <= tolerance
                && px[0].abs_diff(target.2) <= tolerance
        })
}

/// The plain look's chrome that leaves the accent and the sidebar to the system of its provider.
struct SystemAccentLook;

impl GtkLook for SystemAccentLook {
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::new(SystemAccentChrome(PlainLook.chrome()))
    }
}

struct SystemAccentChrome(Rc<dyn WindowChrome>);

impl WindowChrome for SystemAccentChrome {
    fn build(&self, app: &gtk4::Application, parts: ChromeParts) -> ChromeWindow {
        let chrome = self.0.build(app, parts);
        use_system_accent(&chrome.window);
        chrome
    }
}

/// The two looks of the GTK family, by the name their accent takes.
fn looks() -> [(&'static str, Rc<dyn GtkLook>); 2] {
    [
        ("plain", Rc::new(PlainLook)),
        ("system-accent", Rc::new(SystemAccentLook)),
    ]
}

fn open(name: &str, look: Rc<dyn GtkLook>) -> OpenPreferences {
    OpenPreferences::builder(look)
        .id(&format!("styleLook.{name}"))
        .open()
}

fn group_titles(root: &gtk4::Widget) -> Vec<gtk4::Label> {
    let mut found = Vec::new();
    support::walk(root, &mut |widget| {
        if widget.has_css_class("tessera-group-title") {
            found.push(widget.clone().downcast::<gtk4::Label>().expect("a label"));
        }
    });
    found
}

/// The group titles: the catalog's own capitalization, a small muted caption over the rows of
/// the group.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn group_titles_are_small_muted_captions() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        let win = open("groups", Rc::new(PlainLook));
        let root = win.window.upcast_ref::<gtk4::Widget>();
        let titles = group_titles(root);
        assert!(!titles.is_empty(), "the sidebar has group titles");
        let body = gtk4::Label::new(Some("Organização"));
        let sidebar_box = find_widget(root, &|widget| widget.has_css_class("tessera-sidebar"))
            .expect("the window has its sidebar")
            .downcast::<gtk4::Box>()
            .expect("a box");
        sidebar_box.append(&body);
        settle_frames(&win.window);
        for title in &titles {
            let text = title.text();
            assert!(!text.is_empty());
            assert_ne!(text, text.to_uppercase(), "{text} is not set in capitals");
            #[allow(deprecated)]
            let padding = title.style_context().padding();
            assert!(
                title.measure(gtk4::Orientation::Vertical, -1).1
                    - i32::from(padding.top())
                    - i32::from(padding.bottom())
                    < body.measure(gtk4::Orientation::Vertical, -1).1,
                "the group title of '{}' is smaller than body text ({} vs {})",
                text,
                title.measure(gtk4::Orientation::Vertical, -1).1,
                body.measure(gtk4::Orientation::Vertical, -1).1
            );
            assert!(
                title.color().alpha() < body.color().alpha(),
                "the group title of '{text}' is muted"
            );
        }
    });
}

/// XFCE sidebar: every group heading takes one size, and a section row takes the navigation
/// row height of the XFCE table.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_sidebar_headings_are_alike_and_its_rows_take_the_table_height() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        let win = open("xfceNav", Rc::new(PlainLook::xfce()));
        settle_frames(&win.window);
        let root = win.window.upcast_ref::<gtk4::Widget>();
        let titles = group_titles(root);
        assert!(titles.len() >= 3, "the sidebar has its group headings");
        let sizes: Vec<f64> = titles
            .iter()
            .map(|title| {
                let desc = title.pango_context().font_description().expect("font");
                f64::from(desc.size()) / f64::from(gtk4::pango::SCALE)
            })
            .collect();
        assert!(
            sizes
                .windows(2)
                .all(|pair| (pair[0] - pair[1]).abs() < 0.01),
            "all group headings share one size: {sizes:?}"
        );
        let rows = sidebar_rows(&sidebar(root));
        // Two rows of one group: a group heading between them is not part of the row pitch.
        let pair = rows
            .windows(2)
            .find(|pair| pair[1].header().is_none())
            .expect("a group with two rows");
        let pitch = pair[1].compute_bounds(&pair[0]).expect("bounds").y();
        let expected = {
            use tessera_ui::toolkit::layout::TranslationTable;
            use tessera_ui::toolkit::names::Measure;
            tessera_ui_tables::gtk::XfceGreybird.metric(Measure::NavRowHeight) as f32
        };
        assert!(
            (pitch - expected).abs() < 0.5,
            "section rows sit {expected}px apart, got {pitch}"
        );
    });
}

/// The active item of the sidebar: a grey tint of the text colour, the text dark and semibold,
/// and no bar beside it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_selected_row_is_a_grey_ink_tint_without_a_bar() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        let win = open("selected", Rc::new(PlainLook));
        let root = win.window.upcast_ref::<gtk4::Widget>();
        let list = sidebar(root);
        let rows = sidebar_rows(&list);
        assert!(rows.len() > 1, "the sidebar has rows to select");
        let selected = rows[1].clone();
        list.select_row(Some(&selected));
        settle_frames(&win.window);

        let (bytes, w, h) = paint("the selected row", &win.window, &selected);
        let bg = pixel_rgb(&bytes, w, w - 6, h / 2);
        let edge = pixel_rgb(&bytes, w, 1, h / 2);
        assert_eq!(edge, bg, "the selected row has no accent bar");
        assert!(
            bg[0].abs_diff(bg[1]) <= 16 && bg[1].abs_diff(bg[2]) <= 16,
            "the selected row tint is grey, got {bg:?}"
        );
        assert!(
            !any_pixel_near(&bytes, brand_soft(), 8),
            "the selected row does not take the brand tint"
        );

        let label = find_widget(selected.upcast_ref(), &|widget| {
            widget.is::<gtk4::Label>() && !widget.has_css_class("tessera-group-title")
        })
        .expect("a row label")
        .downcast::<gtk4::Label>()
        .expect("a label");
        let ink = win.window.color();
        assert!(
            (label.color().alpha() - ink.alpha()).abs() < 0.05,
            "the selected row text stays dark"
        );
        let icon = find_widget(selected.upcast_ref(), &|widget| widget.is::<gtk4::Image>());
        if let Some(icon) = icon {
            assert!(
                icon.color().alpha() < label.color().alpha(),
                "the selected row icon stays muted (icon alpha {}, label '{}')",
                icon.color().alpha(),
                label.text()
            );
        }
    });
}

/// The sidebar chrome of each look. The plain look draws its own tint and the divider beside the
/// content. The system look keeps the system sidebar colour and no line between the two columns.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_divider_belongs_to_the_plain_look() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        for (name, look) in looks() {
            let win = open(&format!("sidebar.{name}"), look);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            settle_frames(&win.window);
            let sidebar_box = find_widget(root, &|widget| widget.has_css_class("tessera-sidebar"))
                .expect("the window has its sidebar")
                .downcast::<gtk4::Box>()
                .expect("a box");
            #[allow(deprecated)]
            let border = sidebar_box.style_context().border();
            let (bytes, w, h) = paint("the sidebar", &win.window, &sidebar_box);
            let centre = ((h / 2) * w + w / 2) * 4;
            let left = ((h / 2) * w + 2) * 4;
            match name {
                "plain" => {
                    assert_eq!(border.right(), 1, "the plain sidebar carries its divider");
                    assert_eq!(border.bottom(), 0, "the divider is beside the content");
                    assert!(
                        bytes[centre + 3] > 0 || bytes[left + 3] > 0,
                        "the plain sidebar paints its own tint ({}x{}, centre {:?}, left {:?})",
                        w,
                        h,
                        [
                            bytes[centre],
                            bytes[centre + 1],
                            bytes[centre + 2],
                            bytes[centre + 3]
                        ],
                        [
                            bytes[left],
                            bytes[left + 1],
                            bytes[left + 2],
                            bytes[left + 3]
                        ]
                    );
                }
                _ => {
                    assert_eq!(
                        border.right(),
                        0,
                        "the system look draws no line between the columns"
                    );
                    assert_eq!(border.bottom(), 0);
                }
            }
        }
    });
}

/// The XFCE design draws the window with the Greybird table; GNOME and KDE keep the HIG table.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_design_selects_greybird_and_gnome_keeps_the_hig() {
    use tessera_ui::Design;
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_gtk_toolkit::peers::LookTable;
    use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};

    let measures = |table: &dyn TranslationTable| {
        [Measure::SidebarWidth, Measure::CardRadius].map(|name| table.metric(name))
    };
    for (design, expected) in [
        (Design::Xfce, measures(&XfceGreybird)),
        (Design::Gnome, measures(&GnomeHig)),
        (Design::Kde, measures(&GnomeHig)),
    ] {
        assert_eq!(
            measures(&LookTable::for_design(design)),
            expected,
            "{design:?}"
        );
    }
    assert_eq!(PlainLook::xfce().design(), Design::Xfce);
    assert_eq!(PlainLook.design(), Design::Gnome);

    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        install_theme_colors();
        for (name, look, width, xfce) in [
            (
                "xfce",
                Rc::new(PlainLook::xfce()) as Rc<dyn GtkLook>,
                XfceGreybird.metric(Measure::SidebarWidth),
                true,
            ),
            (
                "gnome",
                Rc::new(PlainLook),
                GnomeHig.metric(Measure::SidebarWidth),
                false,
            ),
        ] {
            let win = open(&format!("design.{name}"), look);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            settle_frames(&win.window);
            assert_eq!(win.window.has_css_class("tessera-xfce"), xfce, "{name}");
            let side = find_widget(root, &|w| {
                w.has_css_class("tessera-sidebar") && w.is::<gtk4::Box>()
            })
            .expect("the window has its sidebar");
            let scroller = find_typed::<gtk4::ScrolledWindow>(&side)
                .expect("the sidebar holds its width-clamping scroller");
            assert_eq!(
                u32::try_from(scroller.min_content_width()).expect("a width"),
                width,
                "{name}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_theme_palette_roles_match_named_theme_colours() {
    use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        gtk4::init().expect("GTK display is available");
        let roles = [
            (Color::WindowBackground, "theme_bg_color", [12, 23, 34]),
            (Color::Text, "theme_fg_color", [45, 56, 67]),
            (Color::Field, "theme_base_color", [78, 89, 90]),
            (Color::Accent, "theme_selected_bg_color", [101, 112, 123]),
            (Color::OnAccent, "theme_selected_fg_color", [134, 145, 156]),
            (Color::Danger, "error_color", [167, 178, 189]),
            (Color::Success, "success_color", [190, 201, 212]),
            (Color::Warning, "warning_color", [213, 224, 235]),
            (Color::Outline, "unfocused_borders", [24, 35, 46]),
            (Color::Separator, "borders", [57, 68, 79]),
            (Color::DisabledText, "insensitive_fg_color", [80, 91, 102]),
        ];
        let css = roles
            .iter()
            .map(|(_, name, [r, g, b])| format!("@define-color {name} rgb({r}, {g}, {b});\n"))
            .collect::<String>();
        let display = gtk4::gdk::Display::default().expect("a display");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&css);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER,
        );

        for (role, _, expected) in roles {
            let actual = tessera_ui_gtk_toolkit::preferences::GtkThemePalette
                .color(role, ColorScheme::Light);
            assert_eq!(
                [actual.red, actual.green, actual.blue],
                expected,
                "{role:?} resolves from its named GTK theme colour"
            );
            assert_eq!(actual.alpha_percent, 100, "{role:?} remains opaque");
        }
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for role in [Color::Overlay, Color::OnOverlay] {
                assert_eq!(
                    tessera_ui_gtk_toolkit::preferences::GtkThemePalette.color(role, scheme),
                    DefaultThemePalette.color(role, scheme),
                    "{role:?} retains the core HUD colour in {scheme:?}"
                );
            }
        }
        gtk4::style_context_remove_provider_for_display(&display, &provider);
    });
}

/// The verdict of the rules test pads 10 px above and below and 12 px at the sides (the
/// prototype `.verdict`), in every look.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_verdict_pads_as_the_prototype() {
    gtk4::test_synced(|| {
        for (name, look) in looks() {
            let win = open(name, look);
            let content = gtk4::Label::new(Some("verdict"));
            let verdict = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            verdict.add_css_class("tessera-verdict");
            verdict.append(&content);
            let root = win.window.upcast_ref::<gtk4::Widget>();
            let sidebar_box =
                find_widget(root, &|w: &gtk4::Widget| w.has_css_class("tessera-sidebar"))
                    .expect("the sidebar")
                    .downcast::<gtk4::Box>()
                    .expect("a box");
            sidebar_box.append(&verdict);
            settle_frames(&win.window);
            assert_eq!(
                verdict.preferred_size().1.height() - content.preferred_size().1.height(),
                20,
                "{name}: 10 px above and below the verdict text"
            );
            assert_eq!(
                verdict.preferred_size().1.width() - content.preferred_size().1.width(),
                24,
                "{name}: 12 px at each side of the verdict text"
            );
        }
    });
}
