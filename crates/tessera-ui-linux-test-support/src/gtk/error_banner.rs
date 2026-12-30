// SPDX-License-Identifier: GPL-3.0-or-later
//! The "could not save this change" banner of the preferences window, shared by the GTK and the
//! libadwaita checks: the window opens at a given width with a save that always
//! fails, one change is refused, and the banner is measured and rendered by GTK.

use std::path::Path;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PreferencesServices};

use super::{find_named_as, find_widget, sections_list, wait_until};

mod captions;
use captions::{check_notice_captions, check_under_control};

/// The window height of every check.
pub const HEIGHT: i32 = 800;

/// A registered application of its own for the check `id`.
pub fn application(id: &str) -> gtk4::Application {
    super::application(format!("app.tesseratiling.test.error_banner.{id}"))
}

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: Localizer::with_locale("en").text("ui-feedback-not-saved"),
        detail: "permission denied".to_owned(),
    }
}

/// The stack that holds the section pages: the one with a page named `rules`.
fn section_stack(root: &gtk4::Widget) -> gtk4::Stack {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name("rules").is_some())
    })
    .and_downcast()
    .expect("the section stack")
}

/// The preferences window under `look`, `width` px wide, on the Rules section, after one
/// change was refused: the banner is showing.
pub fn window_with_failed_save(
    app: &gtk4::Application,
    look: Rc<dyn GtkLook>,
    width: i32,
) -> gtk4::ApplicationWindow {
    refused_window(app, look, width, not_saved)
}

/// Count announcements sent on the accessibility bus by a failed edit and its replacement.
pub fn native_failure_announcements(app: &gtk4::Application, look: Rc<dyn GtkLook>) {
    let mut events = tessera_ui_test_support::conformance::NoticeEvents::listen();
    let attempts = std::cell::Cell::new(0);
    let window = refused_window(app, look, 1280, move || {
        attempts.set(attempts.get() + 1);
        ChangeFailure::NotSaved {
            message: if attempts.get() <= 2 {
                "Disk full"
            } else {
                "Volume read only"
            }
            .into(),
            detail: String::new(),
        }
    });
    for (index, reason) in ["Disk full", "Disk full", "Volume read only"]
        .into_iter()
        .enumerate()
    {
        if index != 0 {
            let root = window.upcast_ref::<gtk4::Widget>();
            let tile: gtk4::CheckButton = find_named_as(root, "rules.mode-tile").expect("tile");
            let float: gtk4::CheckButton = find_named_as(root, "rules.mode-float").expect("float");
            if float.is_active() {
                tile.set_active(true);
            } else {
                float.set_active(true);
            }
            super::pump_for(std::time::Duration::from_millis(800));
        }
        events.check(Some(reason));
        app.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION, None);
        window.queue_draw();
        super::pump_for(std::time::Duration::from_millis(600));
        events.check(None);
    }
    window.destroy();
}

fn refused_window(
    app: &gtk4::Application,
    look: Rc<dyn GtkLook>,
    width: i32,
    failure: impl Fn() -> ChangeFailure + 'static,
) -> gtk4::ApplicationWindow {
    let model = PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
    let snapshot = model.clone();
    configure_application_with_look(
        app,
        look,
        model,
        PreferencesServices::new(
            Rc::new(move || snapshot.clone()),
            Rc::new(move |_: PreferencesChange| Err(failure())),
        ),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app.windows()[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .expect("the preferences window");
    window.set_default_size(width, HEIGHT);
    tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
    window.present();
    assert!(
        wait_until(|| {
            // With a compositor the surface also holds the client-side shadow, which the window
            // does not report; without one the shadow is inside the width asked for.
            let (shadow, _) = window.surface_transform();
            window.surface().is_some_and(|surface| {
                surface.width() == width || surface.width() - 2 * shadow as i32 == width
            })
        }),
        "window surface reaches {width} px"
    );
    let root = window.clone().upcast::<gtk4::Widget>();
    // The Rules page holds a plain radio, so a refused change is one click away in both looks.
    let stack = section_stack(&root);
    stack.set_visible_child_name("rules");
    let tile: gtk4::CheckButton = find_named_as(&root, "rules.mode-tile").expect("a rules radio");
    let float: gtk4::CheckButton = find_named_as(&root, "rules.mode-float").expect("a rules radio");
    assert!(wait_until(|| float.is_mapped()));
    // The radio the model does not hold: pressing it is the change the session refuses.
    let other = if float.is_active() { &tile } else { &float };
    other.set_active(true);
    assert!(
        wait_until(|| banner(&window).is_some_and(|b| b.is_mapped() && b.height() > 0)),
        "a refused change shows the banner"
    );
    // The banner of libadwaita slides in: it is measured once it rests.
    super::pump_for(std::time::Duration::from_millis(800));
    window
}

/// The banner of the window while it shows: the widget that carries the class of a failure
/// band, the core's drawn strip of the plain look or the banner of libadwaita. Pages hold their
/// own bands whether they show or not, so the one on screen is the one answered.
pub fn banner(window: &gtk4::ApplicationWindow) -> Option<gtk4::Widget> {
    find_widget(window.upcast_ref(), &|widget| {
        (widget.has_css_class("tessera-banner") || widget.has_css_class("tessera-drawn-failure"))
            && widget.is_mapped()
    })
}

/// `widget`'s box in the coordinates of `window`.
pub fn bounds(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> gtk4::graphene::Rect {
    widget
        .compute_bounds(window)
        .expect("the widget is laid out in the window")
}

/// The banner sits in the page shown, as the core declares it under the page's description:
/// inside the section stack, clear of the sidebar and wide, and its retry button is at the end
/// of it, inside it.
pub fn assert_banner_in_content(window: &gtk4::ApplicationWindow) {
    let banner = banner(window).expect("the banner shows");
    let root = window.clone().upcast::<gtk4::Widget>();
    let stack = section_stack(&root);
    let content = banner.parent().expect("the banner has a parent");
    assert!(
        banner.is_ancestor(&stack),
        "the banner is part of the page shown, inside the section stack"
    );
    let content_box = bounds(window, &content);
    let banner_box = bounds(window, &banner);
    let sidebar = sections_list(&root).expect("the sections list");
    let sidebar_box = bounds(window, sidebar.upcast_ref());
    assert!(
        banner_box.x() >= sidebar_box.x() + sidebar_box.width(),
        "the banner ({banner_box:?}) does not reach under the sidebar ({sidebar_box:?})"
    );
    assert!(
        banner_box.x() >= content_box.x() && banner_box.width() <= content_box.width() + 0.5,
        "the banner ({banner_box:?}) stays inside the content ({content_box:?})"
    );
    assert!(
        banner_box.width() > content_box.width() * 0.7,
        "the banner ({}) spans the content ({})",
        banner_box.width(),
        content_box.width()
    );

    let retry = find_widget(&banner, &|widget| {
        widget.is::<gtk4::Button>() && widget.is_mapped()
    })
    .expect("the banner shows its retry button");
    let retry_box = bounds(window, &retry);
    let banner_end = banner_box.x() + banner_box.width();
    let retry_end = retry_box.x() + retry_box.width();
    assert!(
        retry_box.x() >= banner_box.x() && retry_end <= banner_end + 0.5,
        "the retry button ({retry_box:?}) is inside the banner ({banner_box:?})"
    );
    assert!(
        banner_end - retry_end < 40.0,
        "the retry button ({retry_box:?}) sits at the end of the banner ({banner_box:?})"
    );
}

/// Renders a widget through the window's native GTK renderer. Waits for the first drawn
/// frame, which "mapped" does not promise: a snapshot taken earlier paints nothing.
fn snapshot_texture(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> gtk4::gdk::Texture {
    use gtk4::gdk::prelude::PaintableExt;

    // The window is painted as a whole and the widget is cut out of it: a `WidgetPaintable` of a
    // child alone stays empty until a frame invalidated the child's own contents.
    let paintable = gtk4::WidgetPaintable::new(Some(window));
    let mut node = None;
    wait_until(|| {
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(
            &snapshot,
            f64::from(window.width().max(1)),
            f64::from(window.height().max(1)),
        );
        node = snapshot.to_node();
        node.is_some()
    });
    let node = node.expect("the window paints");
    let area = widget
        .compute_bounds(window)
        .expect("the widget is laid out in the window");
    window
        .native()
        .and_then(|native| native.renderer())
        .expect("the window has a renderer")
        .render_texture(&node, Some(&area))
}

/// Keeps the whole window's GTK-rendered content as `{name}.png` under `TESSERA_CAPTURE_DIR`.
pub fn capture(window: &gtk4::ApplicationWindow, name: &str) {
    if let Some(dir) = std::env::var_os("TESSERA_CAPTURE_DIR") {
        capture_section(window, name, "application", Path::new(&dir));
    }
}

/// [`capture`] with the page of `section` showing, into `dir`.
pub fn capture_section(window: &gtk4::ApplicationWindow, name: &str, section: &str, dir: &Path) {
    // The capture shows `section` with the notice over it.
    let root = window.clone().upcast::<gtk4::Widget>();
    section_stack(&root).set_visible_child_name(section);
    super::pump_for(std::time::Duration::from_millis(500));
    std::fs::create_dir_all(dir).expect("the capture directory is created");
    let file = dir.join(format!("{name}.png"));
    snapshot_texture(window, &root)
        .save_to_png(file)
        .expect("the GTK-rendered window saves as PNG");
}

/// [`capture`], but the page keeps its own section: the notice shows over the
/// content the reader was working on, not over the Application page.
pub fn capture_window(window: &gtk4::ApplicationWindow, name: &str) {
    let Some(dir) = std::env::var_os("TESSERA_CAPTURE_DIR") else {
        return;
    };
    let root = window.clone().upcast::<gtk4::Widget>();
    super::pump_for(std::time::Duration::from_millis(500));
    std::fs::create_dir_all(&dir).expect("the capture directory is created");
    let file = Path::new(&dir).join(format!("{name}.png"));
    snapshot_texture(window, &root)
        .save_to_png(file)
        .expect("the GTK-rendered window saves as PNG");
}

/// Read the composited window so translucent notice fills include the underlying card.
pub fn assert_icon_contrast(window: &gtk4::ApplicationWindow) {
    use tessera_ui::toolkit::{
        component::{Level, Look, NodeKind, Symbol, TreeNode},
        drawn::DrawnValues,
        factory::{Position, ResolvedNode, ToolkitFactory},
        id::{NodeId, Surface},
        layout::Rect,
        peers::Peer,
    };
    use tessera_ui_gtk_toolkit::peers::GtkFactory;
    super::pump_for(std::time::Duration::from_millis(300));
    let strip = banner(window).expect("visible failure banner");
    check_strip(window, &strip, "failure");
    check_notice_captions(window, &strip, "failure");
    let app = window.application().expect("application");
    let sample = gtk4::ApplicationWindow::builder()
        .application(&app)
        .default_width(320)
        .default_height(90)
        .build();
    // The rules of the notices reach only a preferences window: the sample carries its classes.
    for class in window.css_classes() {
        sample.add_css_class(&class);
    }
    let (band, card) = (NodeKind::Banner, NodeKind::Card);
    for (key, kind, level, symbol) in [
        (
            "layout-suggestion",
            band,
            Level::Info,
            Symbol::Level(Level::Info),
        ),
        ("information", band, Level::Info, Symbol::Level(Level::Info)),
        (
            "warning",
            band,
            Level::Warning,
            Symbol::Level(Level::Warning),
        ),
        ("granted", card, Level::Success, Symbol::StatusGranted),
        ("attention", card, Level::Warning, Symbol::Warning),
        ("denied", card, Level::Failure, Symbol::StatusDenied),
    ] {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut factory = GtkFactory::new(&app, localizer.clone(), Rc::new(|_| {}));
        let id = NodeId::root(Surface::Preferences).keyed("banner", key);
        let node = TreeNode::new(id.clone(), kind)
            .with_level(level)
            .with_symbol(symbol)
            .with_look(Look::StatusBanner);
        let node = if kind == NodeKind::Banner && level == Level::Warning {
            node.with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                "Notice caption",
            ))
        } else {
            node
        };
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 320,
                height: 90,
            }),
            &localizer,
            Rc::new(DrawnValues::DEFAULT),
        );
        if kind == NodeKind::Card {
            factory.card(&resolved).update(&resolved);
        } else {
            factory.banner(&resolved).update(&resolved);
        }
        let strip = factory.native(&id).expect("native strip");
        sample.set_child(Some(&strip));
        sample.present();
        super::pump_for(std::time::Duration::from_millis(300));
        check_strip(&sample, &strip, key);
        if kind == NodeKind::Banner && level == Level::Warning {
            check_notice_captions(&sample, &strip, key);
        }
    }
    check_under_control(&sample, &app);
    sample.destroy();
}

fn check_strip(window: &gtk4::ApplicationWindow, strip: &gtk4::Widget, what: &str) {
    let icon = strip.first_child().expect("notice glyph");
    let root: &gtk4::Widget = window.upcast_ref();
    let bounds = icon.compute_bounds(root).expect("glyph inside window");
    let pixels = super::behavior::painted_pixels(root);
    let stride = root.width() as usize;
    let pixel = |x: usize, y: usize| {
        let [b, g, r, a] = pixels.as_chunks::<4>().0[y * stride + x];
        assert_eq!(a, 255, "expected a composited window");
        [r, g, b].map(f64::from)
    };
    let left = bounds.x().ceil() as usize;
    let top = bounds.y().ceil() as usize;
    let right = (bounds.x() + bounds.width()) as usize;
    let bottom = (bounds.y() + bounds.height()) as usize;
    // The gap between glyph and text has the same fill as the glyph. Its first pixels can hold the
    // soft edge of the glyph.
    let ground = pixel(right + 3, (top + bottom) / 2);
    let mut best = 1.0_f64;
    for y in top..bottom {
        for x in left..right {
            best = best.max(tessera_ui::wcag::contrast_ratio(pixel(x, y), ground));
        }
    }
    assert!(
        best >= 3.0,
        "{what}: notice icon contrast is {best}:1 on {ground:?}, window classes {:?}",
        window.css_classes()
    );
}

/// Whether a BGRA pixel is within `tolerance` of the `#rrggbb` colour `hex`, per channel.
fn near_bgra(pixel: &[u8], hex: &str, tolerance: i32) -> bool {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("a hex colour");
    [(value & 255), (value >> 8) & 255, (value >> 16) & 255]
        .iter()
        .zip(pixel)
        .all(|(want, got)| (*want as i32 - i32::from(*got)).abs() <= tolerance)
}

/// The failure icon uses the approved neutral error artwork.
pub fn assert_banner_is_highlighted(window: &gtk4::ApplicationWindow) {
    use tessera_ui::preview::artwork::{Artwork, Playback};
    let dark = window.has_css_class(tessera_ui_tables::gtk::DARK_CLASS);
    let raster = Artwork::Icon("error")
        .frame(dark, None, None, Playback::Still)
        .expect("error artwork")
        .raster(32, 32)
        .expect("error raster");
    let red = raster
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .find(|pixel| {
            pixel[3] == 255
                && pixel[0] > pixel[1].saturating_add(20)
                && pixel[0] > pixel[2].saturating_add(20)
        })
        .expect("error artwork has opaque red pixels");
    let danger = [format!("#{:02x}{:02x}{:02x}", red[0], red[1], red[2])];
    let strip = banner(window).expect("the banner shows");
    let banner = strip.first_child().expect("failure icon");
    let width = usize::try_from(banner.width()).expect("the banner has a positive width");
    let height = usize::try_from(banner.height()).expect("the banner has a positive height");
    let mut pixels = vec![0u8; width * height * 4];
    let mut seen = 0;
    assert!(
        wait_until(|| {
            let texture = snapshot_texture(window, &banner);
            let (width, height) = (texture.width() as usize, texture.height() as usize);
            pixels.resize(width * height * 4, 0);
            texture.download(&mut pixels, width * 4);
            seen = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| danger.iter().any(|hex| near_bgra(&pixel[..], hex, 24)))
                .count();
            seen >= 8
        }),
        "the failure icon paints in {danger:?}: {seen} such pixels in {width}x{height}"
    );
    let frame = snapshot_texture(window, &strip);
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    pixels.resize(w * h * 4, 0);
    frame.download(&mut pixels, w * 4);
    for x in w / 4..3 * w / 4 {
        for at in [x, (h - 1) * w + x] {
            assert!(
                !danger
                    .iter()
                    .any(|hex| near_bgra(&pixels[4 * at..][..3], hex, 24)),
                "failure colour on the outline at pixel {at}"
            );
        }
    }
}

/// The text of the banner is drawn inside it, whole: every label and button of the banner lies
/// within its box, which is as tall as the text it holds (a banner squeezed under its own
/// padding clips the text and shows a bare strip).
pub fn assert_banner_holds_its_text(window: &gtk4::ApplicationWindow) {
    let banner = banner(window).expect("the banner shows");
    let banner_box = bounds(window, &banner);
    let mut checked = 0;
    let mut stack = vec![banner.clone()];
    while let Some(widget) = stack.pop() {
        let mut child = widget.first_child();
        while let Some(current) = child {
            stack.push(current.clone());
            child = current.next_sibling();
        }
        if !(widget.is::<gtk4::Label>() || widget.is::<gtk4::Button>()) || !widget.is_mapped() {
            continue;
        }
        let inner = bounds(window, &widget);
        checked += 1;
        assert!(
            inner.y() >= banner_box.y() - 0.5
                && inner.y() + inner.height() <= banner_box.y() + banner_box.height() + 0.5,
            "{} {inner:?} lies inside the banner {banner_box:?}",
            widget.type_().name()
        );
    }
    assert!(checked >= 2, "the banner holds its text and its button");
}

/// The band holds its three parts as three widgets: the title line, the detail line under it and
/// the retry button beside them. A band that flattens its lines into one label keeps no detail
/// of its own to read.
pub fn assert_banner_has_title_detail_and_button(
    window: &gtk4::ApplicationWindow,
    title: &str,
    detail: &str,
    retry: &str,
) {
    let banner = banner(window).expect("the banner shows");
    let mut texts = Vec::new();
    super::texts_under(&banner, &mut texts);
    let lines: Vec<&str> = texts
        .iter()
        .map(String::as_str)
        .filter(|text| !text.trim().is_empty())
        .collect();
    assert!(
        lines.contains(&title),
        "the banner shows its title {title:?} as a line of its own, it says {lines:?}"
    );
    assert!(
        lines.contains(&detail),
        "the banner shows its detail {detail:?} as a line of its own, it says {lines:?}"
    );
    let button = find_widget(&banner, &|widget| {
        widget.is::<gtk4::Button>() && widget.is_mapped()
    })
    .and_downcast::<gtk4::Button>()
    .expect("the banner shows its button");
    assert_eq!(
        button.label().as_deref(),
        Some(retry),
        "the button of the banner is the retry"
    );
}

/// The banner is as wide as the groups of the open section, edge to edge, like the notice
/// over its cards: its sides are within `tolerance` px of the first group's.
pub fn assert_banner_aligned_with_groups(window: &gtk4::ApplicationWindow, tolerance: f32) {
    // The banner belongs to the window: it stays when the section changes. The Rules page is
    // bare groups of the core's tree, so the framed groups are measured on Appearance.
    section_stack(window.upcast_ref()).set_visible_child_name("spacing");
    // The page draws its band again on the switch: it is measured once it rests.
    super::settle_layout();
    let banner = banner(window).expect("the banner shows");
    let banner_box = bounds(window, &banner);
    let group = find_widget(window.upcast_ref(), &|widget| {
        widget.is_mapped() && widget.height() > 0 && super::is_group_frame(widget)
    })
    .expect("a group of the open section is on screen");
    let group_box = bounds(window, &group);
    assert!(
        (banner_box.x() - group_box.x()).abs() <= tolerance
            && ((banner_box.x() + banner_box.width()) - (group_box.x() + group_box.width())).abs()
                <= tolerance,
        "the banner {banner_box:?} lines up with the groups {group_box:?}"
    );
}

/// The banner's interior is the palette surface colour (`surface`, light or dark), not the
/// grey fill of libadwaita's banner: sample left of the text and clear of the border.
pub fn assert_banner_is_filled_with_surface(window: &gtk4::ApplicationWindow, surface: &[&str]) {
    let banner = banner(window).expect("the banner shows");
    let width = usize::try_from(banner.width()).expect("the banner has a positive width");
    let height = usize::try_from(banner.height()).expect("the banner has a positive height");
    let mut pixels = vec![0u8; width * height * 4];
    let mut pixel = [0u8; 4];
    assert!(
        wait_until(|| {
            let texture = snapshot_texture(window, &banner);
            let (width, height) = (texture.width() as usize, texture.height() as usize);
            pixels.resize(width * height * 4, 0);
            texture.download(&mut pixels, width * 4);
            let at = (height / 2 * width + 12) * 4;
            pixel.copy_from_slice(&pixels[at..at + 4]);
            surface.iter().any(|hex| near_bgra(&pixel[..3], hex, 6))
        }),
        "the banner paints its interior with {surface:?}, the sampled BGRA pixel is {pixel:?}"
    );
}
