// SPDX-License-Identifier: GPL-3.0-or-later
//! The press on a notice card of GTK.

use super::*;

/// Activate the named native control in the realized card.
pub fn assert_notice_press(
    hud: &LiveHud,
    table: &dyn tessera_ui::toolkit::layout::TranslationTable,
) {
    use tessera_ui::HudSurface;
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
        target
            .downcast::<gtk4::Button>()
            .expect("native button")
            .emit_clicked();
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
