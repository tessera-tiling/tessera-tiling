// SPDX-License-Identifier: GPL-3.0-or-later
//! The looks the core dresses the HUD and the toast with: the measures of
//! the HUD card and the scheme of a notice.

use cxx_qt_lib::{QList, QString, QStringList};

use std::rc::Rc;

use tessera_ui::accent::parse_hex_rgb;
use tessera_ui::toolkit::component::{TagTone, Tree};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Color, ControlSize, Text};

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::focus_ring::{self, InBox, Ringed};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::qt::QtTable;

use super::{app, qobject};
use crate::peers::factory::{QtFactory, realize_tree};
use crate::peers::json::anchor_json;
use crate::preferences::toast::{toast, toast_style};

/// The drawn values the window shown now was handed; the core's own while none is open. Every
/// look the window dresses is dressed in those, never in values of the library.
fn active_drawn() -> DrawnValues {
    app().map_or(DrawnValues::DEFAULT, |app| app.drawn())
}

/// A row of the cycle in its box: it fills the box from side to side.
const fn row_in(radius: f64, to_end: f64) -> InBox {
    InBox {
        radius,
        beside: 0.0,
        to_end,
    }
}

/// The looks of the HUD and of the notices, as the QML reads them.
#[derive(Default)]
pub struct StyleCatalogRust {
    pub(super) high_contrast: bool,
}

/// The brand tag ink on the window, card, and sidebar of a live Qt palette.
pub(crate) fn tag_text_ink(
    accent: [u8; 3],
    dark: bool,
    [window, card, sidebar]: [[u8; 3]; 3],
) -> [u8; 3] {
    tessera_ui::accent::AccentPaint::in_preferences(accent, dark, window, card, sidebar).text()
}

fn rgb(color: &QString) -> Option<[u8; 3]> {
    parse_hex_rgb(&color.to_string())
}

fn all_rgb(colors: &QStringList) -> Option<Vec<[u8; 3]>> {
    colors.iter().map(rgb).collect()
}

impl qobject::StyleCatalog {
    pub fn watch_contrast(mut self: std::pin::Pin<&mut Self>) {
        use cxx_qt::Threading;
        let thread = self.qt_thread();
        let current = tessera_ui_platform_freedesktop::watch_high_contrast(move |high| {
            let _ = thread.queue(move |mut catalog| catalog.as_mut().set_high_contrast(high));
        });
        self.as_mut().set_high_contrast(current);
    }

    pub fn refresh_contrast(&self) {
        crate::platform::shim::refresh_scheme();
    }

    pub fn body_points(&self) -> f64 {
        QtTable::BODY_POINTS
    }

    pub fn text_line_height(&self, points: f64) -> f64 {
        DesignValues::qt_line_px(points)
    }

    pub fn rule_pill_radius(&self, height: f64) -> f64 {
        tessera_ui::toolkit::component::rule_pill_radius(height)
    }

    pub fn rule_pill_border(&self, tinted: bool, has_glyph: bool, width: f64) -> f64 {
        tessera_ui::toolkit::component::rule_pill_border(tinted, has_glyph, width)
    }

    pub fn ratio_readout(&self, value: u32, unit: &QString) -> QString {
        QString::from(DesignValues::ratio_readout(value, &unit.to_string()).as_str())
    }

    pub fn reduced_motion_for_long_duration(&self, milliseconds: i32) -> bool {
        tessera_ui::toolkit::appearance::reduced_motion_for_long_duration(milliseconds)
    }

    pub fn style_values(&self, units: &QString) -> QString {
        let units = serde_json::from_str(&units.to_string()).expect("Kirigami measurements");
        let table = QtTable::from_units(&units);
        let mut values = serde_json::json!(table.values());
        for (name, value) in table.chrome(&active_drawn()) {
            values[name] = value.into();
        }
        values["spacingSidebarSepInset"] = DesignValues::SIDEBAR_SEPARATOR_INSET.into();
        values["spacingCaptionRuleAbove"] = DesignValues::QT_CAPTION_RULE_ABOVE.into();
        values["spacingCaptionPadTop"] = DesignValues::QT_CAPTION_PAD_TOP.into();
        values["spacingCaptionPadBottom"] = DesignValues::QT_CAPTION_PAD_BOTTOM.into();
        values["measureStepperWidth"] =
            DesignValues::qt_stepper_width(table.control_size(ControlSize::Compact)).into();
        values["measureLevelOutline"] = DesignValues::LEVEL_OUTLINE_PX.into();
        values["measureRecordDash"] = serde_json::json!(DesignValues::QT_RECORDER_DASH);
        values["keyJoin"] = tessera_ui::preferences::KEY_JOIN.into();
        values["opacityVerdictAccent"] = DesignValues::QT_VERDICT_ACCENT_ALPHA.into();
        values["ruleTileTint"] = format!("color{:?}", DesignValues::RULE_TILE_TINT).into();
        // The fills of a notice are the same in both schemes.
        for fill in [Color::ToastFill, Color::ToastErrorFill, Color::ToastOsdFill] {
            values[format!("color{fill:?}")] = tessera_ui::accent::to_hex(fill.srgb(false)).into();
        }
        let body = QtTable::BODY_POINTS;
        let points = |permille| body * (f64::from(permille) / 1000.0);
        let (toast_points, toast_line_height) = DesignValues::qt_toast_type(body);
        values["typography"] = serde_json::json!({
            "brand": points(Text::BRAND_EM),
            "navCaption": DesignValues::QT_NAV_CAPTION_POINTS,
            "title": body * DesignValues::QT_TITLE_EM,
            "titleLineHeight": DesignValues::qt_title_line_px(body),
            "cardTitle": points(Text::CARD_TITLE_EM),
            "caption": points(Text::CAPTION_EM),
            "key": points(Text::STATUS_EM),
            "healthStatus": body * DesignValues::QT_HEALTH_STATUS_EM,
            "tag": body * DesignValues::QT_TAG_EM,
            "effect": points(Text::SUBHEAD_EM),
            "toast": toast_points,
            "toastLineHeight": toast_line_height,
        });
        QString::from(values.to_string().as_str())
    }

    pub fn accent_mark(&self, accent: &QString, dark: bool, ground: &QString) -> QString {
        let (Some(raw), Some(face)) = (rgb(accent), rgb(ground)) else {
            return accent.clone();
        };
        let mark = tessera_ui::accent::AccentPaint::new(raw, dark, face).mark();
        QString::from(tessera_ui::accent::to_hex(mark).as_str())
    }

    /// The outline of a chosen permission level on the window and the card, as `#rrggbb`. `pair` is
    /// the highlight and its text while the desktop asks for more contrast, else empty.
    pub fn level_outline(
        &self,
        accent: &QString,
        dark: bool,
        window: &QString,
        card: &QString,
        pair: &QStringList,
    ) -> QString {
        let (Some(raw), Some(window), Some(card)) = (rgb(accent), rgb(window), rgb(card)) else {
            return accent.clone();
        };
        let mut pair = pair.iter().filter_map(rgb);
        let pair = pair.next().zip(pair.next());
        let paint = tessera_ui::accent::AccentPaint::in_preferences(raw, dark, window, card, card);
        QString::from(tessera_ui::accent::to_hex(paint.level_edge_in_palette(pair)).as_str())
    }

    /// The ink of the key hint in the search field, as `#rrggbb`.
    pub fn key_hint_ink(&self, dark: bool) -> QString {
        QString::from(DrawnValues::kde_key_hint_ink(dark).hex().as_str())
    }

    pub fn preference_tint_opacity(&self) -> f64 {
        f64::from(tessera_ui::accent::PREFERENCES_ACCENT_TINT_PERCENT) / 100.0
    }

    /// The free-colour tag ink against the plain and tinted window, card, and sidebar grounds.
    pub fn tag_ink(
        &self,
        accent: &QString,
        dark: bool,
        window: &QString,
        card: &QString,
        sidebar: &QString,
    ) -> QString {
        let rgb = |color: &QString, role: Color| {
            parse_hex_rgb(&color.to_string()).unwrap_or_else(|| role.srgb(dark))
        };
        let raw = rgb(accent, Color::Accent);
        let grounds = [
            rgb(window, Color::WindowBackground),
            rgb(card, Color::Card),
            rgb(sidebar, Color::Sidebar),
        ];
        let ink = tag_text_ink(raw, dark, grounds);
        QString::from(tessera_ui::accent::to_hex(ink).as_str())
    }

    /// The least share of `ink` that an outline on `ground` keeps
    /// ([`tessera_ui::wcag::outline_floor`], fed with [`QtTable::outline_floor`]), on every
    /// ground it paints on: the card, the inset and the selection tint.
    pub fn outline_floor(
        &self,
        ink: &QString,
        ground: &QString,
        grounds: &QStringList,
        frame: f64,
        asked: bool,
    ) -> f64 {
        let Some(grounds) = all_rgb(grounds) else {
            return 0.0;
        };
        rgb(ink).zip(rgb(ground)).map_or(0.0, |(ink, ground)| {
            let frame = QtTable::outline_floor(ink, ground, frame);
            tessera_ui::wcag::outline_floor(ink, ground, &grounds, asked, frame)
        })
    }

    pub fn state_text_share(&self, state: &QString, ink: &QString, grounds: &QStringList) -> f64 {
        rgb(state)
            .zip(rgb(ink))
            .zip(all_rgb(grounds))
            .map_or(0.0, |((state, ink), grounds)| {
                tessera_ui::wcag::state_text_share(state, ink, &grounds)
            })
    }

    pub fn failure_tag_opacity(&self) -> f64 {
        f64::from(TagTone::FAILURE_FILL.alpha) / 100.0
    }

    pub fn failure_tag_ink(
        &self,
        danger: &QString,
        card: &QString,
        window: &QString,
        inset: &QString,
    ) -> QString {
        let ink = rgb(danger)
            .zip(rgb(card))
            .zip(rgb(window))
            .zip(rgb(inset))
            .map(|(((danger, card), window), inset)| {
                TagTone::failure_ink_on(danger, [card, window, inset])
            });
        ink.map_or_else(
            || danger.clone(),
            |ink| QString::from(tessera_ui::accent::to_hex(ink).as_str()),
        )
    }

    pub fn text_grounds(
        &self,
        window: &QString,
        card: &QString,
        inset: &QString,
        accent: &QString,
        selection: f64,
    ) -> QStringList {
        let grounds = rgb(window)
            .zip(rgb(card))
            .zip(rgb(inset).zip(rgb(accent)))
            .map(|((window, card), (inset, accent))| {
                tessera_ui::wcag::text_grounds(window, card, inset, accent, selection)
            });
        QStringList::from(
            &grounds
                .into_iter()
                .flatten()
                .map(|ground| QString::from(&tessera_ui::accent::to_hex(ground)))
                .collect::<QList<QString>>(),
        )
    }

    pub fn secondary_text_floor(
        &self,
        ink: &QString,
        window: &QString,
        grounds: &QStringList,
        asked: bool,
    ) -> f64 {
        rgb(ink)
            .zip(rgb(window))
            .zip(all_rgb(grounds))
            .map_or(0.0, |((ink, window), grounds)| {
                tessera_ui::wcag::secondary_text_floor(ink, window, &grounds, asked)
            })
    }

    pub fn secondary_text_ink(
        &self,
        muted: &QString,
        text: &QString,
        window: &QString,
        grounds: &QStringList,
        asked: bool,
    ) -> QString {
        rgb(muted)
            .zip(rgb(text))
            .zip(rgb(window).zip(all_rgb(grounds)))
            .map_or_else(
                || muted.clone(),
                |((muted, text), (window, grounds))| {
                    let ink =
                        tessera_ui::wcag::secondary_text_ink(muted, text, window, &grounds, asked);
                    QString::from(&tessera_ui::accent::to_hex(ink))
                },
            )
    }

    pub fn secondary_text_share(&self, ink: &QString, text: &QString, window: &QString) -> f64 {
        let rgb = |color: &QString| parse_hex_rgb(&color.to_string());
        rgb(ink)
            .zip(rgb(text))
            .zip(rgb(window))
            .map_or(1.0, |((ink, text), window)| {
                tessera_ui::wcag::secondary_text_share(ink, text, window)
            })
    }

    /// The corner of the fill of a row at `to_end` from an end of its box ([`InBox::corner`]).
    pub fn row_corner(&self, box_radius: f64, to_end: f64) -> f64 {
        row_in(box_radius, to_end).corner().unwrap_or_default()
    }

    /// The corner of the focus ring of that row ([`Ringed::corner`]).
    pub fn row_ring_corner(&self, height: f64, box_radius: f64, to_end: f64) -> f64 {
        Ringed::ListRow.corner(0.0, height, Some(row_in(box_radius, to_end)))
    }

    /// The core's focus ring width for the desktop's contrast preference.
    pub fn ring_width(&self, increased_contrast: bool) -> f64 {
        focus_ring::width(increased_contrast)
    }

    /// The core's focus ring colour, as `#rrggbb` ([`focus_ring::color`]).
    pub fn ring_color(&self, dark: bool) -> QString {
        QString::from(tessera_ui::accent::to_hex(focus_ring::color(dark)).as_str())
    }

    /// What the toast draws as a JSON object `Toast.qml` reads: the fill and the ink of
    /// each scheme, the measures and the time it stays, all from the core
    /// (`preferences/toast.rs`).
    pub fn toast_style(&self, error: bool, action: bool) -> QString {
        // The values the toast peer was realized with are what it draws.
        let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
        let node = toast(error, action);
        let anchor = tessera_ui::toolkit::layout::child_form(&node.layout, false).anchor;
        let localizer = app().map_or_else(
            || Rc::new(super::no_window_localizer()),
            |app| app.localizer(),
        );
        let realized = Tree::new(node)
            .ok()
            .and_then(|tree| realize_tree(&mut realizer, &active_drawn(), &localizer, &tree).ok());
        let style = match (realized, realizer.factory().drawn()) {
            (Some(()), Some(drawn)) => {
                let mut style = toast_style(&drawn, error, action);
                // Where the toast sits, and how far from the foot of the window, is what the
                // node declares ([`anchor_json`]).
                style["anchor"] = anchor.map_or(serde_json::Value::Null, |anchor| {
                    anchor_json(anchor, &drawn)
                });
                style
            }
            _ => serde_json::Value::Null,
        };
        QString::from(style.to_string().as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::tag_text_ink;

    /// Tags are enabled text: the ink reads 4.5:1 on the card it is painted on, in every mode,
    /// for a pale free colour as for any other.
    #[test]
    fn the_brand_tag_ink_reads_on_its_ground_in_every_mode() {
        for dark in [false, true] {
            let ground = tessera_ui::toolkit::names::Color::Card.srgb(dark);
            for accent in [
                [255, 255, 200],
                [255, 255, 255],
                [53, 132, 228],
                [30, 30, 30],
            ] {
                let ink = tag_text_ink(accent, dark, [ground; 3]);
                let ratio =
                    tessera_ui::wcag::contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                assert!(ratio >= 4.5, "{ratio:.2}:1 for {accent:?} on {ground:?}");
            }
        }
    }
}
