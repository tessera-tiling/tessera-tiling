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

    /// Checks the label and the layout drawing from the rendered GTK card pixels.
    pub fn assert_painted_contrast(&mut self, language: &tessera_i18n::Localizer) {
        use tessera_core::layout::LayoutId;
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::hud::{Hud, HudNotice, HudSurface, NoticeAction};
        use tessera_ui::plugin::{notify_accent, notify_scheme};
        use tessera_ui::toolkit::component::TextRef;
        use tessera_ui::tray::TrayAction;
        use tessera_ui_test_support::conformance::hud::{
            PaintedHudContrast, assert_painted_hud_contrast, painted_label_pair,
        };
        let notice =
            HudNotice::layout_card(LayoutId::Tall, Some("Arbeitsbereich"), Some(3), language)
                .with_actions(
                    NoticeAction {
                        label: TextRef::verbatim("Öffnen"),
                        action: TrayAction::OpenPreferences,
                    },
                    None,
                    language,
                );
        let tree = Hud::tree(&notice);
        self.hud
            .input()
            .expect("a card input")
            .bind(std::sync::Arc::new(|_| {}));
        assert_painted_hud_contrast(|scheme, accent| {
            let dark = scheme.is_dark();
            notify_scheme(if dark {
                SchemeChoice::Dark
            } else {
                SchemeChoice::Light
            });
            notify_accent(Some(accent));
            self.hud.show(&tree);
            settle_layout();
            let (card, at) = self.pixels(dark);
            let widgets = descendants(&card);
            let button = widgets
                .iter()
                .find(|widget| widget.is::<gtk4::Button>())
                .expect("the notice button");
            let drawing = widgets
                .iter()
                .find(|widget| widget.is::<gtk4::DrawingArea>())
                .expect("the layout drawing");
            let button = button.compute_bounds(&card).expect("button bounds");
            let drawing = drawing.compute_bounds(&card).expect("thumbnail bounds");
            let (x, y, w, h) = (button.x(), button.y(), button.width(), button.height());
            let label = painted_label_pair(
                ((y + h / 4.0) as usize..(y + 3.0 * h / 4.0) as usize)
                    .flat_map(|y| {
                        ((x + w / 8.0) as usize..(x + 7.0 * w / 8.0) as usize).map(move |x| [x, y])
                    })
                    .map(|[x, y]| at(x, y)),
            );
            let (x, y) = (drawing.x(), drawing.y() + drawing.height() / 2.0);
            let drawing = [
                at((x + drawing.width() / 4.0) as usize, y as usize),
                at((x + 1.0) as usize, y as usize),
            ];
            PaintedHudContrast { label, drawing }
        });
        notify_accent(None);
        notify_scheme(SchemeChoice::System);
    }

    /// The live card and the colour it paints at a point, over a black or a white desktop.
    fn pixels(&self, dark: bool) -> (gtk4::Widget, impl Fn(usize, usize) -> [u8; 3]) {
        let card = self.card().expect("the live card");
        let texture = super::painted_pixels(&card);
        let stride = card.width() as usize;
        let paper = if dark { 0 } else { 255 };
        let at = move |x: usize, y: usize| {
            let offset = 4 * (y * stride + x);
            let [b, g, r, a]: [u8; 4] = texture[offset..offset + 4]
                .try_into()
                .expect("a paint pixel");
            [r, g, b].map(|value| value.saturating_add((paper * (255 - u32::from(a)) / 255) as u8))
        };
        (card, at)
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
            .map(|label| {
                let layout = label.layout();
                let (width, height) = layout.pixel_size();
                assert!(
                    !layout.is_ellipsized()
                        && width <= label.width() + 1
                        && height <= label.height() + 1,
                    "HUD label {:?} is clipped: layout {width}×{height}, widget {}×{}",
                    label.label(),
                    label.width(),
                    label.height()
                );
                label.label().replace('\u{2060}', "")
            })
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
        self.hud.card_look()
    }

    fn accessible_text(&self) -> String {
        self.card()
            .and_then(|card| {
                crate::gtk::accessible_property_text(&card, gtk4::AccessibleProperty::Label)
            })
            .unwrap_or_default()
    }
}

/// The setting that turns the motion of the offer off.
const ANIMATIONS: &str = "gtk-enable-animations";

impl tessera_ui_test_support::conformance::RealizedOffer for LiveHud {
    /// The card stands still and stays: the layout settles only when nothing moves.
    fn show_in(
        &mut self,
        area: tessera_core::geometry::Rect,
        tree: &tessera_ui::toolkit::component::Tree,
    ) {
        use tessera_ui::HudSurface;
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_property(ANIMATIONS, false);
        self.hud.set_timeout(std::time::Duration::from_secs(60));
        let input = self.hud.input().expect("a card input");
        input.bind(std::sync::Arc::new(|_| {}));
        self.hud.place_within(area);
        self.hud.show(tree);
        settle_layout();
    }

    /// [`RealizedHud::drawn_texts`] panics on a label that is cut.
    ///
    /// [`RealizedHud::drawn_texts`]: tessera_ui_test_support::conformance::RealizedHud::drawn_texts
    fn whole_texts(&self) -> Vec<String> {
        tessera_ui_test_support::conformance::RealizedHud::drawn_texts(self)
    }

    fn spoken(&self) -> String {
        tessera_ui_test_support::conformance::RealizedHud::accessible_text(self)
    }

    fn picture_names(&self) -> Vec<String> {
        descendants(&self.card().expect("the live card"))
            .into_iter()
            .filter(|widget| widget.is::<gtk4::DrawingArea>() && crate::gtk::is_shown(widget))
            .filter_map(|area| {
                crate::gtk::accessible_property_text(&area, gtk4::AccessibleProperty::Label)
            })
            .collect()
    }

    fn card_and_button(
        &self,
        label: &str,
    ) -> (tessera_core::geometry::Rect, tessera_core::geometry::Rect) {
        let window: &gtk4::Widget = self.hud.window().upcast_ref();
        let card = self.card().expect("the live card");
        let holds = |button: &gtk4::Widget| {
            descendants(button).into_iter().any(|widget| {
                widget
                    .downcast::<gtk4::Label>()
                    .is_ok_and(|text| text.label() == label)
            })
        };
        let button = descendants(&card)
            .into_iter()
            .find(|widget| widget.is::<gtk4::Button>() && holds(widget))
            .expect("the button with the label");
        (
            crate::gtk::bounds_in(&card, window),
            crate::gtk::bounds_in(&button, window),
        )
    }

    fn painted(
        &mut self,
        desktop: tessera_ui::toolkit::names::ColorScheme,
        texts: &[String],
    ) -> Vec<[[u8; 3]; 2]> {
        use tessera_ui_test_support::conformance::hud::painted_label_pair;
        let (card, at) = self.pixels(desktop.is_dark());
        let labels: Vec<gtk4::Label> = descendants(&card)
            .into_iter()
            .filter_map(|widget| widget.downcast().ok())
            .collect();
        let sample = |text: &String| {
            let label = labels
                .iter()
                .find(|label| label.label().replace('\u{2060}', "") == *text)
                .expect("the label of the text");
            let place = label.compute_bounds(&card).expect("label bounds");
            let (x, y) = (place.x() as usize, place.y() as usize);
            let (right, bottom) = (
                (place.x() + place.width()) as usize,
                (place.y() + place.height()) as usize,
            );
            painted_label_pair(
                (y..bottom)
                    .flat_map(|y| (x..right).map(move |x| [x, y]))
                    .map(|[x, y]| at(x, y)),
            )
        };
        texts.iter().map(sample).collect()
    }

    fn close(&mut self) {
        tessera_ui::HudSurface::destroy(&self.hud);
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.reset_property(ANIMATIONS);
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
