// SPDX-License-Identifier: GPL-3.0-or-later
//! Diagram and canvas constants, color blending and the diagram palettes.

use super::super::component::{GroupFrame, NodeKind, NodeState, TagTone};
use super::super::factory::ResolvedNode;
use super::*;

pub enum IcedButtonPaint {
    PermissionTrack(Color),
    Destructive,
    Accent,
    OnSelection,
    Plain,
    Secondary,
}

impl IcedButtonPaint {
    /// The ring leaves the edge of a filled button visible.
    pub const fn focus_outline(self) -> (f64, f64, Color) {
        crate::toolkit::focus_ring::painted_outline(matches!(
            self,
            Self::Accent | Self::Destructive
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GtkPillColor {
    Native(Color),
    Spec(ColorSpec),
    /// A spec in the named colours of the theme in force.
    Theme(ColorSpec),
    FailureInk,
    StrongMutedLight,
    Transparent,
}

pub struct GtkPillPaint {
    pub values: TagValues,
    pub monospace: bool,
    pub outline: GtkPillColor,
    pub fill: GtkPillColor,
    pub ink: GtkPillColor,
    pub explicit_ink_next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinTagSkin {
    Roles(Color, Color),
    AccentOutline,
    AccentTint,
    Failure,
    Badge(Level),
    ContrastWindow,
}

pub struct WinTagPaint {
    pub values: TagValues,
    pub skin: WinTagSkin,
    pub border_width: u32,
}

impl DrawnValues {
    pub const GTK_PILL_LOOKS: [Look; 7] = [
        Look::Tag(TagTone::Muted),
        Look::Tag(TagTone::Brand),
        Look::Tag(TagTone::Failure),
        Look::Here,
        Look::Effect,
        Look::Code,
        Look::Command,
    ];

    pub fn gtk_pill_paint(&self, look: Look, dark: bool) -> Option<GtkPillPaint> {
        use GtkPillColor::{FailureInk, Native, Spec, StrongMutedLight, Theme, Transparent};
        let scheme = if dark { &self.dark } else { &self.light };
        let accent = Spec(ColorSpec::role(Color::Accent));
        let sep = Native(Color::Separator);
        let text = Native(Color::Text);
        let (values, outline, fill, ink) = match look {
            Look::Tag(TagTone::Muted) => (
                self.areas.tag,
                sep,
                Transparent,
                if dark {
                    Native(Color::SecondaryText)
                } else {
                    StrongMutedLight
                },
            ),
            Look::Tag(TagTone::Brand) => (self.areas.tag, accent, Transparent, accent),
            Look::Tag(TagTone::Failure) => (
                self.areas.tag,
                Transparent,
                Theme(TagTone::FAILURE_FILL),
                FailureInk,
            ),
            Look::Here => (self.areas.here, accent, Transparent, accent),
            Look::Effect => (self.rules.effect, accent, Spec(scheme.accent_soft), accent),
            Look::Code => (self.rules.code, sep, Spec(scheme.field), text),
            Look::Command => (self.well.code, sep, Spec(scheme.field), text),
            _ => return None,
        };
        Some(GtkPillPaint {
            values,
            monospace: matches!(look, Look::Code | Look::Command),
            outline,
            fill,
            ink,
            explicit_ink_next: look == Look::Tag(TagTone::Muted),
        })
    }

    pub fn windows_tag_paint(&self, look: Look, high_contrast: bool) -> WinTagPaint {
        use WinTagSkin::*;
        let (values, skin) = match look {
            Look::Tag(TagTone::Muted) => (
                self.areas.tag,
                Roles(Color::Separator, Color::SecondaryText),
            ),
            Look::Tag(TagTone::Brand) => (self.areas.tag, AccentOutline),
            Look::Tag(TagTone::Failure) => (self.areas.tag, Failure),
            Look::NavBadge(level) => (self.nav_badge.pill, Badge(level)),
            Look::Effect => (self.areas.tag, AccentTint),
            _ => (self.areas.here, AccentOutline),
        };
        let (skin, border_width) = if high_contrast {
            (ContrastWindow, values.border_width.max(1))
        } else if matches!(skin, AccentTint | Badge(_) | Failure) {
            (skin, 0)
        } else {
            (skin, values.border_width)
        };
        WinTagPaint {
            values,
            skin,
            border_width,
        }
    }

    pub fn windows_outline_spec() -> ColorSpec {
        ColorSpec::role(Color::WindowBackground)
            .mixed(Color::Text, Color::Outline.emphasis_percent().unwrap_or(0))
    }

    pub const GTK_ERROR_LABEL_INK_SHARE: f64 = 0.2;
    pub const GTK_REJECTED_FIELD_INK_SHARE: f64 = 0.4;

    pub const fn status_banner_edge(on: bool) -> Color {
        if on { Color::Success } else { Color::Focus }
    }

    pub const fn plain_gtk_card_role(dark: bool) -> Color {
        if dark {
            Color::Card
        } else {
            Color::WindowBackground
        }
    }

    pub const fn gtk_plain_mark(level: Level, dark: bool) -> Option<(Color, bool)> {
        match level {
            Level::Warning => Some((Color::Warning, true)),
            Level::Success => Some((Color::Success, false)),
            Level::Failure => Some((Color::Danger, dark)),
            _ => None,
        }
    }

    pub const fn windows_monitor_fill(
        selected: bool,
        card: [u8; 3],
        accent: [u8; 3],
        separator: [u8; 3],
        contrast_window: Option<[u8; 3]>,
    ) -> [u8; 3] {
        match contrast_window {
            Some(window) => window,
            None if selected => blend(card, accent, 14),
            None => blend(card, separator, 22),
        }
    }

    pub fn fluent_control_accent(
        dark: bool,
        in_force: Option<[u8; 3]>,
        native_shades: impl FnOnce() -> Option<[[u8; 3]; 2]>,
        native_base: impl FnOnce() -> [u8; 3],
    ) -> [u8; 3] {
        in_force.unwrap_or_else(|| {
            let base = native_base();
            native_shades().map_or(base, |shades| shades[usize::from(dark)])
        })
    }

    pub const fn iced_accent_uptake(
        part: crate::accent::AccentPart,
    ) -> crate::accent::AccentUptake {
        use crate::accent::{AccentPart, AccentUptake};
        match part {
            AccentPart::Switch => AccentUptake::Tinted,
            _ => AccentUptake::SystemAccent,
        }
    }

    pub fn iced_button_paint(
        level_track: Option<(Color, bool)>,
        fill: Option<Color>,
        ink: Option<Color>,
        flat: bool,
    ) -> IcedButtonPaint {
        use IcedButtonPaint::*;
        if let Some((track, selected)) = level_track {
            return if selected {
                Accent
            } else {
                PermissionTrack(track)
            };
        }
        match (fill, ink, flat) {
            (Some(Color::Danger), _, _) => Destructive,
            (Some(Color::Accent), _, _) | (_, Some(Color::OnAccent), _) => Accent,
            (_, Some(Color::OnSelection), _) => OnSelection,
            (_, _, true) => Plain,
            _ => Secondary,
        }
    }

    pub const fn iced_navigation_paint(open: bool) -> Option<(Color, Color, f32)> {
        if open {
            Some((Color::Selection, Color::Text, 0.0))
        } else {
            None
        }
    }

    pub fn iced_backdrop(node: &ResolvedNode) -> Option<Color> {
        match node.look {
            Look::StatusLine => None,
            Look::AreaCard
            | Look::WindowRow
            | Look::Boxed
            | Look::RowList
            | Look::Carded
            | Look::Identity
            | Look::Detail
            | Look::Tester
            | Look::Reach
            | Look::CatalogCard
            | Look::CycleRow
            | Look::MonitorScope
            | Look::StatusBanner => Some(Color::Card),
            Look::Code | Look::Command | Look::Report | Look::ListFilter | Look::Verdict => {
                Some(Color::Field)
            }
            Look::Tag(_) | Look::Here | Look::Effect => Some(Color::Selection),
            _ if node.kind == NodeKind::Group && node.frame == GroupFrame::Framed => {
                Some(Color::Card)
            }
            _ => None,
        }
    }

    pub fn iced_on_accent(node: &ResolvedNode, parent: Option<Look>) -> bool {
        (node.kind == NodeKind::Button && node.prominent)
            || (node.kind == NodeKind::Chip
                && matches!(node.state, NodeState::Checked(true))
                && parent == Some(Look::Segmented))
    }

    pub const fn health_status_ink(level: Level) -> Color {
        match level {
            Level::Success => Color::Success,
            Level::Warning => Color::Warning,
            Level::Failure => Color::Danger,
            Level::Info => Color::SecondaryText,
        }
    }

    pub const fn verdict_mark(level: Level) -> Color {
        match level {
            Level::Success => Color::Success,
            _ => Color::Danger,
        }
    }
}

/// Width of the Mouse option diagram grid.
pub(crate) const DIAGRAM_WIDTH: i16 = 72;

/// Height of the Mouse option diagram grid.
pub(crate) const DIAGRAM_HEIGHT: i16 = 48;

/// Logical screen area of every layout preview and of the tray thumbnail: 160×100.
pub(crate) const PREVIEW_AREA: Rect = match Rect::new(0, 0, 160, 100) {
    Some(rect) => rect,
    None => unreachable!(),
};

/// Space between the canvas edge and the windows, in logical units.
pub(crate) const CANVAS_PADDING: f64 = 3.5;

/// Corner radius of the canvas, in logical units.
pub(crate) const CANVAS_RADIUS: f64 = 5.0;

/// One channel of `from` moved `percent` of the way toward `to`, rounded.
pub(super) const fn blend_channel(from: u8, to: u8, percent: u8) -> u8 {
    let from = from as u16;
    let to = to as u16;
    let percent = percent as u16;
    ((from * (100 - percent) + to * percent + 50) / 100) as u8
}

/// `first` moved `percent` of the way toward `second`, per channel, rounded: the const blend
/// behind the accent-soft window fills, so the palettes follow the theme roles.
pub(super) const fn blend(first: [u8; 3], second: [u8; 3], percent: u8) -> [u8; 3] {
    [
        blend_channel(first[0], second[0], percent),
        blend_channel(first[1], second[1], percent),
        blend_channel(first[2], second[2], percent),
    ]
}

/// A role's sRGB as a preview color.
pub(super) const fn role_color(srgb: [u8; 3]) -> PreviewColor {
    PreviewColor(srgb[0], srgb[1], srgb[2])
}

/// Share of the window background in the fill of a window that is not the accent one.
pub(super) const WINDOW_TINT_BACKGROUND: u8 = 80;

/// Preview colors for dark themes, derived from the theme roles: the `Accent` fills the window
/// the layout puts first, the accent softened toward `WindowBackground` fills the others, both
/// outlined in the accent; the dots on the main window are the readable `OnAccent`.
pub(crate) const PALETTE_DARK: PreviewPalette = PreviewPalette {
    canvas: role_color(Color::WindowBackground.srgb(true)),
    ink: role_color(Color::Text.srgb(true)),
    canvas_stroke: role_color(Color::Separator.srgb(true)),
    window: WindowColors {
        fill: role_color(blend(
            Color::Accent.srgb(true),
            Color::WindowBackground.srgb(true),
            WINDOW_TINT_BACKGROUND,
        )),
        stroke: role_color(Color::Accent.srgb(true)),
        dots: role_color(Color::Accent.srgb(true)),
    },
    accent: WindowColors {
        fill: role_color(Color::Accent.srgb(true)),
        stroke: role_color(Color::Accent.srgb(true)),
        dots: role_color(Color::OnAccent.srgb(true)),
    },
};

/// Preview colors for light themes, derived from the theme roles, as above.
pub(crate) const PALETTE_LIGHT: PreviewPalette = PreviewPalette {
    canvas: role_color(Color::WindowBackground.srgb(false)),
    ink: role_color(Color::Text.srgb(false)),
    canvas_stroke: role_color(Color::Separator.srgb(false)),
    window: WindowColors {
        fill: role_color(blend(
            Color::Accent.srgb(false),
            Color::WindowBackground.srgb(false),
            WINDOW_TINT_BACKGROUND,
        )),
        stroke: role_color(Color::Accent.srgb(false)),
        dots: role_color(Color::Accent.srgb(false)),
    },
    accent: WindowColors {
        fill: role_color(Color::Accent.srgb(false)),
        stroke: role_color(Color::Accent.srgb(false)),
        dots: role_color(Color::OnAccent.srgb(false)),
    },
};
