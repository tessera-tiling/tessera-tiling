// SPDX-License-Identifier: GPL-3.0-or-later
//! The guide is an overlay, outside the preferences tree. Record logical pixels and
//! RGB bytes in paint order so duplicate labels and decorative cells stay distinct.
use serde_json::{Value, json};
use tessera_ui::panel::{Panel, Scene};

fn snapshot(scene: &Scene) -> Value {
    let cells: Vec<_> = scene
        .cells
        .iter()
        .map(|c| {
            json!({
                "text": c.text, "name": c.name, "edit": c.edit,
                "x": c.x, "y": c.y, "width": c.width, "height": c.height,
                "radius": c.radius, "size": c.size, "ink": c.ink, "fill": c.fill,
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
    let mut lit = panel.clone();
    lit.held = panel.bands.first().ok_or("the fixture has no bands")?.chord;
    let expected = guide_dump(
        &panel.scene(&[]),
        &lit.scene(&[]),
        &["held", "released", "change", "closed"],
    );
    if expected["idle"] == expected["held"] {
        return Err("the fixture did not light a band".into());
    }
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
