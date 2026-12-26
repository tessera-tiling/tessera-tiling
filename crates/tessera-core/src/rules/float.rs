// SPDX-License-Identifier: GPL-3.0-or-later
//! The float decision: [`should_float`] and its variants in the precedence order the
//! module documentation lists, and where a floating window is placed.

use super::evaluator::{WindowPlacementClass, managed_verdict};
use super::kind::{UnmanagedReason, WindowKind, WindowTraits};
use super::pattern::{rule_decides, rule_names};
use super::{WindowRule, WindowRuleSet};
use crate::model::{ApplicationIdentity, WindowRole};
use crate::observed::Window;

/// Percentage-based initial placement rectangle for floating windows (`10..=100` size).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FloatPlacement {
    pub x_percent: u8,
    pub y_percent: u8,
    pub width_percent: u8,
    pub height_percent: u8,
}

impl FloatPlacement {
    /// Returns `true` when percentages are within `0..=100` and size is `10..=100`.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.width_percent >= 10
            && self.width_percent <= 100
            && self.height_percent >= 10
            && self.height_percent <= 100
            && self.x_percent <= 100
            && self.y_percent <= 100
    }

    /// Resolves this placement within `work_area`, clamping to keep the frame inside.
    #[must_use]
    pub fn resolve_in(&self, work_area: crate::geometry::Rect) -> Option<crate::geometry::Rect> {
        if !self.is_valid() {
            return None;
        }
        let width =
            ((u64::from(work_area.width()) * u64::from(self.width_percent)) / 100).max(1) as u32;
        let height =
            ((u64::from(work_area.height()) * u64::from(self.height_percent)) / 100).max(1) as u32;
        let max_dx = work_area.width().saturating_sub(width);
        let max_dy = work_area.height().saturating_sub(height);
        let dx = ((u64::from(work_area.width()) * u64::from(self.x_percent)) / 100)
            .min(u64::from(max_dx)) as u32;
        let dy = ((u64::from(work_area.height()) * u64::from(self.y_percent)) / 100)
            .min(u64::from(max_dy)) as u32;
        let x = work_area.x() + i32::try_from(dx).unwrap_or(0);
        let y = work_area.y() + i32::try_from(dy).unwrap_or(0);
        crate::geometry::Rect::new(x, y, width, height)
    }

    /// Computes a percentage-based [`FloatPlacement`] from `frame` relative to `work_area`.
    #[must_use]
    pub fn from_frame(
        frame: crate::geometry::Rect,
        work_area: crate::geometry::Rect,
    ) -> Option<Self> {
        let wa_w = u64::from(work_area.width());
        let wa_h = u64::from(work_area.height());
        if wa_w == 0 || wa_h == 0 {
            return None;
        }
        let dx = frame.x().saturating_sub(work_area.x()).max(0) as u64;
        let dy = frame.y().saturating_sub(work_area.y()).max(0) as u64;
        let x_percent = ((dx * 100 + wa_w / 2) / wa_w).min(100) as u8;
        let y_percent = ((dy * 100 + wa_h / 2) / wa_h).min(100) as u8;
        let width_percent =
            ((u64::from(frame.width()) * 100 + wa_w / 2) / wa_w).clamp(10, 100) as u8;
        let height_percent =
            ((u64::from(frame.height()) * 100 + wa_h / 2) / wa_h).clamp(10, 100) as u8;
        let placement = Self {
            x_percent,
            y_percent,
            width_percent,
            height_percent,
        };
        placement.is_valid().then_some(placement)
    }
}

/// Why a window floats (or why it tiles).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FloatReason {
    /// The configured list floats this window.
    ConfiguredFloating,
    /// A whitelist explicitly allows this window to tile.
    NotConfiguredFloating,
    /// Both client dimensions are below the small-window threshold.
    SmallWindow,
    Transient,
    Modal,
    FixedSize,
    Minimized,
    Fullscreen,
    /// Maximized on both axes: left alone until it leaves the state.
    Maximized,
    /// Nothing floats this window.
    #[default]
    NotFloating,
}

impl FloatReason {
    /// Whether the reason means "do not tile this window".
    pub const fn floats(self) -> bool {
        !matches!(self, Self::NotConfiguredFloating | Self::NotFloating)
    }
}

/// Decides whether `window` should float under `rules`.
///
/// See the module documentation for the fixed precedence order.
pub fn should_float(window: &Window, rules: &WindowRuleSet) -> FloatReason {
    should_float_with_title(window, rules, None)
}

/// Decides whether `window` with optional `title` should float under `rules`,
/// using `window.client_size()` for the small-window check.
pub fn should_float_with_title(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> FloatReason {
    should_float_with_title_and_size(window, rules, title, window.client_size())
}

/// Decides whether `window` with optional `title` and explicit `size` should
/// float under `rules`.
///
/// See the module documentation for the fixed precedence order.
pub fn should_float_with_title_and_size(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
    size: (u32, u32),
) -> FloatReason {
    let listed = matches_rules(window, rules, title);
    let configured_float = configured_float(listed, rules.floating_is_blacklist);

    if configured_float {
        return FloatReason::ConfiguredFloating;
    }
    if window.is_transient() {
        return FloatReason::Transient;
    }
    // The snapshot carries no window type, so the type check is vacuous here,
    // and a transient window already returned `FloatReason::Transient` above.
    match managed_verdict(
        WindowKind::Standard,
        WindowTraits {
            modal: window.observed.modal.is_known_true(),
            fixed_size: window.observed.fixed_size.is_known_true(),
            off_screen: false,
        },
    )
    .unmanaged_reason()
    {
        Some(UnmanagedReason::Modal) => return FloatReason::Modal,
        Some(UnmanagedReason::Transient) => return FloatReason::Transient,
        Some(UnmanagedReason::FixedSize) => return FloatReason::FixedSize,
        Some(UnmanagedReason::NonTileableType) | None => {}
    }
    if rules.float_small_windows
        && size.0 < rules.small_window_size
        && size.1 < rules.small_window_size
    {
        return FloatReason::SmallWindow;
    }
    if window.observed.minimized.is_known_true() {
        return FloatReason::Minimized;
    }
    if window.observed.fullscreen.is_known_true() {
        return FloatReason::Fullscreen;
    }
    if window.observed.maximized.is_known_true() {
        return FloatReason::Maximized;
    }
    if listed {
        // Reachable only in whitelist mode: the configuration names this
        // window as one that may tile.
        return FloatReason::NotConfiguredFloating;
    }

    FloatReason::NotFloating
}

/// The placement class of `window` with `rules` applied: floating when a window rule or the
/// small-window rule floats a window the class alone would tile, the class otherwise.
pub fn placement_class_under_rules(
    window: &Window,
    rules: &WindowRuleSet,
    title: Option<&str>,
) -> WindowPlacementClass {
    match window.placement_class() {
        WindowPlacementClass::Tiled if should_float_with_title(window, rules, title).floats() => {
            WindowPlacementClass::Floating
        }
        class => class,
    }
}

/// Whether any configured floating rule matches this window and title.
pub(super) fn matches_rules(window: &Window, rules: &WindowRuleSet, title: Option<&str>) -> bool {
    // A rule whose identifier names this window decides, title filter
    // included. A window whose title does not match a title-specific rule
    // therefore stays tiled. A rule for another role is skipped, but it still
    // names the window, so the same holds when no other rule admits the role.
    let role = window.window_role();
    let identity = window.application_identity();
    let names = snapshot_names(window);
    named_rule_verdict(&rules.floating_rules, &identity, &names, role, title).unwrap_or(false)
}

/// Returns the first matching [`WindowRule`] for `window` and optional `title`, if any.
pub fn matching_window_rule<'a>(
    window: &Window,
    rules: &'a WindowRuleSet,
    title: Option<&str>,
) -> Option<&'a WindowRule> {
    let role = window.window_role();
    let identity = window.application_identity();
    let names = snapshot_names(window);
    rules
        .floating_rules
        .iter()
        .filter(|rule| rule_names(rule, &identity, &names))
        .find(|rule| rule.admits(role))
        .filter(|rule| rule_decides(rule, &identity, &names, role, title))
}

/// The verdict of the rules that name the application, or `None` when no rule
/// does.
///
/// The first rule that admits `role` decides, title filter included. When
/// rules name the application but none admits the role, the verdict is
/// `false`.
pub(super) fn named_rule_verdict(
    rules: &[WindowRule],
    identity: &ApplicationIdentity,
    names: &[&str],
    role: WindowRole,
    title: Option<&str>,
) -> Option<bool> {
    let mut named = rules
        .iter()
        .filter(|rule| rule_names(rule, identity, names))
        .peekable();
    named.peek()?;
    Some(
        named
            .find(|rule| rule.admits(role))
            .is_some_and(|rule| rule_decides(rule, identity, names, role, title)),
    )
}

/// Whether a listed window floats: the list is a blacklist (listed floats) or
/// a whitelist (unlisted floats).
pub(super) const fn configured_float(listed: bool, blacklist: bool) -> bool {
    listed == blacklist
}

/// The strings a legacy rule `id` is compared with on the snapshot path: the
/// instance and the class as the backend reported it, whichever identity field
/// that class fills, then the further names of the application the backend
/// reports. The identity path has its reported class, or `wm_class` when
/// constructed without observation metadata.
pub(super) fn snapshot_names(window: &Window) -> Vec<&str> {
    [
        &*window.observed.identity.instance,
        &*window.observed.identity.class,
    ]
    .into_iter()
    .chain(window.observed.identity.app_names.iter().map(AsRef::as_ref))
    .collect()
}
