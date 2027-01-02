// SPDX-License-Identifier: Elastic-2.0
//! Requests sent from Tessera to the layout worker.
//!
//! The wire form follows the `layout()` contract of the JS layout bridge: windows and
//! screen geometry use screen-root coordinates plus floating-point sizes, and
//! the operation selects which documented layout hook the worker invokes.
//! Unknown fields are rejected, so a stale worker fails with `InvalidRequest`
//! on a field it does not know instead of silently ignoring one that changes
//! layout semantics; an optional `#[serde(default)]` field is therefore additive
//! and needs no `PROTOCOL_VERSION` bump, while removing, reinterpreting, or
//! requiring a field does. One exception: serde decodes the unit
//! variants of the internally tagged `LayoutOperation`/`LayoutChange` through
//! `IgnoredAny`, so extra fields on those are dropped; the exact
//! `PROTOCOL_VERSION` match keeps that harmless.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum windows, assignment-map entries, and frames the worker accepts per request.
pub const MAX_WIRE_ENTRIES: usize = 4096;

/// A rectangle in screen-root coordinates.
///
/// Sizes are floating point because JavaScript may compute fractional frames;
/// the worker validates and rounds them before producing placements.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns `true` when every field is finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
    }

    /// Returns `true` when every field is finite and both sizes are positive.
    #[must_use]
    pub fn is_finite_and_positive(self) -> bool {
        self.is_finite() && self.width > 0.0 && self.height > 0.0
    }
}
/// Protocol-neutral application identifiers; every field is advisory.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationIdentity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wm_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_user_model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
}

/// Platform-independent window category.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    #[default]
    Normal,
    Dialog,
    Modal,
    Desktop,
    Dock,
    Splash,
}

/// Output origin in logical coordinates.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Positive rational display scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RationalScale {
    pub numerator: u32,
    pub denominator: u32,
}

/// Orthogonal display rotation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rotation {
    #[default]
    Normal,
    Rotate90,
    Rotate180,
    Rotate270,
}

/// Coordinate transform from desktop logical space to output-native space.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoordinateSpace {
    pub origin: Point,
    pub scale: RationalScale,
    /// Orthogonal rotation of the output. Omitted when the backend cannot read it: a missing
    /// rotation is unknown, never `normal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Rotation>,
}

impl Default for CoordinateSpace {
    fn default() -> Self {
        Self {
            origin: Point::default(),
            scale: RationalScale {
                numerator: 1,
                denominator: 1,
            },
            rotation: Some(Rotation::Normal),
        }
    }
}

/// A window as exposed to the custom layout script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct JsWindow {
    /// Identifier used as the assignment-map key. Tessera passes the decimal
    /// raw window identifier so [`crate::response::LayoutResponse`] can be
    /// mapped back to a protocol-neutral window; JavaScript treats it as
    /// opaque.
    pub id: String,
    /// Stable application identifiers when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_identity: Option<ApplicationIdentity>,
    /// Platform-independent window category when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_role: Option<WindowRole>,
    /// Coordinate transform for the window's frame when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate_space: Option<CoordinateSpace>,
    pub frame: Frame,
    pub is_focused: bool,
}

impl JsWindow {
    pub fn new(id: impl Into<String>, frame: Frame, is_focused: bool) -> Self {
        Self {
            id: id.into(),
            application_identity: None,
            window_role: None,
            coordinate_space: None,
            frame,
            is_focused,
        }
    }
}

/// The dimension a custom layout may leave unconstrained.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnconstrainedDimension {
    Horizontal,
    Vertical,
}

/// A window-lifecycle or focus change forwarded to `updateWithChange`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LayoutChange {
    Add { window_id: Option<String> },
    Remove { window_id: Option<String> },
    FocusChanged { window_id: Option<String> },
    SpaceChange,
    LayoutChange,
}

impl LayoutChange {
    /// Converts this change to the camelCase object passed to
    /// `updateWithChange(change, state)`: the wire form with the keys renamed
    /// to the documented JavaScript names.
    #[must_use]
    pub fn to_js_object(&self) -> Value {
        const JS_KEYS: [(&str, &str); 2] = [("kind", "type"), ("window_id", "windowID")];
        // A plain enum of optional strings always serializes to an object.
        let Ok(Value::Object(wire)) = serde_json::to_value(self) else {
            return Value::Null;
        };
        let mut object: serde_json::Map<String, Value> = wire
            .into_iter()
            .map(|(key, value)| {
                let js_key = JS_KEYS
                    .iter()
                    .find(|(wire_key, _)| *wire_key == key)
                    .map_or(key, |(_, js_key)| (*js_key).to_owned());
                (js_key, value)
            })
            .collect();
        // Keep `type` as a legacy alias for existing Tessera scripts.
        if let Some(kind) = object.get("type").cloned() {
            object.insert("change".to_owned(), kind);
        }
        Value::Object(object)
    }
}

/// The documented layout hook to invoke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LayoutOperation {
    /// Capture metadata without invoking geometry; resolve `extends` on the host.
    Describe,
    /// Call `getFrameAssignments` and read the layout's `initialState`.
    Evaluate,
    /// Call `updateWithChange(change, state)`.
    Change { change: LayoutChange },
    /// Call `commands.<name>.updateState(state[, focusedWindowID])`.
    Command {
        command: String,
        focused_window: Option<String>,
    },
}

/// A complete layout evaluation request.
///
/// Every `Option` field is still required on the wire: `null` is the only
/// spelling of "absent".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutRequest {
    /// Protocol envelope version; must equal [`crate::PROTOCOL_VERSION`].
    pub protocol_version: u16,
    pub operation: LayoutOperation,
    /// JavaScript source evaluated as a classic script (no modules). Required
    /// on every request; identical source reuses the live context, while a
    /// different source reloads the runtime.
    pub source: String,
    pub windows: Vec<JsWindow>,
    pub screen_frame: Frame,
    /// Layout state. Required on the wire; `null` means "no state supplied".
    #[serde(deserialize_with = "Option::deserialize")]
    pub state: Option<Value>,
    /// Frames from an extended built-in layout, when `extends` is used.
    #[serde(deserialize_with = "Option::deserialize")]
    pub extended_frames: Option<Vec<JsWindow>>,
    /// Wall-clock budget the worker must enforce while executing JavaScript.
    /// [`crate::PROTOCOL_VERSION`] callers normally let the service overwrite
    /// this with the deadline passed to `evaluate`.
    pub timeout_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request_json() -> Value {
        json!({
            "protocol_version": crate::PROTOCOL_VERSION,
            "operation": { "kind": "evaluate" },
            "source": "function layout() {}",
            "windows": [{
                "id": "1",
                "frame": { "x": 0, "y": 0, "width": 10, "height": 10 },
                "isFocused": false
            }],
            "screen_frame": { "x": 0, "y": 0, "width": 100, "height": 100 },
            "state": null,
            "extended_frames": null,
            "timeout_ms": 200
        })
    }

    #[test]
    fn accepts_the_documented_envelope() {
        let request: LayoutRequest = serde_json::from_value(request_json()).expect("valid request");
        assert_eq!(request.protocol_version, crate::PROTOCOL_VERSION);
        assert_eq!(request.operation, LayoutOperation::Evaluate);
        assert_eq!(request.windows[0].id, "1");
    }

    #[test]
    fn describe_uses_existing_request_envelope() {
        let mut value = request_json();
        value["operation"] = json!({"kind": "describe"});
        let request: LayoutRequest = serde_json::from_value(value.clone()).expect("describe");
        assert_eq!(request.operation, LayoutOperation::Describe);
        let encoded = serde_json::to_value(&request).expect("serializes");
        assert_eq!(
            serde_json::from_value::<LayoutRequest>(encoded).expect("round trip"),
            request
        );
    }
}
