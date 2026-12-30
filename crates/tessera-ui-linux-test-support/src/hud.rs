// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared live HUD capture scenarios.

pub mod child;
pub mod hud_card_capture;
pub mod hud_first_frame;

fn require_toolkit_route() {
    if std::env::var("NEXTEST_BINARY_ID").is_ok_and(|id| id == "tessera-ui-gtk-toolkit::hud") {
        tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    }
}

#[derive(Clone, Copy)]
pub struct Harness {
    pub module: &'static str,
    pub compositing_modes: fn(&str) -> Vec<bool>,
    pub compositor_for: fn(bool) -> Option<crate::gtk::Compositor>,
    pub install_background: fn(&tessera_ui_gtk_toolkit::GtkHud),
    pub work_area: fn() -> tessera_core::geometry::Rect,
}
#[macro_export]
macro_rules! hud_capture_tests {
    () => {
        mod hud_card_capture {
            #[test]
            #[ignore = "live session: run with --ignored under the live-session harness"]
            fn the_card_is_translucent_and_round_only_while_the_display_composites() {
                $crate::hud::hud_card_capture::the_card_is_translucent_and_round_only_while_the_display_composites($crate::hud::Harness {
                    module: module_path!(),
                    compositing_modes: super::compositing_modes,
                    compositor_for: super::compositor_for,
                    install_background: super::install_background,
                    work_area: super::work_area,
                });
            }
        }
        mod hud_first_frame {
            #[test]
            #[ignore = "live session: run with --ignored under the live-session harness"]
            fn the_first_frame_of_the_hud_is_never_black_or_an_empty_card() {
                $crate::hud::hud_first_frame::the_first_frame_of_the_hud_is_never_black_or_an_empty_card($crate::hud::Harness {
                    module: module_path!(),
                    compositing_modes: super::compositing_modes,
                    compositor_for: super::compositor_for,
                    install_background: super::install_background,
                    work_area: super::work_area,
                });
            }
        }
    };
}
