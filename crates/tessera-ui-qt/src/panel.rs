// SPDX-License-Identifier: GPL-3.0-or-later
//! Qt window and layer-shell adapters for the guide.
use crate::platform::shim::{self, Root};
use tessera_core::geometry::Rect;
use tessera_ui::panel::{Contrast, LINE, Panel, PanelEvent, PanelSurface};
pub struct Guide(Option<Root>, Option<Rect>);
impl Guide {
    pub fn new() -> Self {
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
        )
    }
}
/// Logical tree consumed by the panel renderer.
pub fn guide_tree(panel: &Panel, contrast: Option<Contrast>) -> tessera_ui::panel::Scene {
    panel.scene_in(&[], contrast)
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.1 = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        let Some(root) = self.0 else { return };
        let asks = root.text_of("guide", "moreContrast").as_deref() == Some("true");
        let appearance = crate::platform::QtEnvironmentAppearance::new(None, None, false, asks);
        let scene = guide_tree(panel, Contrast::asked_by(&appearance));
        let frame = self
            .1
            .and_then(|area| scene.within(area))
            .map(|f| serde_json::json!({"x":f.x(),"y":f.y(),"w":f.width(),"h":f.height()}));
        let cells:Vec<_>=scene.cells.into_iter().map(|c|serde_json::json!({
 "x":c.x,"y":c.y,"w":c.width,"h":c.height,"radius":c.radius,"text":c.text,"name":c.name,"size":c.size,"edit":c.edit,
 "ink":tessera_ui::accent::to_hex(c.ink),"fill":c.fill.map(tessera_ui::accent::to_hex),
 "line":c.line.map(|(width,color)|serde_json::json!({"w":width,"color":tessera_ui::accent::to_hex(color)}))
 })).collect();
        let data = serde_json::json!({"title":panel.title,"w":scene.width,"h":scene.height,"line":LINE,"frame":frame,"cells":cells});
        root.set_text("guide", "payload", &data.to_string());
        root.invoke("present");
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

#[cfg(test)]
#[test]
fn shortcuts_panel_conforms() {
    tessera_ui_test_support::conformance::assert_guide(Some("qt"), guide_tree);
}
