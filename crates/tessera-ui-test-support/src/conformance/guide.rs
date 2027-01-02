// SPDX-License-Identifier: GPL-3.0-or-later
//! The guide is an overlay, outside the preferences tree. Record logical pixels and
//! RGB bytes in paint order so duplicate labels and decorative cells stay distinct.
pub use serde_json::{Value, json};
use tessera_ui::panel::{Contrast, Panel, PanelEvent, Scene};
use tessera_ui::toolkit::{appearance::EnvironmentAppearance, names::ColorScheme};

fn snapshot(title: &str, scene: &Scene) -> Value {
    let cells: Vec<_> = scene
        .cells
        .iter()
        .map(|c| {
            json!({
                "text": c.text, "name": c.name, "edit": c.edit, "drawing": c.picture.is_some(),
                "x": c.x, "y": c.y, "width": c.width, "height": c.height,
                "radius": c.radius, "size": c.size, "ink": c.ink, "fill": c.fill, "line": c.line,
            })
        })
        .collect();
    json!({"role":"dialog","title":title,"width": scene.width, "height": scene.height, "cells": cells})
}

/// Build the expected side only. Providers must read all three frames independently.
pub fn guide_dump(title: &str, idle: &Scene, held: &Scene, events: &[&str]) -> Value {
    json!({"idle": snapshot(title,idle), "held": snapshot(title,held), "released":snapshot(title,idle), "events": events})
}

/// Report the first different cell, including missing or extra cells.
pub fn check_guide_dump(panel: &Panel, actual: &Value) -> Result<(), String> {
    compare(&reference(panel, None)?, actual)
}

fn reference(panel: &Panel, contrast: Option<Contrast>) -> Result<Value, String> {
    let mut lit = panel.clone();
    lit.held = panel.bands.first().ok_or("the fixture has no bands")?.chord;
    let expected = guide_dump(
        &panel.title,
        &panel.scene_in(&[], contrast),
        &lit.scene_in(&[], contrast),
        &["held", "released", "change", "closed"],
    );
    if expected["idle"] == expected["held"] {
        return Err("the fixture did not light a band".into());
    }
    Ok(expected)
}

fn compare(expected: &Value, actual: &Value) -> Result<(), String> {
    for state in ["idle", "held", "released"] {
        for dimension in ["role", "title", "width", "height"] {
            if expected[state][dimension] != actual[state][dimension] {
                return Err(format!(
                    "{state} {dimension}: {}, expected {}",
                    actual[state][dimension], expected[state][dimension]
                ));
            }
        }
        let cells = actual[state]["cells"]
            .as_array()
            .ok_or_else(|| format!("missing {state} cells"))?;
        let wanted = expected[state]["cells"].as_array().unwrap();
        if wanted.len() != cells.len() {
            return Err(format!(
                "{state}: {} cells, expected {}",
                cells.len(),
                wanted.len()
            ));
        }
        for (i, (a, b)) in cells.iter().zip(wanted).enumerate() {
            if a != b {
                return Err(format!("{state} cell {i}: {a}, expected {b}"));
            }
        }
    }
    if actual["events"] != expected["events"] {
        return Err(format!(
            "guide events: {}, expected {}",
            actual["events"], expected["events"]
        ));
    }
    Ok(())
}

struct Strong;
impl EnvironmentAppearance for Strong {
    fn color_scheme(&self) -> ColorScheme {
        ColorScheme::Dark
    }
    fn prefers_high_contrast(&self) -> bool {
        true
    }
}

/// A common input for all native probes. The mode "light" has an orange accent and every other
/// one a blue accent, so a colour that a toolkit fixes by itself fails one of them.
pub fn fixture(mode: &str) -> Panel {
    let l = tessera_i18n::Localizer::with_locale("en");
    Panel::build(
        &tessera_ui::PreferencesModel::new(&l),
        &l,
        3,
        4,
        "tall",
        if mode == "light" {
            [255, 149, 0]
        } else {
            [10, 132, 255]
        },
    )
}

/// The desktop preference for providers without a system palette.
pub fn strong() -> Contrast {
    Contrast::asked_by(&Strong).unwrap()
}

/// Compare native frames before publishing one complete observation. The input
/// panel supplies only the reference and the chord to expect from the keyboard.
pub fn verify(
    provider: &str,
    mode: &str,
    contrast: Option<Contrast>,
    frames: [Value; 3],
    events: [PanelEvent; 4],
) {
    verify_for_surface(provider, mode, contrast, frames, events, None);
}

/// [`verify`] on a display without see-through windows when `opaque` names its platform: the panel
/// then has the square corners the core gives it there.
pub fn verify_for_surface(
    provider: &str,
    mode: &str,
    contrast: Option<Contrast>,
    frames: [Value; 3],
    events: [PanelEvent; 4],
    opaque: Option<tessera_ui::Platform>,
) {
    let panel = fixture(mode);
    let [idle, held, released] = frames;
    let events = events.map(|event| match event {
        PanelEvent::Held(keys) if keys == panel.bands[0].chord => "held",
        PanelEvent::Held(keys) if keys == Default::default() => "released",
        PanelEvent::Change => "change",
        PanelEvent::Closed => "closed",
        PanelEvent::Held(keys) => panic!("unexpected panel input {keys:?}"),
    });
    let observed = json!({"idle":idle,"held":held,"released":released,"events":events});
    let expected = native_reference(provider, mode, contrast, opaque);
    if let Some(root) = std::env::var_os("TESSERA_NODE_DUMP_DIR") {
        let dir = std::path::PathBuf::from(root).join(provider);
        std::fs::create_dir_all(&dir).unwrap();
        let dump =
            json!({"provider":provider, "mode":mode,"expected":expected,"observed":observed});
        std::fs::write(
            dir.join(format!("shortcuts-panel.{mode}.observed.json")),
            serde_json::to_vec(&dump).unwrap(),
        )
        .unwrap();
    }
    compare(&expected, &observed).unwrap_or_else(|e| panic!("{provider} {mode}: {e}"));
    // Negative control on every provider's own capture, including plain palettes.
    let mut drift = observed;
    drift["held"]["cells"][0]["line"] = json!([99, [1, 2, 3]]);
    assert!(compare(&expected, &drift).is_err());
}

fn native_reference(
    provider: &str,
    mode: &str,
    contrast: Option<Contrast>,
    opaque: Option<tessera_ui::Platform>,
) -> Value {
    let panel = fixture(mode);
    let mut expected = reference(&panel, contrast).unwrap();
    let radius = opaque.map(|platform| {
        let scene = panel.scene_in(&[], contrast).without_clear_window(platform);
        scene.cells[0].radius
    });
    for state in ["idle", "held", "released"] {
        if let Some(radius) = radius {
            expected[state]["cells"][0]["radius"] = json!(radius);
        }
        // Preserve platform roles. A window control alone cannot establish a dialog subtype.
        expected[state]["role"] = json!(match provider {
            "macos" => "AXWindow",
            _ => "dialog",
        });
        for cell in expected[state]["cells"].as_array_mut().unwrap() {
            if cell["drawing"] == true {
                // A drawing has no text size and no text colour.
                let cell = cell.as_object_mut().unwrap();
                cell.retain(|field, _| field != "size" && field != "ink");
            }
        }
    }
    expected
}

/// A panel peer for testing the poll-loop controller without a desktop.
#[derive(Clone, Default)]
pub struct GuidePeer {
    pub panels: std::rc::Rc<std::cell::RefCell<Vec<tessera_ui::panel::Panel>>>,
    pub scenes: std::rc::Rc<std::cell::RefCell<Vec<tessera_ui::panel::Scene>>>,
    pub closed: std::rc::Rc<std::cell::Cell<usize>>,
    pub events:
        std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<tessera_ui::panel::PanelEvent>>>,
    /// The window the peer asks the session to place; `None`: it places itself.
    pub window: std::rc::Rc<std::cell::Cell<Option<tessera_ui::hud::NativeWindow>>>,
}
impl tessera_ui::panel::PanelSurface for GuidePeer {
    fn show(&mut self, panel: &tessera_ui::panel::Panel) {
        self.panels.borrow_mut().push(panel.clone());
        self.scenes.borrow_mut().push(panel.scene(&[]));
    }
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        self.window.get().map_or(
            tessera_ui::hud::HudPlacement::Surface,
            tessera_ui::hud::HudPlacement::WindowManager,
        )
    }
    fn close(&mut self) {
        self.closed.set(self.closed.get() + 1);
    }
    fn event(&mut self) -> Option<tessera_ui::panel::PanelEvent> {
        self.events.borrow_mut().pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::GuidePeer;
    use tessera_ui::panel::{Controller, Panel, PanelEvent};
    #[test]
    fn role_mismatch_reports_both_values() {
        let expected = super::json!({"idle": {"role": "dialog"}});
        let actual = super::json!({"idle": {"role": "other"}});
        let error = super::compare(&expected, &actual).unwrap_err();
        assert!(
            error.contains("dialog") && error.contains("other"),
            "{error}"
        );
    }
    #[test]
    fn shortcuts_panel_repaints_only_changes_and_dies_with_the_loop() {
        let peer = GuidePeer::default();
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        let make = || Some(Box::new(peer.clone()) as Box<dyn tessera_ui::panel::PanelSurface>);
        {
            let mut controller = Controller::default();
            for _ in 0..2 {
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
            }
            assert_eq!(&*peer.scenes.borrow(), &[panel.scene(&[])]);
            peer.events.borrow_mut().push_back(PanelEvent::Change);
            assert!(matches!(
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {})),
                Some(PanelEvent::Change)
            ));
            assert_eq!(peer.closed.get(), 1);
            controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
            peer.events.borrow_mut().push_back(PanelEvent::Closed);
            assert!(matches!(
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {})),
                Some(PanelEvent::Closed)
            ));
            controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
        }
        assert_eq!(peer.closed.get(), 3);
    }
}
