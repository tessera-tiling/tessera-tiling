// SPDX-License-Identifier: GPL-3.0-or-later
//! Preferences placement and refitting, over dimensions supplied by the window peer.

use tessera_core::geometry::{Point, Rect};

use super::PreferencesWindowPolicy;
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Frame, Size};
use crate::toolkit::names::{Color, Measure};

/// The roles a title bar paints its minimize, maximize and close buttons with, where the system
/// leaves their colours to the application.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaptionButtonRoles {
    pub ink: Color,
    /// The ink while the window is not active.
    pub inactive_ink: Color,
    /// The ground of a hovered or pressed button.
    pub active_fill: Color,
}

impl PreferencesWindowPolicy {
    /// The caption buttons follow the scheme of the window, not the one of the system.
    pub const CAPTION_BUTTONS: CaptionButtonRoles = CaptionButtonRoles {
        ink: Color::Text,
        inactive_ink: Color::SecondaryText,
        active_fill: Color::Hover,
    };

    pub const GTK_CLOSE_ONLY: &str = ":close";

    pub fn plain_title_includes_brand(design: crate::Design) -> bool {
        design == crate::Design::Xfce
    }

    pub fn plain_title(
        design: crate::Design,
        localizer: &tessera_i18n::Localizer,
        section: &str,
    ) -> String {
        if Self::plain_title_includes_brand(design) {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("page", section);
            localizer.text_with("ui-preferences-window-title", &args)
        } else {
            section.to_owned()
        }
    }

    pub fn plain_toolbar_below_title(design: crate::Design) -> bool {
        design == crate::Design::Xfce
    }

    pub fn window_manager_draws_title(manager: &str) -> bool {
        manager == "Xfwm4"
    }

    pub const fn show_organization_status(compact: bool, large_text: bool) -> bool {
        !compact && !large_text
    }

    pub const fn show_sidebar_search(compact: bool) -> bool {
        !compact
    }

    pub const fn allowed_organization_warning(
        missing: bool,
        warning: Option<tessera_i18n::Message>,
    ) -> Option<tessera_i18n::Message> {
        if missing { None } else { warning }
    }

    pub fn tiling_reason(
        pause: Option<tessera_i18n::Message>,
        integration: Option<tessera_i18n::Message>,
    ) -> Option<tessera_i18n::Message> {
        pause.or(integration)
    }

    pub const fn titled_window_keeps_activation(
        titled: bool,
        visible: bool,
        minimized: bool,
        showing: bool,
        closing: bool,
    ) -> bool {
        titled && (visible || minimized || showing) && !closing
    }

    pub const fn windows_brand(compact: bool) -> Option<(f64, f64)> {
        if compact { None } else { Some((14.0, 12.0)) }
    }

    pub const WORK_AREA_POLL_SECONDS: u32 = 1;
    const REFIT_TOLERANCE: f64 = 0.5;

    /// Prefer the owner's monitor, then monitor zero, then leave the requested size unbounded.
    pub fn dialog_work_area(owner: Option<Size>, first: impl FnOnce() -> Option<Size>) -> Size {
        owner.or_else(first).unwrap_or(Size {
            width: u32::MAX,
            height: u32::MAX,
        })
    }

    /// Intersect with the work area only for the monitor that holds the requested frame's centre.
    pub fn clip_to_monitor(
        area: Rect,
        monitor: Rect,
        work: impl FnOnce() -> Option<Rect>,
    ) -> Option<Rect> {
        let centre = Point::new(
            area.x()
                .saturating_add(i32::try_from(area.width() / 2).ok()?),
            area.y()
                .saturating_add(i32::try_from(area.height() / 2).ok()?),
        );
        if !monitor.contains_point(centre) {
            return None;
        }
        area.intersection(work()?)
    }

    pub const fn retry_work_area(mapped: bool, clipped: bool) -> bool {
        mapped && clipped
    }

    pub fn dialog_open_size(resized: Option<u32>, parent_height: u32) -> Size {
        Size {
            width: resized.unwrap_or_else(|| {
                DesignValues::metric(Measure::FormDialogWidth).expect("form width")
            }),
            height: DesignValues::metric(Measure::FormDialogMinHeight)
                .expect("form height")
                .min(parent_height),
        }
    }

    /// Raise the footer to an independent scroll boundary without outgrowing the owner.
    pub fn dialog_height(
        root: &NodeId,
        footer: &NodeId,
        frames: &[Frame],
        gap: u32,
        least: u32,
        most: u32,
    ) -> u32 {
        let mut form = 0;
        let mut footer_y = None;
        for frame in frames {
            if frame.id == *footer {
                footer_y = Some(frame.rect.y);
            } else if frame.id != *root && !frame.id.is_under(footer) {
                form = form.max(frame.rect.y + frame.rect.height);
            }
        }
        footer_y.map_or(least, |y| {
            (least + (form + gap).saturating_sub(y)).min(most)
        })
    }

    /// Only a controller question uses the width reported by the dialog window.
    pub fn dialog_width(resized: Option<u32>, controller_question: bool) -> Option<u32> {
        resized.filter(|_| controller_question)
    }

    pub fn track_dialog_width(shown: bool, previous: Option<u32>, width: u32) -> bool {
        shown && width > 0 && previous != Some(width)
    }

    /// When the parent frame is unknown the peer places the dialog at screen centre.
    pub fn dialog_origin(
        parent: Option<((f32, f32), (f32, f32))>,
        size: (f32, f32),
    ) -> Option<(f32, f32)> {
        let ((x, y), (width, height)) = parent?;
        Some((x + (width - size.0) / 2.0, y + (height - size.1) / 2.0))
    }

    pub fn overflows(content: f64, shown: f64) -> bool {
        content > shown + Self::REFIT_TOLERANCE
    }

    pub fn dialog_fit_height(content: f64, shown: f64, column: f64, below: f64) -> f64 {
        if Self::overflows(content, shown) {
            content
        } else {
            column + below
        }
    }

    pub fn needs_refit(previous: f64, current: f64) -> bool {
        (current - previous).abs() >= Self::REFIT_TOLERANCE
    }

    /// How far the span moves to stand within the room. Its start wins when it is longer.
    pub fn inward(span: (i32, i32), room: (i32, i32)) -> i32 {
        (room.1 - span.1).min(0).max(room.0 - span.0)
    }

    /// The length of a window within the room: its own, or that of the room when it is longer.
    pub fn within(length: i32, room: i32) -> i32 {
        length.min(room)
    }
}

/// The requested content height survives the peer reporting a clipped height as its default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FittedHeight {
    height: i32,
    chrome: i32,
    cut: Option<i32>,
}

impl FittedHeight {
    pub const fn is_clipped(self) -> bool {
        self.cut.is_some()
    }

    /// The unclipped content height, if this native default still reports the last cut.
    pub fn remembered_height(self, default: i32) -> Option<i32> {
        (self.cut == Some(default)).then_some(self.height)
    }

    pub fn follow_height(&mut self, default: i32, chrome: i32, room: i32) -> i32 {
        let before = std::mem::replace(&mut self.chrome, chrome);
        if default <= 0 {
            return default;
        }
        let cut = self.cut == Some(default) || (default == room && self.height + before > default);
        if !cut {
            self.height = default - before;
            self.cut = None;
            return self.height + chrome;
        }
        let asked = self.height + chrome;
        self.cut = (asked > room).then_some(room);
        asked.min(room)
    }
}

#[cfg(test)]
mod tests {
    use super::{FittedHeight, PreferencesWindowPolicy as Fit};

    #[test]
    fn a_height_cut_by_the_work_area_comes_back_when_the_area_grows() {
        let mut held = FittedHeight::default();
        assert_eq!(held.follow_height(780, 0, 1000), 780);
        assert_eq!(held.follow_height(700, 0, 700), 700, "GTK cut the default");
        assert_eq!(held.follow_height(700, 0, 740), 740, "part of the way");
        assert_eq!(held.follow_height(740, 0, 1000), 780, "the asked height");
    }

    #[test]
    fn a_height_the_reader_chose_is_the_new_ask() {
        let mut held = FittedHeight::default();
        held.follow_height(780, 0, 700);
        held.follow_height(700, 0, 700);
        assert_eq!(held.follow_height(600, 0, 700), 600, "dragged while cut");
        assert_eq!(held.follow_height(600, 0, 1000), 600);
    }

    #[test]
    fn the_height_carries_the_chrome_that_settles_later() {
        let mut held = FittedHeight::default();
        assert_eq!(held.follow_height(780, 0, i32::MAX), 780);
        assert_eq!(held.follow_height(780, 20, 1000), 800);
        assert_eq!(held.follow_height(700, 20, 700), 700, "GTK cut the default");
        assert_eq!(held.follow_height(700, 20, 1000), 800);
    }

    #[test]
    fn a_window_past_an_edge_moves_just_inside_the_room() {
        for (span, moved) in [
            ((49, 1317), -49),
            ((0, 1268), 0),
            ((100, 900), 0),
            ((-20, 900), 20),
            ((49, 1400), -49),
        ] {
            assert_eq!(Fit::inward(span, (0, 1268)), moved, "{span:?}");
        }
    }

    #[test]
    fn chrome_keeps_compact_controls_and_permission_warnings_distinct() {
        use tessera_i18n::ids::{ERROR_CONFIG_PAUSED, UI_CONFIG_PAUSED, UI_HEADER_TILING_OFF};
        assert!(Fit::show_organization_status(false, false));
        assert!(!Fit::show_organization_status(true, false));
        assert!(!Fit::show_organization_status(false, true));
        assert!(Fit::show_sidebar_search(false));
        assert!(!Fit::show_sidebar_search(true));
        assert_eq!(
            Fit::allowed_organization_warning(true, Some(UI_CONFIG_PAUSED)),
            None
        );
        assert_eq!(
            Fit::allowed_organization_warning(false, Some(UI_CONFIG_PAUSED)),
            Some(UI_CONFIG_PAUSED)
        );
        assert_eq!(
            Fit::tiling_reason(Some(ERROR_CONFIG_PAUSED), Some(UI_HEADER_TILING_OFF)),
            Some(ERROR_CONFIG_PAUSED)
        );
        assert_eq!(
            Fit::tiling_reason(None, Some(UI_HEADER_TILING_OFF)),
            Some(UI_HEADER_TILING_OFF)
        );
    }

    #[test]
    fn the_dock_follows_titled_windows_until_they_close() {
        assert!(!Fit::titled_window_keeps_activation(
            false, true, true, true, false
        ));
        assert!(!Fit::titled_window_keeps_activation(
            true, true, true, true, true
        ));
        assert!(!Fit::titled_window_keeps_activation(
            true, false, false, false, false
        ));
        assert!(Fit::titled_window_keeps_activation(
            true, true, false, false, false
        ));
        assert!(Fit::titled_window_keeps_activation(
            true, false, true, false, false
        ));
        assert!(Fit::titled_window_keeps_activation(
            true, false, false, true, false
        ));
    }
}
