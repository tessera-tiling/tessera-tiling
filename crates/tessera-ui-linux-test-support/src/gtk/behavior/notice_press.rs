// SPDX-License-Identifier: GPL-3.0-or-later
//! The press on a notice card of GTK.

use super::*;
use gtk4::{gio, glib};

/// Whether the desktop can keep the focus from a card. A Wayland client cannot ask GNOME for that:
/// the extension of Tessera does it, so it must run in the version of this tree. Without it the
/// test announces `UNRUN`. The product shows no card there either, because the extension names the
/// monitors.
fn card_rule_or_unrun(test: &str) -> bool {
    let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| {
        names
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("gnome"))
    });
    let wayland = gtk4::gdk::Display::default()
        .is_some_and(|display| display.type_().name() == "GdkWaylandDisplay");
    if !gnome || !wayland {
        return true;
    }
    let ours: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tessera-backend-gnome/extension/metadata.json"
    ))
    .expect("the metadata of the extension");
    let info = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .and_then(|bus| {
            bus.call_sync(
                Some("org.gnome.Shell.Extensions"),
                "/org/gnome/Shell/Extensions",
                "org.gnome.Shell.Extensions",
                "GetExtensionInfo",
                Some(&(ours["uuid"].as_str().expect("a uuid"),).to_variant()),
                None,
                gio::DBusCallFlags::NONE,
                2000,
                gio::Cancellable::NONE,
            )
        })
        .map(|reply| glib::VariantDict::new(Some(&reply.child_value(0))));
    let number = |key: &str| {
        let info = info.as_ref().ok()?;
        info.lookup_value(key, None)?.get::<f64>()
    };
    // GNOME Shell calls a running extension state 1.
    let (state, protocol) = (number("state"), number("protocol-version"));
    let ready = state == Some(1.0) && protocol == ours["protocol-version"].as_f64();
    if !ready {
        tessera_ui_test_support::test_support::test_env::unrun(
            test,
            "gnome-extension",
            &format!(
                "the extension of this tree does not run: state {state:?}, protocol {protocol:?}"
            ),
        );
    }
    ready
}

/// Activate the named native control in the realized card.
pub fn assert_notice_press(
    test: &str,
    hud: &LiveHud,
    table: &dyn tessera_ui::toolkit::layout::TranslationTable,
) {
    check(test, hud, table, gtk4::Button::emit_clicked);
}

/// [`assert_notice_press`] with the pointer of an X11 session.
pub fn assert_notice_click(
    test: &str,
    hud: &LiveHud,
    table: &dyn tessera_ui::toolkit::layout::TranslationTable,
) {
    use super::super::{click_root, hittable_centre, x11_window_id, xwininfo_rect};
    check(test, hud, table, |button| {
        let window = hud.hud.window();
        let mut centre = None;
        assert!(
            super::super::wait_until(|| {
                centre = hittable_centre(window, button.upcast_ref());
                centre.is_some()
            }),
            "the pointer reaches the button"
        );
        let ((x, y), (shadow_x, shadow_y)) = (centre.expect("found"), window.surface_transform());
        let (left, top, ..) = xwininfo_rect(x11_window_id(window));
        // shortcut: a scale factor of 1, like every real click of these tests.
        let root = |origin: i32, at: f64| (f64::from(origin) + at).round() as u32;
        click_root(root(left, x + shadow_x), root(top, y + shadow_y));
    });
}

fn check(
    test: &str,
    hud: &LiveHud,
    table: &dyn tessera_ui::toolkit::layout::TranslationTable,
    click: impl Fn(&gtk4::Button),
) {
    use tessera_ui::HudSurface;
    if !card_rule_or_unrun(test) {
        return;
    }
    hud.hud.set_timeout(std::time::Duration::from_secs(8));
    fn find(widget: &gtk4::Widget, label: &str) -> Option<gtk4::Widget> {
        if let Some(button) = widget.downcast_ref::<gtk4::Button>()
            && button.label().as_deref() == Some(label)
        {
            return Some(widget.clone());
        }
        if let Some(text) = widget.downcast_ref::<gtk4::Label>()
            && text.text().as_str() == label
        {
            return Some(widget.clone());
        }
        let mut child = widget.first_child();
        while let Some(widget) = child {
            if let Some(button) = find(&widget, label) {
                return Some(button);
            }
            child = widget.next_sibling();
        }
        None
    }
    let editor = gtk4::Window::new();
    editor.present();
    assert!(wait_until_within(std::time::Duration::from_secs(3), || {
        editor.is_active()
    }));
    let press = |label: &str, button: bool| {
        let card = hud.card().expect("card");
        let target = find(&card, label).expect("named control");
        let bounds = target.compute_bounds(&card).expect("realized control");
        let frame = card.compute_bounds(&card).expect("card bounds");
        assert!(
            frame.contains_rect(&bounds),
            "{label}: {bounds:?} in {frame:?}"
        );
        if !button {
            let point = gtk4::graphene::Point::new(
                bounds.x() + bounds.width() / 2.0,
                bounds.y() + bounds.height() / 2.0,
            );
            let hit = card
                .pick(
                    f64::from(point.x()),
                    f64::from(point.y()),
                    gtk4::PickFlags::DEFAULT,
                )
                .expect("title hit");
            assert!(!hit.activate(), "the title is actionable");
            // A whole-card click gesture would receive the same press through an ancestor.
            for widget in std::iter::successors(Some(hit), |child| child.parent()) {
                let local = card.compute_point(&widget, &point).expect("same window");
                let controllers = widget.observe_controllers();
                for gesture in (0..controllers.n_items())
                    .filter_map(|at| controllers.item(at)?.downcast::<gtk4::GestureClick>().ok())
                {
                    for signal in ["pressed", "released"] {
                        gesture.emit_by_name::<()>(
                            signal,
                            &[&1_i32, &f64::from(local.x()), &f64::from(local.y())],
                        );
                    }
                }
                if widget == card {
                    break;
                }
            }
            return;
        }
        let least = table.metric(tessera_ui::toolkit::names::Measure::MinTarget) as f32;
        assert!(
            bounds.width() >= least && bounds.height() >= least,
            "{label}: {bounds:?}"
        );
        click(&target.downcast().expect("native button"));
    };
    tessera_ui_test_support::conformance::assert_notice_press_with_title(
        &hud.hud,
        || {
            settle_layout();
            assert!(editor.is_active(), "the card took focus from the editor");
        },
        press,
        || hud.hud.window().is_visible(),
    );
    editor.close();
}
