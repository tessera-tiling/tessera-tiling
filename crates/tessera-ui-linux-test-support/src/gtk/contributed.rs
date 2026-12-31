// SPDX-License-Identifier: GPL-3.0-or-later
//! A contributed section in a live GTK window, under any look: the fake extension's page mounts
//! its anchors, a refused text stays in its entry with the focus back in it, the folder button
//! opens the native chooser, the listener line follows the session and a folder that was not
//! saved raises the window's failed-save strip.
// Without a portal GTK's folder chooser is its own `FileChooserDialog`, deprecated since 4.10.
#![allow(deprecated)]

use std::rc::Rc;
use std::sync::{Arc, Once};
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::McpListenerState;
use tessera_ui::{ChangeFailure, PreferencesChange};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_test_support::test_support::extension::{
    FAKE_ANCHOR, FAKE_FOLDER_ANCHOR, FAKE_SECTION, FAKE_SECTIONS, FakeSection, fake_folder_change,
};

use super::error_banner::banner;
use super::{
    OpenPreferences, find_named_as, find_widget, focus_is_inside, label_showing, pump_for,
    wait_until, wait_until_within,
};

/// The text the fake page is refused with.
const REFUSED: &str = "The text was refused.";

/// Makes this process's GTK open its own folder chooser, the one these scenarios answer.
///
/// In a live desktop GTK hands the chooser to the desktop portal, which runs in another process:
/// the `FileChooserDialog` the scenarios find then stays hidden and its answer never reaches the
/// window. GDK reads `GDK_DEBUG` once, when GTK starts, so the binary calls this before its first
/// `synced` and keeps these scenarios in a process of their own.
pub fn without_portals() {
    static SET: Once = Once::new();
    SET.call_once(|| {
        assert!(
            !gtk4::is_initialized(),
            "GTK already started: the portal setting comes too late"
        );
        let flags = std::env::var("GDK_DEBUG").map_or_else(
            |_| "no-portals".to_owned(),
            |flags| format!("{flags},no-portals"),
        );
        // SAFETY: GTK has not started, so no C code reads the environment yet; every test calls
        // this before its GTK starts, and the `Once` holds the others back until the write ends.
        unsafe { std::env::set_var("GDK_DEBUG", flags) };
    });
}

/// The sections of the fake extension, registered once for the process.
fn sections() -> Vec<Arc<dyn SectionContribution>> {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| {
        tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake section registers once");
    });
    vec![Arc::new(FakeSection)]
}

/// The window of `look` open on the fake page, every change answered with `failure` when given.
fn open(look: Rc<dyn GtkLook>, id: &str, failure: Option<ChangeFailure>) -> OpenPreferences {
    let mut builder = OpenPreferences::builder(look)
        .id(&format!("contributed.{id}"))
        .size(1280, 900)
        .model(tessera_ui_test_support::test_support::extension::offer_fake_page)
        .sections(sections());
    if let Some(failure) = failure {
        builder = builder.refusing(failure);
    }
    let open = builder.open();
    let stack = section_stack(&open);
    stack.set_transition_type(gtk4::StackTransitionType::None);
    stack.set_visible_child_name(FAKE_SECTION.id());
    assert!(
        wait_until(|| button(&open, FAKE_ANCHOR).is_mapped()),
        "the contributed page is shown"
    );
    open
}

fn section_stack(open: &OpenPreferences) -> gtk4::Stack {
    let page = FAKE_SECTION.id();
    find_widget(open.window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Stack>()
            .is_some_and(|stack| stack.child_by_name(page).is_some())
    })
    .and_downcast()
    .expect("the section stack holds the contributed page")
}

fn root(open: &OpenPreferences) -> gtk4::Widget {
    open.window.clone().upcast()
}

/// The button the core anchors at `anchor`.
fn button(open: &OpenPreferences, anchor: &str) -> gtk4::Button {
    find_named_as(&root(open), anchor).unwrap_or_else(|| panic!("{anchor} is mounted"))
}

/// The text entry of the fake page.
fn entry(open: &OpenPreferences) -> gtk4::Entry {
    find_widget(&root(open), &|widget| {
        widget.is_mapped() && widget.is::<gtk4::Entry>()
    })
    .and_downcast()
    .expect("the fake page has its entry")
}

/// The chooser the folder button opened, once it is up.
fn chooser() -> Option<gtk4::FileChooserDialog> {
    gtk4::Window::list_toplevels()
        .into_iter()
        .find_map(|window| window.downcast::<gtk4::FileChooserDialog>().ok())
}

/// Shows the windows in the dark or the light scheme. Greybird has no dark variant: only the name
/// gives the plain window its light text.
fn set_scheme(settings: &gtk4::Settings, dark: bool) {
    settings.set_gtk_application_prefer_dark_theme(dark);
    settings.set_gtk_theme_name(Some(if dark { "Greybird-dark" } else { "Greybird" }));
}

/// The three permission levels of the fake page.
fn levels(open: &OpenPreferences) -> [gtk4::ToggleButton; 3] {
    super::descendants(&root(open))
        .into_iter()
        .filter(|widget| widget.is_mapped() && widget.has_css_class("permission-level"))
        .map(|widget| {
            widget
                .downcast::<gtk4::ToggleButton>()
                .expect("a permission level")
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("three permission levels")
}

/// The contrast between `tray` and the edge of `level`. The theme may draw a line of its own on
/// the first pixel, so the better of the first two counts.
fn edge_contrast(window: &gtk4::Widget, level: &gtk4::Widget, tray: [u8; 3]) -> f64 {
    [0.0, 1.0]
        .map(|inset| {
            let edge = super::badge_contrast::painted_at_left(window, level, inset);
            tessera_ui::wcag::contrast_ratio(edge.map(f64::from), tray.map(f64::from))
        })
        .into_iter()
        .fold(0.0, f64::max)
}

/// A chosen level that Tab reaches shows the focus ring around it and keeps its own outline, in
/// both schemes and with more contrast.
pub fn chosen_level_shows_its_focus_ring(look: Rc<dyn GtkLook>, id: &str) {
    use super::badge_contrast::{painted_at_left, painted_pill_colors};
    use tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast;

    let settings = gtk4::Settings::default().unwrap();
    // A ring read while it fades in has neither colour.
    settings.set_gtk_enable_animations(false);
    let open = open(look, id, None);
    let window = open.window.upcast_ref::<gtk4::Widget>();
    let input = super::input::KeyboardInput::new(&open.window);
    for (dark, contrast) in [(false, false), (true, false), (false, true), (true, true)] {
        let state = format!("dark={dark}, more contrast={contrast}");
        set_scheme(&settings, dark);
        set_provider_high_contrast(contrast);
        let [first, chosen, _] = levels(&open);
        chosen.emit_clicked();
        gtk4::prelude::GtkWindowExt::set_focus(&open.window, None::<&gtk4::Widget>);
        pump_for(Duration::from_millis(500));
        let level = chosen.upcast_ref::<gtk4::Widget>();
        let label = find_widget(first.upcast_ref(), &|w| w.is::<gtk4::Label>())
            .expect("the level has its name");
        let outline = || edge_contrast(window, level, painted_pill_colors(window, &label).fill);
        // The ring starts 2 px outside the level.
        let beside = || painted_at_left(window, level, -3.0);
        let unfocused = beside();
        assert!(outline() >= 3.0, "no outline without the focus, {state}");

        assert!(first.grab_focus(), "a level takes the focus, {state}");
        for _ in 0..3 {
            if !chosen.has_focus() {
                input.press("Tab");
            }
        }
        assert!(
            wait_until(|| chosen.has_visible_focus()),
            "Tab does not reach the chosen level, {state}"
        );
        assert!(
            wait_until(|| beside() != unfocused),
            "the chosen level shows no focus ring, {state}"
        );
        assert!(outline() >= 3.0, "the ring hides the outline, {state}");
    }
    set_provider_high_contrast(false);
    open.window.destroy();
}

/// The contributed page's anchors are mounted under their names, each its own button.
pub fn anchors_mount(look: Rc<dyn GtkLook>, id: &str) {
    let original_accent = tessera_ui::accent::user_accent();
    tessera_ui::plugin::notify_accent(Some([230, 97, 0]));
    let settings = gtk4::Settings::default().unwrap();
    // A level read while its colour fades shows neither state.
    let animations = settings.is_gtk_enable_animations();
    settings.set_gtk_enable_animations(false);
    let open = open(look, id, None);
    let original = settings.is_gtk_application_prefer_dark_theme();
    let theme = settings.gtk_theme_name();
    for dark in [false, true] {
        set_scheme(&settings, dark);
        for width in [430, 1120] {
            open.window.set_default_size(width, 900);
            tessera_ui_gtk_toolkit::preferences::hold_width(&open.window, width);
            assert!(
                wait_until(|| open.window.width() == width),
                "window did not reach {width}px"
            );
            pump_for(Duration::from_millis(500));
            let title = button(&open, FAKE_ANCHOR);
            let caption = find_widget(title.upcast_ref(), &|w| w.is::<gtk4::Label>()).unwrap();
            let column = title.parent().unwrap();
            let left = title.compute_bounds(&column).unwrap().x();
            let text_left = caption.compute_bounds(&column).unwrap().x();
            assert!(
                (left - text_left).abs() < 0.5,
                "button {left}, label {text_left}"
            );
            use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
            let scheme = if dark {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
            let rgb = |role| {
                let c =
                    tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette.color(role, scheme);
                [c.red, c.green, c.blue]
            };
            let accent =
                tessera_ui::accent::raw_accent_in_force(dark).unwrap_or_else(|| rgb(Color::Accent));
            let paint = tessera_ui::accent::AccentPaint::new(accent, dark, rgb(Color::Card));
            let levels = levels(&open);
            for picked in &levels {
                picked.emit_clicked();
                assert!(wait_until(|| levels
                    .iter()
                    .all(|level| level.is_active() == (level == picked))));
                for level in &levels {
                    let level = level.upcast_ref::<gtk4::Widget>();
                    let label = find_widget(level, &|w| w.is::<gtk4::Label>())
                        .and_downcast::<gtk4::Label>()
                        .expect("the level has its name");
                    assert!(
                        !label.layout().is_ellipsized(),
                        "{:?} is ellipsized at {width}px, dark={dark}",
                        label.text()
                    );
                    let (_, natural, _, _) =
                        label.measure(gtk4::Orientation::Vertical, label.width());
                    assert!(
                        label.height() >= natural,
                        "{:?} allocated {}, natural {natural}, button {}, dark={dark}",
                        label.text(),
                        label.height(),
                        level.height()
                    );
                    let chosen = level.state_flags().contains(gtk4::StateFlags::CHECKED);
                    assert_eq!(chosen, level == picked.upcast_ref::<gtk4::Widget>());
                    let (fill, ink) = paint.permission(chosen, rgb(Color::Text));
                    // A free level paints no fill: `fill` is then the card, which must not show.
                    let painted = wait_until(|| super::behavior::paints(level, fill) == chosen);
                    if !painted {
                        use gtk4::gdk::prelude::PaintableExt;
                        let snapshot = gtk4::Snapshot::new();
                        let paintable = gtk4::WidgetPaintable::new(Some(level));
                        paintable.snapshot(
                            &snapshot,
                            f64::from(level.width()),
                            f64::from(level.height()),
                        );
                        if let Some(node) = snapshot.to_node() {
                            let path = format!(
                                "/tmp/tessera-permission-{}-{dark}.node",
                                std::process::id()
                            );
                            eprintln!(
                                "permission render node {path}: {:?}",
                                node.write_to_file(&path)
                            );
                        }
                        eprintln!(
                            "permission state={:?} widget_opacity={} parent_opacity={:?} root_classes={:?} expected_fill={fill:?} label_color={:?}",
                            level.state_flags(),
                            level.opacity(),
                            level.parent().map(|widget| widget.opacity()),
                            level.root().map(|root| root.css_classes()),
                            label.color()
                        );
                        eprintln!(
                            "measured {:?}",
                            super::badge_contrast::painted_pill_colors(
                                open.window.upcast_ref(),
                                &label
                            )
                        );
                    }
                    assert!(painted, "level fill {chosen} {dark}");
                    if !chosen {
                        let strip =
                            tessera_ui::toolkit::names::AREA_SEGMENT_STYLE.trim_start_matches('.');
                        let tray = std::iter::successors(level.parent(), |w| w.parent())
                            .find(|widget| widget.has_css_class(strip))
                            .expect("the levels stand in their tray");
                        let window = open.window.upcast_ref::<gtk4::Widget>();
                        assert!(
                            wait_until(|| {
                                super::badge_contrast::painted_pill_colors(window, &label).fill
                                    != super::badge_contrast::painted_at_left(window, &tray, -3.0)
                            }),
                            "a free level looks like its card, dark={dark}"
                        );
                        assert!(
                            wait_until(|| {
                                let tray =
                                    super::badge_contrast::painted_pill_colors(window, &label).fill;
                                edge_contrast(window, picked.upcast_ref(), tray) >= 3.0
                            }),
                            "the edge of the chosen level reads less than 3:1 on its tray, dark={dark}"
                        );
                    }
                    let actual = label.color();
                    for (channel, byte) in [actual.red(), actual.green(), actual.blue()]
                        .into_iter()
                        .zip(ink)
                    {
                        assert!(
                            (channel * 255.0 - f32::from(byte)).abs() <= 1.0,
                            "level ink {chosen} {dark}"
                        );
                    }
                    let ratio = super::badge_contrast::painted_badge_contrast(
                        open.window.upcast_ref(),
                        &label,
                    );
                    assert!(
                        ratio >= 4.5,
                        "level {:?} reads {ratio:.2}:1, chosen={chosen}, dark={dark}",
                        label.text()
                    );
                }
            }
        }
    }
    tessera_ui::plugin::notify_accent(original_accent);
    settings.set_gtk_application_prefer_dark_theme(original);
    settings.set_gtk_theme_name(theme.as_deref());
    settings.set_gtk_enable_animations(animations);
    open.window.set_default_size(1280, 900);
    tessera_ui_gtk_toolkit::preferences::hold_width(&open.window, 1280);
    for anchor in [FAKE_ANCHOR, FAKE_FOLDER_ANCHOR] {
        assert!(button(&open, anchor).is_mapped(), "{anchor} is on screen");
    }
    use tessera_ui_test_support::test_support::extension::{CONNECT, DONE, check_connection_sheet};
    let find = |text: &str| {
        gtk4::Window::list_toplevels().into_iter().find_map(|w| {
            find_widget(&w, &|widget| {
                widget.is_mapped()
                    && widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|l| l.text() == text)
            })
        })
    };
    check_connection_sheet(
        |text| {
            if text == CONNECT {
                button(&open, "fake.connect").emit_clicked();
            } else {
                let label = find(DONE).expect("close label");
                label
                    .ancestor(gtk4::Button::static_type())
                    .and_downcast::<gtk4::Button>()
                    .unwrap()
                    .emit_clicked();
            }
            pump_for(Duration::from_millis(500));
        },
        |text| find(text).is_some(),
    );
    assert_eq!(
        entry(&open).text().as_str(),
        tessera_ui_test_support::test_support::extension::CARDS[0]
    );
    assert!(wait_until(|| focus_is_inside(
        &open.window,
        &button(&open, "fake.connect")
    )));
}

/// The sheet of a contributed page opens again when its button is pressed right after its own
/// button closed it.
pub fn a_sheet_opened_while_it_closes_stays_open(look: Rc<dyn GtkLook>, id: &str) {
    use tessera_ui_test_support::test_support::extension::DONE;
    let open = open(look, id, None);
    let connect = button(&open, "fake.connect");
    let done = || {
        gtk4::Window::list_toplevels()
            .iter()
            .find_map(|window| label_showing(window, DONE))
            .filter(|label| label.is_mapped())
    };
    connect.emit_clicked();
    assert!(wait_until(|| done().is_some()), "the sheet opens");
    done()
        .and_then(|label| label.ancestor(gtk4::Button::static_type()))
        .and_downcast::<gtk4::Button>()
        .expect("the sheet has its button")
        .emit_clicked();
    connect.emit_clicked();
    pump_for(Duration::from_millis(500));
    assert!(done().is_some(), "the press opens the sheet again");
}

/// A refused text says why inline, the entry keeps the text and takes the focus back.
pub fn a_refused_text_keeps_its_text_and_the_focus(look: Rc<dyn GtkLook>, id: &str) {
    let open = open(look, id, Some(ChangeFailure::Rejected(REFUSED.to_owned())));
    let field = entry(&open);
    field.set_text("bogus");
    pump_for(Duration::from_millis(100));
    button(&open, FAKE_ANCHOR).emit_clicked();
    assert!(
        wait_until(|| label_showing(&root(&open), REFUSED).is_some_and(|label| label.is_mapped())),
        "the refusal is said on the page"
    );
    let field = entry(&open);
    assert_eq!(field.text().as_str(), "bogus", "the entry keeps its text");
    assert!(
        wait_until(|| focus_is_inside(&open.window, &field)),
        "the focus returns to the entry"
    );
}

/// The folder button opens the toolkit's own folder chooser over the window.
pub fn the_folder_button_opens_the_native_chooser(look: Rc<dyn GtkLook>, id: &str) {
    let open = open(look, id, None);
    button(&open, FAKE_FOLDER_ANCHOR).emit_clicked();
    assert!(
        wait_until(|| chooser().is_some()),
        "the folder button opens a folder chooser"
    );
    let dialog = chooser().expect("the chooser");
    let action = dialog.action();
    dialog.response(gtk4::ResponseType::Cancel);
    assert_eq!(action, gtk4::FileChooserAction::SelectFolder);
}

/// The listener line appears once the session's listener runs, without reopening the page.
pub fn the_listener_line_follows_the_session(look: Rc<dyn GtkLook>, id: &str) {
    let open = open(look, id, None);
    let running = McpListenerState::Running
        .status_message_id()
        .expect("a running listener has a status")
        .text(&Localizer::with_locale("en"));
    assert!(label_showing(&root(&open), &running).is_none_or(|label| !label.is_mapped()));
    open.session.borrow_mut().general.mcp_listener = McpListenerState::Running;
    assert!(
        wait_until_within(Duration::from_secs(5), || label_showing(
            &root(&open),
            &running
        )
        .is_some_and(|label| label.is_mapped())),
        "the page follows the running listener"
    );
    open.session.borrow_mut().general.agent_revision = 1;
    // The section header and stack scroll together. A page can contain a disabled
    // scroller closer to the button that expands to the full content height.
    let scroll = section_stack(&open)
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_downcast::<gtk4::ScrolledWindow>()
        .expect("scrollable contributed page");
    let adjustment = scroll.vadjustment();
    assert!(
        wait_until_within(Duration::from_secs(5), || adjustment.upper()
            - adjustment.page_size()
            > 100.0),
        "{id}: upper={}, page={}, mapped={}, same scroller={}, last event (mapped, height)={:?}",
        adjustment.upper(),
        adjustment.page_size(),
        scroll.is_mapped(),
        section_stack(&open)
            .ancestor(gtk4::ScrolledWindow::static_type())
            .as_ref()
            == Some(scroll.upcast_ref::<gtk4::Widget>()),
        label_showing(&root(&open), "Event 59").map(|label| (label.is_mapped(), label.height())),
    );
    adjustment.set_value(80.0);
    open.session.borrow_mut().general.agent_revision = 2;
    open.session.borrow_mut().general.mcp_listener = McpListenerState::Stopped;
    assert!(wait_until_within(Duration::from_secs(5), || label_showing(
        &root(&open),
        &running
    )
    .is_none_or(|l| !l.is_mapped())));
    assert!((scroll.vadjustment().value() - 80.0).abs() < 1.0);
}

/// A chosen folder the session did not save raises the window's failed-save strip.
pub fn a_folder_not_saved_raises_the_failed_save_strip(look: Rc<dyn GtkLook>, id: &str) {
    let failure = ChangeFailure::NotSaved {
        message: Localizer::with_locale("en").text("ui-feedback-not-saved"),
        detail: "permission denied".to_owned(),
    };
    let open = open(look, id, Some(failure));
    assert!(banner(&open.window).is_none(), "no strip before the folder");
    button(&open, FAKE_FOLDER_ANCHOR).emit_clicked();
    assert!(wait_until(|| chooser().is_some()), "the chooser opens");
    let dialog = chooser().expect("the chooser");
    dialog
        .set_file(&gtk4::gio::File::for_path(std::env::temp_dir()))
        .expect("the chooser selects the folder");
    assert!(
        wait_until(|| dialog.file().is_some_and(|file| file.path().is_some())),
        "the chooser holds the folder"
    );
    dialog.response(gtk4::ResponseType::Accept);
    assert!(
        wait_until(|| open
            .changes
            .borrow()
            .iter()
            .any(|change| matches!(change, PreferencesChange::Contributed { .. }))),
        "the chosen folder reaches the session: {:?}",
        open.changes.borrow()
    );
    let sent = open.changes.borrow().last().cloned();
    let folder = match &sent {
        Some(PreferencesChange::Contributed { change, .. }) => {
            change["folder"].as_str().map(str::to_owned)
        }
        _ => None,
    };
    assert!(
        folder
            .as_deref()
            .is_some_and(|chosen| sent == Some(fake_folder_change(chosen))),
        "the page sends the chosen folder as its own change: {sent:?}"
    );
    assert!(
        wait_until(|| banner(&open.window).is_some()),
        "the failed save raises the strip"
    );
}
