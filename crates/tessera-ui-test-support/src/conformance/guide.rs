// SPDX-License-Identifier: GPL-3.0-or-later
//! The guide is an overlay, outside the preferences tree. Record logical pixels and
//! RGB bytes in paint order so duplicate labels and decorative cells stay distinct.
use serde_json::{Value, json};
use tessera_ui::panel::{Contrast, Controller, Panel, PanelEvent, PanelSurface, Scene};
use tessera_ui::toolkit::{appearance::EnvironmentAppearance, names::ColorScheme};

fn snapshot(scene: &Scene) -> Value {
    let cells: Vec<_> = scene
        .cells
        .iter()
        .map(|c| {
            json!({
                "text": c.text, "name": c.name, "edit": c.edit,
                "x": c.x, "y": c.y, "width": c.width, "height": c.height,
                "radius": c.radius, "size": c.size, "ink": c.ink, "fill": c.fill, "line": c.line,
            })
        })
        .collect();
    json!({"width": scene.width, "height": scene.height, "cells": cells})
}

/// Normalize two observations from a provider and the events of two openings.
pub fn guide_dump(idle: &Scene, held: &Scene, events: &[&str]) -> Value {
    json!({"idle": snapshot(idle), "held": snapshot(held), "events": events})
}

/// Report the first different cell, including missing or extra cells.
pub fn check_guide_dump(panel: &Panel, actual: &Value) -> Result<(), String> {
    compare(&reference(panel, None)?, actual)
}

fn reference(panel: &Panel, contrast: Option<Contrast>) -> Result<Value, String> {
    let mut lit = panel.clone();
    lit.held = panel.bands.first().ok_or("the fixture has no bands")?.chord;
    let expected = guide_dump(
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
    for state in ["idle", "held"] {
        for dimension in ["width", "height"] {
            if expected[state][dimension] != actual[state][dimension] {
                return Err(format!("{state} {dimension} differs"));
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

/// Drive the same two openings for every renderer. Only providers with a gate
/// route follow a contrast preference. Keep inspector observations separate.
pub fn assert_guide(provider: Option<&str>, tree: impl Fn(&Panel, Option<Contrast>) -> Scene) {
    let l = tessera_i18n::Localizer::with_locale("en");
    let panel = Panel::build(
        &tessera_ui::PreferencesModel::new(&l),
        &l,
        3,
        4,
        "tall",
        [10, 132, 255],
    );
    let peer = super::GuidePeer::default();
    let mut controller = Controller::default();
    let mut update = || {
        controller.update(
            true,
            || Some(Box::new(peer.clone()) as Box<dyn PanelSurface>),
            || panel.clone(),
        )
    };
    assert!(update().is_none());
    let mut events = Vec::new();
    for keys in [panel.bands[0].chord, Default::default()] {
        peer.events.borrow_mut().push_back(PanelEvent::Held(keys));
        assert!(update().is_none());
        let panels = peer.panels.borrow();
        let shown = panels.last().unwrap().held;
        assert_eq!(shown, keys);
        events.push(if shown == Default::default() {
            "released"
        } else {
            "held"
        });
    }
    for event in [PanelEvent::Change, PanelEvent::Closed] {
        if peer.closed.get() == 1 {
            assert!(update().is_none());
        }
        peer.events.borrow_mut().push_back(event);
        events.push(match update() {
            Some(PanelEvent::Change) => "change",
            Some(PanelEvent::Closed) => "closed",
            _ => panic!("missing terminal event"),
        });
    }
    assert_eq!(peer.closed.get(), 2);
    let panels = peer.panels.borrow();
    let [idle, held, released, reopened] = panels.as_slice() else {
        panic!("expected four paints")
    };
    assert_eq!(idle, released);
    assert_eq!(idle, reopened);
    let observe = |contrast| guide_dump(&tree(idle, contrast), &tree(held, contrast), &events);
    let mut actual = observe(None);
    let mut expected = reference(&panel, None).unwrap();
    compare(&expected, &actual).unwrap();
    let Some(provider) = provider else { return };
    let contrast = Contrast::asked_by(&Strong).expect("requested contrast");
    let strong = observe(Some(contrast));
    let wanted = reference(&panel, Some(contrast)).unwrap();
    compare(&wanted, &strong).unwrap();
    assert!(
        strong["idle"]["cells"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cell| !cell["line"].is_null())
    );
    if let Some(root) = std::env::var_os("TESSERA_NODE_DUMP_DIR") {
        let dir = std::path::PathBuf::from(root).join(provider);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, dump, variant) in [
            ("tree", &mut actual, strong),
            ("core", &mut expected, wanted),
        ] {
            dump["contrast"] = variant;
            dump["provider"] = json!(provider);
            dump["title"] = json!(panel.title);
            dump["role"] = json!("dialog");
            std::fs::write(
                dir.join(format!("shortcuts-panel.{name}.json")),
                serde_json::to_vec(dump).unwrap(),
            )
            .unwrap();
        }
    }
}
