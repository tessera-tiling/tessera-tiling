// SPDX-License-Identifier: Elastic-2.0
//! What a custom layout is evaluated against, the request that carries it,
//! and the native layouts a script may extend.

use tessera_core::geometry::{
    CoordinateSpace as CoreCoordinateSpace, Rect, Rotation as CoreRotation,
};
use tessera_core::geometry::{FrameError, rounded_coordinate, rounded_dimension};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest as CoreLayoutRequest, WindowId, WindowTile,
    compute_layout_with_margins,
};
use tessera_core::{OutputId, Session};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{
    ApplicationIdentity as WireApplicationIdentity, CoordinateSpace as WireCoordinateSpace, Frame,
    JsWindow, LayoutOperation, LayoutRequest, Point as WirePoint,
    RationalScale as WireRationalScale, Rotation as WireRotation, WindowRole as WireWindowRole,
};
use tessera_worker::geometry::screen_rect;

use tessera_app::{AppError, message_ids};

use super::CUSTOM_LAYOUT_DEADLINE;
use super::failure::*;
use tessera_app::ActiveCustomLayout;

/// Windows and screen frame an output's custom layout is evaluated against.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutInputs {
    pub windows: Vec<JsWindow>,
    pub screen: Frame,
    /// Native layout options used to resolve a custom layout's `extends`.
    pub native_options: LayoutOptions,
}

/// Converts a window frame with the worker's rounding rules: a fractional edge
/// rounds to the nearest pixel, and a value that cannot be rounded is refused.
fn window_rect(frame: &Frame) -> Result<Rect, WindowFrameError> {
    Rect::new(
        rounded_coordinate(frame.x, "window x").map_err(WindowFrameError::Unrounded)?,
        rounded_coordinate(frame.y, "window y").map_err(WindowFrameError::Unrounded)?,
        rounded_dimension(frame.width, "window width").map_err(WindowFrameError::Unrounded)?,
        rounded_dimension(frame.height, "window height").map_err(WindowFrameError::Unrounded)?,
    )
    .ok_or(WindowFrameError::Empty)
}

/// Why a window frame is not a rectangle.
#[derive(Debug, thiserror::Error)]
enum WindowFrameError {
    /// The worker refused a coordinate; its text is the diagnostic.
    #[error("{0}")]
    Unrounded(FrameError),
    /// The rounded frame has no area.
    #[error("window frame is empty")]
    Empty,
}

impl From<WindowFrameError> for CustomLayoutFailure {
    fn from(error: WindowFrameError) -> Self {
        let code = CustomLayoutErrorCode::InvalidGeometry;
        match error {
            WindowFrameError::Unrounded(error) => Self::raw(code, error.to_string()),
            WindowFrameError::Empty => {
                Self::worded(code, "error-layout-window-frame-empty", vec![])
            }
        }
    }
}

fn to_frame(rect: Rect) -> Frame {
    Frame::new(
        f64::from(rect.x()),
        f64::from(rect.y()),
        f64::from(rect.width()),
        f64::from(rect.height()),
    )
}

fn to_wire_coordinate_space(space: CoreCoordinateSpace) -> WireCoordinateSpace {
    // An unknown rotation stays unknown on the wire (`None`): the origin and scale are real data
    // and still reach the script, and a guessed `Normal` never does.
    let rotation = space.rotation().map(|rotation| match rotation {
        CoreRotation::Normal => WireRotation::Normal,
        CoreRotation::Rotate90 => WireRotation::Rotate90,
        CoreRotation::Rotate180 => WireRotation::Rotate180,
        CoreRotation::Rotate270 => WireRotation::Rotate270,
    });
    WireCoordinateSpace {
        origin: WirePoint {
            x: space.origin().x,
            y: space.origin().y,
        },
        scale: WireRationalScale {
            numerator: space.scale().numerator(),
            denominator: space.scale().denominator(),
        },
        rotation,
    }
}

/// Collects the tiled windows of `output` (decimal raw ids, tiling order,
/// honouring the window cap) and its padded work area.
pub fn layout_inputs(state: &Session, output: OutputId) -> Result<LayoutInputs, AppError> {
    let area = state.output_work_area(output).ok_or_else(|| {
        AppError::with_detail(
            message_ids::COMMAND_UNKNOWN_OUTPUT,
            output.raw().to_string(),
        )
    })?;
    let options = state.effective(Some(output)).options;
    let screen = area.inset(options.margins).unwrap_or(area);
    // The native path minimizes this set, so the script must not place it.
    let minimized = tessera_core::windows_to_minimize_for_output(state, output);

    let wire_space = state
        .output_coordinate_space(output)
        .map(to_wire_coordinate_space);
    let tiled = state
        .tiled_window_ids(output)
        .into_iter()
        .filter_map(|id| state.window(id));
    let windows =
        tessera_core::layout::layout_windows(tiled, &minimized, state.active_window(), area)
            .into_iter()
            .map(|placed| {
                let window = placed.window;
                let identity = window.application_identity();
                let role = window.window_role();
                JsWindow {
                    application_identity: Some(wire_identity(&identity)),
                    window_role: Some(match role {
                        tessera_core::WindowRole::Normal => WireWindowRole::Normal,
                        tessera_core::WindowRole::Dialog => WireWindowRole::Dialog,
                        tessera_core::WindowRole::Modal => WireWindowRole::Modal,
                        tessera_core::WindowRole::Desktop => WireWindowRole::Desktop,
                        tessera_core::WindowRole::Dock => WireWindowRole::Dock,
                        tessera_core::WindowRole::Splash => WireWindowRole::Splash,
                    }),
                    coordinate_space: wire_space,
                    id: window.id().raw().to_string(),
                    frame: to_frame(placed.frame),
                    is_focused: placed.is_focused,
                }
            })
            .collect();

    Ok(LayoutInputs {
        windows,
        screen: to_frame(screen),
        // `screen` is already inset above, so avoid applying outer margins twice.
        native_options: LayoutOptions {
            margins: Default::default(),
            ..options
        },
    })
}

pub(super) fn request(
    layout: &ActiveCustomLayout,
    operation: LayoutOperation,
    inputs: &LayoutInputs,
    extended_frames: Option<Vec<JsWindow>>,
) -> LayoutRequest {
    LayoutRequest {
        protocol_version: PROTOCOL_VERSION,
        operation,
        source: layout.source.clone(),
        windows: inputs.windows.clone(),
        screen_frame: inputs.screen,
        state: layout.state.clone(),
        extended_frames,
        timeout_ms: u64::try_from(CUSTOM_LAYOUT_DEADLINE.as_millis()).unwrap_or(u64::MAX),
    }
}

/// The spelled-out layout names scripts used before layouts had keys. The table
/// is frozen: a layout added later has a key only, and a retired layout's name
/// reads as the layout that replaced it.
const LEGACY_NAMES: &[(&str, LayoutId)] = &[
    ("Tall", LayoutId::Tall),
    ("TallRight", LayoutId::TallRight),
    ("Wide", LayoutId::Wide),
    ("TwoPane", LayoutId::TwoPane),
    ("TwoPaneRight", LayoutId::TwoPaneRight),
    ("ThreeColumnLeft", LayoutId::ThreeColumnLeft),
    ("MiddleWide", LayoutId::MiddleWide),
    ("ThreeColumnRight", LayoutId::ThreeColumnRight),
    ("FourColumnLeft", LayoutId::FourColumnLeft),
    ("FourColumnRight", LayoutId::FourColumnRight),
    ("Fullscreen", LayoutId::Maximized),
    ("Column", LayoutId::Column),
    ("Row", LayoutId::Row),
    ("Floating", LayoutId::Floating),
    ("WidescreenTall", LayoutId::WidescreenTall),
    ("WidescreenTallRight", LayoutId::WidescreenTallRight),
    ("Bsp", LayoutId::Bsp),
    ("Grid", LayoutId::Grid),
];

/// Resolves a native layout extension to the layout it names.
///
/// The canonical spelling is the layout key the user writes in the YAML and
/// sees in the tray, so the core's key table is the source of truth: every key
/// of [`LayoutId`] resolves, including the ones whose key is not the spelled-out
/// variant name (`3column-left`, `widescreen-tall`).
///
/// The spelled-out variant name stays accepted as a second option, so the
/// scripts that name a layout that way keep working. An extension that names
/// no layout resolves to nothing and is refused by the caller; it never falls
/// back to a native layout.
pub fn resolve_extension(extension: &str) -> Option<LayoutId> {
    // The canonical key, spelled with the separators the YAML uses. An
    // underscore is accepted for the hyphen, because the two are the same
    // word in a layout key.
    let canonical = extension.replace('_', "-");
    LayoutId::from_key(&canonical)
        .or_else(|| {
            // The key lookup is case-sensitive; the comparison is not.
            LayoutId::ALL
                .into_iter()
                .find(|layout| layout.key().eq_ignore_ascii_case(&canonical))
        })
        .or_else(|| {
            LEGACY_NAMES
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(extension))
                .map(|&(_, layout)| layout)
        })
}

pub fn native_frames(
    extension: &str,
    inputs: &LayoutInputs,
) -> Result<Vec<JsWindow>, CustomLayoutFailure> {
    let layout = resolve_extension(extension).ok_or_else(|| {
        CustomLayoutFailure::worded(
            CustomLayoutErrorCode::UnsupportedOperation,
            "error-layout-unknown-extension",
            vec![("extension", extension.to_owned())],
        )
    })?;
    let tiles = inputs
        .windows
        .iter()
        .map(|window| {
            let raw = window.id.parse::<u64>().map(WindowId::new).map_err(|_| {
                CustomLayoutFailure::worded(
                    CustomLayoutErrorCode::InvalidRequest,
                    "error-layout-invalid-window-id",
                    vec![("id", window.id.clone())],
                )
            })?;
            window_rect(&window.frame).map_err(CustomLayoutFailure::from)?;
            Ok(WindowTile { window: raw })
        })
        .collect::<Result<Vec<_>, CustomLayoutFailure>>()?;
    let area = screen_rect(&inputs.screen).map_err(|detail| {
        CustomLayoutFailure::raw(CustomLayoutErrorCode::InvalidGeometry, detail.to_string())
    })?;
    let placements = compute_layout_with_margins(CoreLayoutRequest {
        global_visible_window_count: inputs.windows.len(),
        ..CoreLayoutRequest::new(layout, area, &tiles, &inputs.native_options)
    })
    .map_err(|error| {
        CustomLayoutFailure::raw(CustomLayoutErrorCode::InvalidGeometry, error.to_string())
    })?;
    Ok(placements
        .into_iter()
        .map(|placement| {
            let id = placement.window.raw().to_string();
            let window = inputs.windows.iter().find(|window| window.id == id);
            JsWindow {
                application_identity: window.and_then(|window| window.application_identity.clone()),
                window_role: window.and_then(|window| window.window_role),
                coordinate_space: window.and_then(|window| window.coordinate_space),
                id,
                frame: to_frame(placement.frame),
                is_focused: window.is_some_and(|window| window.is_focused),
            }
        })
        .collect())
}

/// Core identity -> wire identity; the `match` makes a new field a compile error.
fn wire_identity(identity: &tessera_core::model::ApplicationIdentity) -> WireApplicationIdentity {
    use tessera_core::model::IdentityField;
    let mut wire = WireApplicationIdentity::default();
    for &field in IdentityField::ALL {
        let slot = match field {
            IdentityField::WmClass => &mut wire.wm_class,
            IdentityField::BundleId => &mut wire.bundle_id,
            IdentityField::ProcessName => &mut wire.process_name,
            IdentityField::AppUserModelId => &mut wire.app_user_model_id,
            IdentityField::AppId => &mut wire.app_id,
            IdentityField::Any => continue,
        };
        *slot = identity.get_field(field).map(str::to_owned);
    }
    wire
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::geometry::RationalScale;

    #[test]
    fn unknown_rotation_still_sends_the_coordinate_space_without_a_guessed_rotation() {
        // The shape the Windows adapter reports: origin and scale known, rotation unknown.
        let area = Rect::new(-1920, 0, 2880, 1800).unwrap();
        let scale = RationalScale::new(3, 2).unwrap();
        let space = CoreCoordinateSpace::from_output_with_rotation(area, scale, None);

        let wire = to_wire_coordinate_space(space);
        assert_eq!((wire.origin.x, wire.origin.y), (-1920, 0));
        assert_eq!((wire.scale.numerator, wire.scale.denominator), (3, 2));
        assert_eq!(wire.rotation, None);
        let json = serde_json::to_value(wire).expect("serializes");
        assert!(json.get("rotation").is_none(), "{json}");
    }

    #[test]
    fn known_rotation_keeps_the_scale_on_the_wire() {
        let area = Rect::new(0, 0, 2880, 1800).unwrap();
        let scale = RationalScale::new(3, 2).unwrap();
        let space = CoreCoordinateSpace::from_output_with_rotation(
            area,
            scale,
            Some(CoreRotation::Rotate90),
        );

        let wire = to_wire_coordinate_space(space);
        assert_eq!(wire.scale.numerator, 3);
        assert_eq!(wire.scale.denominator, 2);
        assert_eq!(wire.rotation, Some(WireRotation::Rotate90));
    }

    /// The context of a failure carries a catalog id, not prose: whoever shows it words it in
    /// the language it speaks, whatever the language of the thread that built the failure.
    #[test]
    fn a_worded_diagnostic_is_rendered_in_the_language_of_the_caller() {
        crate::i18n::register();
        let inputs = LayoutInputs {
            windows: Vec::new(),
            screen: Frame::new(0.0, 0.0, 1000.0, 600.0),
            native_options: LayoutOptions::default(),
        };
        let failure = native_frames("no-such-layout", &inputs).expect_err("unknown extension");
        assert!(failure.diagnostic.is_empty(), "{failure:?}");

        let context = |locale: &str| {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("extension", "no-such-layout");
            tessera_i18n::Localizer::with_locale(locale)
                .text_with("error-layout-unknown-extension", &args)
        };
        assert_ne!(context("pt-BR"), context("en"));
        for locale in ["pt-BR", "en"] {
            let text = failure.render(&tessera_i18n::Localizer::with_locale(locale));
            assert!(text.contains(&context(locale)), "{locale}: {text}");
        }
    }
}
