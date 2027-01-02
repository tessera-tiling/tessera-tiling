use super::*;

/// Material used behind a window's content.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WindowBackdrop {
    #[default]
    None,
    Mica,
    MicaAlt,
    Acrylic,
    /// None: the desktop shows through what the content leaves clear. The window has no frame.
    Clear,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WindowTheme {
    #[default]
    System,
    Light,
    Dark,
}

/// Active light or dark color scheme for a window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

/// Current window client size in device-independent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowSize {
    pub width: f64,
    pub height: f64,
}

/// Restored outer-window bounds in physical screen pixels and the maximized state.
///
/// Negative positions are valid on a multi-monitor desktop. These are not client-area DIPs.
/// Applications own persistence; Reactor converts to and from Win32 workspace coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowPlacement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
}

impl WindowPlacement {
    fn validate(self) {
        assert!(
            self.width > 0
                && self.height > 0
                && self.x.checked_add(self.width).is_some()
                && self.y.checked_add(self.height).is_some(),
            "window placement must have positive extents and representable bounds"
        );
    }
}

/// Optional window client-size limits in device-independent pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowConstraints {
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    pub max_width: Option<f64>,
    pub max_height: Option<f64>,
}

impl WindowConstraints {
    fn validate(self) {
        for value in [
            self.min_width,
            self.min_height,
            self.max_width,
            self.max_height,
        ]
        .into_iter()
        .flatten()
        {
            assert!(
                value.is_finite() && value > 0.0,
                "window constraints must be finite and positive"
            );
        }
        assert!(
            self.min_width
                .zip(self.max_width)
                .is_none_or(|(min, max)| min <= max)
                && self
                    .min_height
                    .zip(self.max_height)
                    .is_none_or(|(min, max)| min <= max),
            "window minimum constraints must not exceed maximum constraints"
        );
    }
}

/// Colours of the caption buttons the system draws over an extended title bar. A contrast theme
/// replaces them with its own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaptionButtonColors {
    pub ink: Color,
    /// The ink while the window is not active.
    pub inactive_ink: Color,
    /// The ground of a hovered or pressed button.
    pub active_fill: Color,
}

/// Window appearance, presentation, client sizing, and initial placement declared by a component.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowVisuals {
    pub(crate) backdrop: WindowBackdrop,
    pub(crate) client_size: Option<(f64, f64)>,
    pub(crate) constraints: Option<WindowConstraints>,
    pub(crate) icon: Option<Rc<str>>,
    pub(crate) theme: WindowTheme,
    pub(crate) caption_buttons: Option<CaptionButtonColors>,
    pub(crate) initial_position: Option<ScreenPoint>,
    pub(crate) initial_placement: Option<WindowPlacement>,
    pub(crate) always_on_top: bool,
    pub(crate) minimizable: Option<bool>,
    pub(crate) overlay: Option<(i32, i32, i32, i32)>,
}

impl WindowVisuals {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn backdrop(mut self, backdrop: WindowBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    /// Keeps the window above non-topmost windows. Disabled by default.
    pub fn always_on_top(mut self, value: bool) -> Self {
        self.always_on_top = value;
        self
    }

    /// Makes the window a borderless, click-through overlay at this screen rectangle (device
    /// pixels: left, top, width, height) that is shown without taking the focus and stays above
    /// other windows. A plain window by default.
    pub fn overlay(mut self, left: i32, top: i32, width: i32, height: i32) -> Self {
        self.overlay = Some((left, top, width, height));
        self
    }

    /// Enables or disables window minimization. Enabled by default.
    pub fn minimizable(mut self, value: bool) -> Self {
        self.minimizable = Some(value);
        self
    }

    /// Sets the native client-area size in DIPs, including any custom title bar.
    pub fn client_size(mut self, width: f64, height: f64) -> Self {
        validate_window_size(width, height);
        self.client_size = Some((width, height));
        self
    }

    /// Sets the initial outer-window top-left position in physical screen pixels.
    ///
    /// Read only from the initial component declaration. Later changes do not move the window.
    /// Client sizing remains in DIPs. A full `initial_placement` takes precedence.
    pub fn initial_position(mut self, position: ScreenPoint) -> Self {
        self.initial_position = Some(position);
        self
    }

    /// Restores outer bounds and maximized state before the window first becomes visible.
    ///
    /// Read only from the initial component declaration. This overrides initial position and
    /// client size, but subsequent explicit changes to `client_size` still resize the window.
    /// Load saved placement before opening the window, not from a later asynchronous update.
    /// Windows adjusts fully off-screen bounds to an available monitor. Size constraints still
    /// apply. Width and height must be positive, with representable right and bottom coordinates.
    pub fn initial_placement(mut self, placement: WindowPlacement) -> Self {
        placement.validate();
        self.initial_placement = Some(placement);
        self
    }

    pub fn icon(mut self, path: impl Into<Rc<str>>) -> Self {
        let path = path.into();
        assert!(!path.is_empty(), "window icon path must not be empty");
        self.icon = Some(path);
        self
    }

    pub fn constraints(mut self, constraints: WindowConstraints) -> Self {
        constraints.validate();
        self.constraints = Some(constraints);
        self
    }

    pub fn theme(mut self, theme: WindowTheme) -> Self {
        self.theme = theme;
        self
    }

    /// Colours the caption buttons of an extended title bar. The system's colours by default.
    pub fn caption_buttons(mut self, colors: CaptionButtonColors) -> Self {
        self.caption_buttons = Some(colors);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowPolicy {
    pub(crate) title: Option<String>,
    pub(crate) theme: WindowTheme,
    pub(crate) client_size: Option<(f64, f64)>,
    pub(crate) minimum_client_size: Option<(f64, f64)>,
}

impl WindowPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn theme(mut self, theme: WindowTheme) -> Self {
        self.theme = theme;
        self
    }

    /// Sets the native client-area size in DIPs, including any custom title bar.
    pub fn client_size(mut self, width: f64, height: f64) -> Self {
        validate_window_size(width, height);
        self.client_size = Some((width, height));
        self
    }

    pub fn minimum_client_size(mut self, width: f64, height: f64) -> Self {
        validate_window_size(width, height);
        self.minimum_client_size = Some((width, height));
        self
    }
}

fn validate_window_size(width: f64, height: f64) {
    assert!(
        width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0,
        "window size must be finite and positive"
    );
}
