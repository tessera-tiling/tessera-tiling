// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt window and layer-shell adapters for the guide.
use crate::platform::shim::{self, Root};
use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::panel::{
    Contrast, GUIDE_ABOVE_WINDOWS, GUIDE_FOCUS_OUTLINE, GuideViewport, LINE, Panel, PanelEvent,
    PanelSurface,
};
pub struct Guide(Option<Root>, Option<Rect>, TextDirection);
impl Guide {
    pub fn new(direction: TextDirection) -> Self {
        let load = |name: &str| {
            shim::load(&format!(
                "qrc:/qt/qml/app/tesseratiling/tessera/qml/{name}.qml"
            ))
        };
        let layer = shim::platform_name().is_some_and(|name| name.starts_with("wayland"));
        Self(
            layer
                .then(|| load("GuideLayer"))
                .flatten()
                .or_else(|| load("GuideWindow")),
            None,
            direction,
        )
    }
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.1 = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        let Some(root) = self.0 else { return };
        let asks = root.text_of("guide", "moreContrast").as_deref() == Some("true");
        let appearance = crate::platform::QtEnvironmentAppearance::new(None, None, false, asks);
        let mut scene = panel.scene_in(&[], Contrast::asked_by(&appearance));
        let mut look = HUD_CARD;
        if !crate::platform::shim::composited() {
            scene = scene.without_clear_window(tessera_ui::Platform::Linux);
            look = look.without_clear_window(tessera_ui::Platform::Linux);
        }
        let frame = self
            .1
            .and_then(|area| scene.within(area))
            .map(|f| serde_json::json!({"x":f.x(),"y":f.y(),"w":f.width(),"h":f.height()}));
        let cells:Vec<_>=scene.cells.into_iter().map(|c|serde_json::json!({
 "x":c.x,"y":c.y,"w":c.width,"h":c.height,"radius":c.radius,"text":c.text,"name":c.name,"size":c.size,"edit":c.edit,"centers":c.centers(),
 "picture":c.picture.as_deref().map(crate::preferences::pictures::diagram::card_ops),
 "ink":tessera_ui::accent::to_hex(c.ink),"fill":c.fill.map(tessera_ui::accent::to_hex),
 "line":c.line.map(|(width,color)|serde_json::json!({"w":width,"color":tessera_ui::accent::to_hex(color)}))
 })).collect();
        let room = look.badge_room();
        let (horizontal_margin, vertical_margin) = GuideViewport::Qt.margins();
        let data = serde_json::json!({
            "title":panel.title,"w":scene.width,"h":scene.height,"line":LINE,"frame":frame,
            "room":room,"cells":cells,"aboveWindows":GUIDE_ABOVE_WINDOWS,
            "outline":GUIDE_FOCUS_OUTLINE,"horizontalMargin":horizontal_margin,"verticalMargin":vertical_margin
        });
        root.set_text("guide", "payload", &data.to_string());
        root.invoke("present");
        // The QML sizes a panel without a frame, so the size is read back.
        let side = |property| {
            root.text_of("guide", property)
                .and_then(|text| text.parse::<f64>().ok())
                .map_or(0, |side| side as u32)
        };
        let start = i32::try_from(room).unwrap_or_default();
        if let Some(shown) = Rect::new(start, start, side("panelWidth"), side("panelHeight")) {
            let badge = crate::hud::badge_json(&look, shown, self.2);
            root.set_text("guide-badge", "badge", &badge);
            root.set_input_area(shown);
        }
    }
    fn event(&mut self) -> Option<PanelEvent> {
        match self.0?.text_of("guide", "answer")?.as_str() {
            "change" => Some(PanelEvent::Change),
            "close" => Some(PanelEvent::Closed),
            _ => {
                let f = self.0?.text_of("guide", "held")?.parse::<u8>().ok()?;
                Some(PanelEvent::Held(tessera_ui::panel::Held {
                    ctrl: f & 1 != 0,
                    alt: f & 2 != 0,
                    shift: f & 4 != 0,
                    meta: f & 8 != 0,
                }))
            }
        }
    }
    fn close(&mut self) {
        if let Some(root) = self.0.take() {
            root.invoke("dismiss");
            // Each opening loads a window of its own.
            root.invoke("deleteLater");
            shim::flush_deferred_deletes();
        }
    }
}
