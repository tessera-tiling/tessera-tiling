// SPDX-License-Identifier: GPL-3.0-or-later
//! Renders the dumps as aligned text or JSON: pure functions, unit-tested
//! without a display.

use serde_json::{Value, json};
use tessera_backend::{AppDebugInfo, FrameExtents, WindowDebugInfo};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::rules::{UnmanagedReason, WindowPlacementClass};
use tessera_i18n::Localizer;
use tessera_ui::preferences::window_code;
use tessera_ui::{UiChoice, UiFallback};

use super::UiRefusal;
use crate::message_ids;
mod debug_info;
pub use debug_info::render_debug_info;
use debug_info::{dump_text, refusal_text};

/// The `ui-provider-fallback` value: the unhonored override, then each
/// provider passed over with its reason.
fn fallback_text(localizer: &Localizer, fallback: &UiFallback) -> String {
    let forced = fallback.forced_label().map(|forced| {
        dump_text(
            localizer,
            message_ids::DEBUG_UI_OVERRIDE_UNUSED,
            "forced",
            forced,
        )
    });
    forced
        .into_iter()
        .chain(
            fallback.reasons.iter().map(|(id, reason)| {
                format!("{id}: {}", single_line(&refusal_text(localizer, reason)))
            }),
        )
        .collect::<Vec<_>>()
        .join("; ")
}

fn ui_json(localizer: &Localizer, ui: &Result<UiChoice, UiRefusal>) -> Value {
    match ui {
        Ok(choice) => json!({
            "provider": choice.id.as_str(),
            "forced": choice.fallback.as_ref().and_then(|fallback| fallback.forced.clone()),
            "fallback": choice.fallback.as_ref().map_or_else(Vec::new, |fallback| {
                fallback
                    .reasons
                    .iter()
                    .map(|(id, reason)| {
                        json!({ "provider": id.as_str(), "reason": refusal_text(localizer, reason) })
                    })
                    .collect()
            }),
        }),
        Err(error) => json!({ "provider": null, "error": error.as_str() }),
    }
}

/// Replaces control characters so one record stays on one line.
pub(super) fn single_line(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn frame_text(frame: Rect) -> String {
    format!(
        "{},{} {}x{}",
        frame.x(),
        frame.y(),
        frame.width(),
        frame.height()
    )
}

fn frame_json(frame: Rect) -> Value {
    json!({
        "x": frame.x(),
        "y": frame.y(),
        "width": frame.width(),
        "height": frame.height(),
    })
}

/// The `FRAME` cell of a window: `?` follows a frame whose decoration sizes
/// are unknown, which leaves them out, so it is never read as measured.
fn window_frame_text(window: &WindowDebugInfo) -> String {
    let marker = if window.frame_extents.is_some() {
        ""
    } else {
        "?"
    };
    format!("{}{marker}", frame_text(window.frame))
}

/// `frame_extents`: `null` when unknown, zeros for an undecorated window.
fn extents_json(extents: Option<FrameExtents>) -> Value {
    extents.map_or(Value::Null, |extents| {
        json!({
            "left": extents.left,
            "right": extents.right,
            "top": extents.top,
            "bottom": extents.bottom,
        })
    })
}

fn placement_key(class: WindowPlacementClass) -> &'static str {
    match class {
        WindowPlacementClass::Tiled => "tiled",
        WindowPlacementClass::Floating => "floating",
        WindowPlacementClass::Fullscreen => "fullscreen",
        WindowPlacementClass::Maximized => "maximized",
        WindowPlacementClass::Minimized => "minimized",
        WindowPlacementClass::OtherSpace => "other_space",
        WindowPlacementClass::Excluded => "excluded",
        WindowPlacementClass::Undetermined => "undetermined",
    }
}

fn reason_key(reason: UnmanagedReason) -> &'static str {
    match reason {
        UnmanagedReason::NonTileableType => "non_tileable_type",
        UnmanagedReason::Modal => "modal",
        UnmanagedReason::Transient => "transient",
        UnmanagedReason::FixedSize => "fixed_size",
    }
}

fn window_json(window: &WindowDebugInfo) -> Value {
    json!({
        "id": window.id,
        "title": window.title,
        "wm_class": window.app_name,
        "application_instance": window.application_instance,
        "frame": frame_json(window.frame),
        "frame_extents": extents_json(window.frame_extents),
        "is_managed": window.is_managed,
        "unmanaged_reason": window.unmanaged_reason.map(reason_key),
        "placement": placement_key(window.placement),
    })
}

fn app_json(app: &AppDebugInfo) -> Value {
    json!({
        "id": app.id,
        "name": app.name,
        "window_count": app.window_count,
        "windows": app.windows,
    })
}

/// Adds the conciliator's view to a rendered `--debug-info` dump: per order the
/// window, kind, `Wait` state with the time left to its deadline, and attempts.
/// `view` is `None` when no daemon answered.
pub fn append_conciliator(dump: String, view: Option<&Value>, json: bool) -> String {
    if json {
        let Ok(mut value) = serde_json::from_str::<Value>(&dump) else {
            return dump;
        };
        value["conciliator"] = view.cloned().unwrap_or(Value::Null);
        return pretty(&value);
    }
    let Some(view) = view else {
        return format!("{dump}\nconciliator: unavailable");
    };
    let empty = Vec::new();
    let orders = view["orders"].as_array().unwrap_or(&empty);
    let mut lines = vec![format!("conciliator: {} orders", orders.len())];
    for order in orders {
        let due = order["due_in_ms"]
            .as_u64()
            .map_or(String::new(), |ms| format!(" due-in-ms={ms}"));
        lines.push(format!(
            "  window {} {} wait={}{due} attempts={} generation={}{}",
            order["window"],
            order["order"].as_str().unwrap_or("?"),
            order["wait"].as_str().unwrap_or("?"),
            order["attempts"],
            order["generation"],
            if order["given_up"] == true {
                " given-up"
            } else {
                ""
            },
        ));
    }
    let pending = view["pending"].as_array().map_or(0, Vec::len);
    let divergences = view["divergences"].as_array().map_or(0, Vec::len);
    lines.push(format!("  pending: {pending} divergences: {divergences}"));
    format!("{dump}\n{}", lines.join("\n"))
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

/// Pads `cells` into left-aligned columns; the last column is not padded.
fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = header.iter().map(|cell| cell.chars().count()).collect();
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let line = |cells: Vec<&str>| -> String {
        let last = cells.len().saturating_sub(1);
        cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                if index == last {
                    (*cell).to_owned()
                } else {
                    format!("{cell:<width$}", width = widths[index])
                }
            })
            .collect::<Vec<_>>()
            .join("  ")
    };
    std::iter::once(line(header.to_vec()))
        .chain(
            rows.iter()
                .map(|row| line(row.iter().map(String::as_str).collect())),
        )
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `INSTANCE` cell: `-` when the client publishes no instance, so the
/// column never collapses into its neighbours.
fn instance_cell(instance: &str) -> String {
    if instance.is_empty() {
        "-".to_owned()
    } else {
        single_line(instance)
    }
}

/// Renders `tessera debug windows` output.
pub fn render_windows(windows: &[WindowDebugInfo], json: bool) -> String {
    if json {
        return pretty(&Value::Array(windows.iter().map(window_json).collect()));
    }
    let rows: Vec<Vec<String>> = windows
        .iter()
        .map(|window| {
            vec![
                window_code(WindowId::new(window.id)),
                window.is_managed.to_string(),
                window.unmanaged_reason.map_or("-", reason_key).to_owned(),
                placement_key(window.placement).to_owned(),
                single_line(&window.app_name),
                instance_cell(&window.application_instance),
                window_frame_text(window),
                single_line(&window.title),
            ]
        })
        .collect();
    table(
        &[
            "ID",
            "MANAGED",
            "UNMANAGED_REASON",
            "PLACEMENT",
            "CLASS",
            "INSTANCE",
            "FRAME",
            "TITLE",
        ],
        &rows,
    )
}

/// Renders `tessera debug apps` output.
pub fn render_apps(apps: &[AppDebugInfo], json: bool) -> String {
    if json {
        return pretty(&Value::Array(apps.iter().map(app_json).collect()));
    }
    let rows: Vec<Vec<String>> = apps
        .iter()
        .map(|app| {
            vec![
                single_line(&app.name),
                app.window_count.to_string(),
                app.windows
                    .iter()
                    .map(|id| window_code(WindowId::new(*id)))
                    .collect::<Vec<_>>()
                    .join(","),
            ]
        })
        .collect();
    table(&["APP", "WINDOWS", "IDS"], &rows)
}
