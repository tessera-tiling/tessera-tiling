// SPDX-License-Identifier: GPL-3.0-or-later
//! The live HUD of GTK, as the shared suites read it back.

use super::*;

/// The live HUD both GTK providers show, as the HUD suite reads it back: the texts its card's
/// labels draw and the accessible label of the card, the line a screen reader hears.
pub struct LiveHud {
    pub hud: tessera_ui_gtk_toolkit::GtkHud,
}

impl LiveHud {
    /// A localized HUD of `app` with the core's card and timeout, placed in a work area of the
    /// screen so a notice is shown.
    #[must_use]
    pub fn new(app: &gtk4::Application, localizer: &tessera_i18n::Localizer) -> Self {
        use tessera_ui::HudSurface;
        let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
            app,
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            tessera_ui::hud::HUD_TIMEOUT,
            localizer,
        );
        hud.place_within(
            tessera_core::geometry::Rect::new(0, 0, 1280, 800).expect("a screen has room"),
        );
        Self { hud }
    }

    /// Checks the color roles the card uses from the live GTK palette.
    pub fn assert_notice_contrast(&self) {
        use tessera_ui::toolkit::names::ColorScheme;
        use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;
        use tessera_ui_test_support::conformance::hud::assert_hud_notice_contrast;

        let card = tessera_ui::hud::HUD_CARD;
        for card in [card, card.with_more_contrast()] {
            assert_hud_notice_contrast(card, |spec| {
                GtkThemePalette::resolve_live(spec, ColorScheme::Dark)
            });
        }
    }

    pub(super) fn card(&self) -> Option<gtk4::Widget> {
        Some(crate::gtk::hud_card(&self.hud).upcast())
    }
}

impl tessera_ui_test_support::conformance::RealizedHud for LiveHud {
    fn show(&mut self, tree: &tessera_ui::toolkit::component::Tree) {
        use tessera_ui::HudSurface;
        self.hud.show(tree);
        settle_layout();
    }

    fn drawn_texts(&self) -> Vec<String> {
        let Some(card) = self.card() else {
            return Vec::new();
        };
        descendants(&card)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .filter(|label| crate::gtk::is_shown(label.upcast_ref()) && !label.label().is_empty())
            // The word joiner holds the room of the sign and has no glyph.
            .map(|label| label.label().replace('\u{2060}', ""))
            .collect()
    }

    fn drawn_symbols(&self) -> Vec<(tessera_ui::toolkit::component::Symbol, u32)> {
        use tessera_ui::toolkit::component::{Level, Symbol};
        descendants(self.hud.window().upcast_ref())
            .into_iter()
            .filter(crate::gtk::is_shown)
            .filter_map(|widget| {
                if let Some(image) = widget.downcast_ref::<gtk4::Image>() {
                    return Some((Symbol::BrandMark, image.width().unsigned_abs()));
                }
                let area = widget.downcast_ref::<gtk4::DrawingArea>()?;
                let level = match area.widget_name().as_str() {
                    "tessera-hud-warning" => Level::Warning,
                    "tessera-hud-failure" => Level::Failure,
                    _ => return None,
                };
                Some((Symbol::Level(level), area.content_width().unsigned_abs()))
            })
            .collect()
    }

    fn drawn_badge(&self) -> tessera_ui_test_support::conformance::hud::DrawnBadge {
        let window: &gtk4::Widget = self.hud.window().upcast_ref();
        let card = crate::gtk::hud_card(&self.hud).upcast();
        let shown = |parent: &gtk4::Widget| {
            let mut all = descendants(parent);
            all.retain(crate::gtk::is_shown);
            all
        };
        let badge = shown(window).into_iter().find(|w| w.is::<gtk4::Image>());
        let drawn = |w: &gtk4::Widget| {
            w.is::<gtk4::Label>() || w.is::<gtk4::DrawingArea>() || w.is::<gtk4::Button>()
        };
        tessera_ui_test_support::conformance::hud::DrawnBadge {
            window: crate::gtk::bounds_in(window, window),
            card: crate::gtk::bounds_in(&card, window),
            badge: crate::gtk::bounds_in(&badge.expect("the card has its badge"), window),
            content_top: shown(&card)
                .iter()
                .filter(|w| drawn(w))
                .map(|w| crate::gtk::bounds_in(w, window).y())
                .min()
                .expect("the card draws something"),
        }
    }

    fn look(&self) -> tessera_ui::hud::HudCard {
        let composited = WidgetExt::display(self.hud.window()).is_composited();
        tessera_ui_gtk_toolkit::hud::look_on(tessera_ui::hud::HUD_CARD, composited)
    }

    fn accessible_text(&self) -> String {
        self.card()
            .and_then(|card| {
                crate::gtk::accessible_property_text(&card, gtk4::AccessibleProperty::Label)
            })
            .unwrap_or_default()
    }
}

/// Plays the core timeline on the HUD window of `hud` and reads the opacity back from the
/// native window. GTK fades a window only on a compositing display. On a non-compositing
/// display the test reports `UNRUN` and exits with code 3.
pub fn assert_hud_window_plays_timeline(test: &str, hud: &LiveHud) {
    use tessera_ui::HudSurface;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui_test_support::test_support::test_env;
    if !WidgetExt::display(hud.hud.window()).is_composited() {
        test_env::unrun(
            test,
            "compositor",
            "GTK fades a window only on a compositing display (x11-xfwm4-compositor)",
        );
        return;
    }
    // The layer shows a card an announcement filled: announce one first. The announcement plays
    // on the real clock; a hold longer than any settle keeps it from hiding the window before the
    // timeline below takes over.
    // Puts the real hold back even when the settle panics, so no later test inherits the long one.
    struct RestoreHold<'a, S: HudSurface>(&'a S);
    impl<S: HudSurface> Drop for RestoreHold<'_, S> {
        fn drop(&mut self) {
            self.0.set_timeout(tessera_ui::hud::HUD_TIMEOUT);
        }
    }
    hud.hud.set_timeout(std::time::Duration::from_secs(3600));
    let hold = RestoreHold(&hud.hud);
    hud.hud.show(&Hud::tree(&HudNotice::told(
        tessera_ui::toolkit::component::Level::Info,
        "Tall",
    )));
    settle_layout();
    drop(hold);
    tessera_ui_test_support::conformance::assert_hud_plays_timeline(
        hud.hud.driver(),
        tessera_ui::hud::HUD_CARD,
        tessera_ui::hud::HUD_TIMEOUT,
        tessera_ui_gtk_toolkit::hud::RcHudWindow::shown_opacity,
    );
}
