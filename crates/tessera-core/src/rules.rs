// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating rules.
//!
//! # Precedence
//!
//! [`should_float`] (the path that sees the window) and
//! [`WindowRuleSet::should_float_identity`] (the path that sees only its
//! identity) answer in this fixed order, and the first match wins:
//!
//! 1. **Configured floating list.** With [`WindowRuleSet::floating_is_blacklist`]
//!    a matching window floats ([`FloatReason::ConfiguredFloating`]); with a
//!    whitelist (`false`) every *unmatched* window floats. The blacklist mode
//!    (`floating_is_blacklist = true`) is the default. A whitelist match
//!    means "the configuration explicitly allows this window to tile", so it
//!    continues through the remaining checks and ends as
//!    [`FloatReason::NotConfiguredFloating`] when nothing else applies.
//! 2. **Transient** ([`FloatReason::Transient`]).
//! 3. **Modal** ([`FloatReason::Modal`]).
//! 4. **Fixed size** ([`FloatReason::FixedSize`]).
//! 5. **Small window** ([`FloatReason::SmallWindow`]) when
//!    [`WindowRuleSet::float_small_windows`] is set and both client dimensions
//!    are *strictly* below [`WindowRuleSet::small_window_size`], using
//!    `width < threshold && height < threshold`.
//! 6. **Minimized**, then **fullscreen**, then **maximized**: these keep a window out of tiling but
//!    are reported with their own reason. A window on another Space (`off_space`) is
//!    neither: it is away from this desktop, not a float verdict, so the rules judge
//!    it as they judge it on screen and its floating mark is the same when it returns.
//! 7. [`FloatReason::NotFloating`]: the window tiles.
//!
//! # Sticky windows
//!
//! A **sticky** window is deliberately *not* a float reason of these rules: the
//! placement projection keeps it out itself ([`placement_verdict`], [`UntiledReason::Sticky`]).
//! It stays visible on every workspace but holds no tiling slot, so it never
//! shifts the tiles of any layout. Platforms without a sticky concept report an
//! all-spaces window in the first space the system lists: it is not sticky there,
//! so it tiles in that space like any other window.
//! Pinned windows follow the rule documented for this crate.
//!
//! # Application identity adaptation
//!
//! Application rules match the application identifier the backend reports, in the
//! neutral identity fields of [`IdentityField`](crate::model::IdentityField), with
//! `*` wildcards and optional per-window-title refinements. A selector names the
//! field it reads; a selector that names no field reads every field the identity
//! carries.
//!
//! The legacy `id` of a rule is a glob over the application class as the backend
//! reported it: a pattern matches when it matches that class name, with `*`
//! matching any run of characters, compared case-insensitively because the casing
//! of an application class is application-defined.
//!
//! Window-title refinements are supported via
//! [`WindowRule`]: each rule specifies an application identifier pattern and an
//! optional list of window title regular expressions. Window title matching is
//! unanchored and case-sensitive. When `window_titles` is empty, the
//! entire application floats. When `window_titles` contains patterns, only
//! windows matching at least one pattern float. Windows without a title match
//! whole-application rules, but not title-specific rules.
//!
//! [`WindowRuleSet::window_minimum_width`] and
//! [`WindowRuleSet::window_minimum_height`] describe the frame floor that frame
//! assignment enforces; enforcing them belongs there,
//! not to the float decision, so they are carried here unchanged.

use std::sync::Arc;

use crate::model::{ApplicationIdentity, RuleSelector, WindowRole};
use crate::window_limit::SMALL_WINDOW_SIZE_DEFAULT;
mod destination;
mod evaluator;
mod float;
mod kind;
mod pattern;
mod workspace;
pub use destination::{DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor};
pub use evaluator::{
    Eligibility, IneligibleReason, ManageabilityFacts, PlacementVerdict, TitleKnowledge,
    UntiledReason, WindowPlacementClass, managed_verdict, placement_verdict,
};
pub use float::{
    FloatPlacement, FloatReason, matching_window_rule, placement_class_under_rules, should_float,
    should_float_with_title, should_float_with_title_and_size,
};
use float::{configured_float, named_rule_verdict};
pub use kind::{
    AppWindowVerdict, ManagedVerdict, PickCandidate, UnmanagedReason, WindowKind, WindowTraits,
    WindowType, WindowVerdict, declared_parent, effective_window_kind, is_app_window,
    is_desktop_part, never_decorated, pick_candidate_eligible, transient_parent,
    window_kind_for_types,
};
use pattern::rule_decides;
pub use pattern::{
    exact_title_pattern, literal_class_pattern, literal_title_pattern, literal_title_text,
};
pub use workspace::{
    WorkspaceRule, workspace_destination_for, workspace_ref_for, workspace_rule_for,
};

/// Returns whether a known application id exactly matches the expected id.
#[must_use]
pub fn application_id_matches(actual: Option<&str>, expected: &str) -> bool {
    actual == Some(expected)
}

/// One floating rule specifying an application identifier pattern and optional
/// window title patterns.
///
/// An application rule can
/// specify a list of window titles that float; an empty title list means the
/// entire application floats.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WindowRule {
    /// The application class pattern, supporting `*` wildcards.
    ///
    /// An `id` together with a `selector` names the application in two ways:
    /// such a rule is ambiguous and is rejected (see
    /// [`WindowRule::is_ambiguous`]).
    pub id: String,
    /// Window title regular expressions that float. If empty, the entire application floats.
    pub window_titles: Vec<String>,
    pub selector: Option<RuleSelector>,
    pub role: Option<WindowRole>,
    /// Whether the rule applies to newly observed windows. A disabled rule is
    /// kept (it round-trips and shows in the preferences) but names no window.
    pub enabled: bool,
    /// Open matching tiled windows directly in the main pane.
    pub open_in_main: bool,
    /// Pin matching windows across all workspaces.
    pub sticky: bool,
    /// Open matching windows in real OS fullscreen (refused when the backend
    /// reports no fullscreen capability, never silently maximized).
    pub open_fullscreen: bool,
    /// Optional initial floating geometry in work-area percentages.
    pub float_placement: Option<FloatPlacement>,
}

impl WindowRule {
    /// Creates a rule matching the entire application identified by `id`.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            window_titles: Vec::new(),
            selector: None,
            role: None,
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }
    }

    /// Creates a rule matching specific window titles of the application identified by `id`.
    pub fn with_titles<I, S>(id: impl Into<String>, titles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            id: id.into(),
            window_titles: titles.into_iter().map(Into::into).collect(),
            selector: None,
            role: None,
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }
    }

    /// Whether this rule names the application in two ways at once: an `id`
    /// together with a `selector`.
    ///
    /// Such a rule is ambiguous and is rejected: it names no application and
    /// decides nothing, so the rules after it decide.
    pub const fn is_ambiguous(&self) -> bool {
        !self.id.is_empty() && self.selector.is_some()
    }

    pub fn with_selector(selector: RuleSelector) -> Self {
        Self {
            id: String::new(),
            window_titles: Vec::new(),
            selector: Some(selector),
            role: None,
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }
    }

    pub fn with_role(mut self, role: WindowRole) -> Self {
        self.role = Some(role);
        self
    }

    /// Sets whether matching tiled windows open in the main pane.
    pub const fn with_open_in_main(mut self, open_in_main: bool) -> Self {
        self.open_in_main = open_in_main;
        self
    }

    /// Sets whether matching windows are pinned across all workspaces.
    pub const fn with_sticky(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    /// Sets whether matching windows open in real OS fullscreen.
    pub const fn with_open_fullscreen(mut self, open_fullscreen: bool) -> Self {
        self.open_fullscreen = open_fullscreen;
        self
    }

    /// Sets the initial floating placement percentages for matching windows.
    pub const fn with_float_placement(mut self, placement: Option<FloatPlacement>) -> Self {
        self.float_placement = placement;
        self
    }

    /// Sets whether the rule applies; a disabled rule matches no window.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_title_patterns<I, S>(mut self, titles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.window_titles
            .extend(titles.into_iter().map(Into::into));
        self
    }

    /// Whether this rule speaks about windows of `role`: a rule with no role
    /// speaks about every window of its application.
    fn admits(&self, role: WindowRole) -> bool {
        self.role.is_none_or(|expected| expected == role)
    }

    pub fn matches(
        &self,
        identity: &ApplicationIdentity,
        role: WindowRole,
        title: Option<&str>,
    ) -> bool {
        rule_decides(
            self,
            identity,
            identity
                .reported_class
                .as_deref()
                .or(identity.wm_class.as_deref())
                .as_slice(),
            role,
            title,
        )
    }
}

impl WindowRuleSet {
    pub fn matches_identity(
        &self,
        identity: &ApplicationIdentity,
        role: WindowRole,
        title: Option<&str>,
    ) -> bool {
        // The same authority as the snapshot path: the rule that names this
        // application decides, and its title filter is part of that decision.
        // A rule for another role is skipped, but it still names the
        // application.
        let class = identity
            .reported_class
            .as_deref()
            .or(identity.wm_class.as_deref());
        if let Some(verdict) = named_rule_verdict(
            &self.floating_rules,
            identity,
            class.as_slice(),
            role,
            title,
        ) {
            return verdict;
        }

        false
    }

    /// The float verdict of one window, from its identity alone.
    ///
    /// The order is the one [`should_float`] reports: the configured list
    /// first, then the role verdicts, then the whitelist's "may tile". A rule
    /// that names the application therefore reaches the windows of the role it
    /// names.
    pub fn should_float_identity(
        &self,
        identity: &ApplicationIdentity,
        role: WindowRole,
        title: Option<&str>,
    ) -> FloatReason {
        if role.is_system_surface() {
            return FloatReason::ConfiguredFloating;
        }

        let listed = self.matches_identity(identity, role, title);
        let configured_float = configured_float(listed, self.floating_is_blacklist);

        if configured_float {
            return FloatReason::ConfiguredFloating;
        }

        if matches!(role, WindowRole::Dialog) {
            return FloatReason::Transient;
        }
        if matches!(role, WindowRole::Modal) {
            return FloatReason::Modal;
        }

        if listed {
            return FloatReason::NotConfiguredFloating;
        }

        FloatReason::NotFloating
    }
}

impl From<String> for WindowRule {
    fn from(id: String) -> Self {
        Self::new(id)
    }
}

impl From<&str> for WindowRule {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

/// The floating-related settings keyed as in the configuration file.
///
/// Defaults: the application's own classes float, blacklist,
/// small-window floating on at 500 points, and no minimum window size.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WindowRuleSet {
    /// Configured application and window title floating rules.
    pub floating_rules: Vec<WindowRule>,
    /// Rules assigning newly observed windows to workspaces.
    pub workspace_rules: Vec<WorkspaceRule>,
    /// `floating-is-blacklist`.
    pub floating_is_blacklist: bool,
    /// `float-small-windows`.
    pub float_small_windows: bool,
    /// `small-window-size`.
    pub small_window_size: u32,
    /// `window-minimum-width`.
    pub window_minimum_width: u32,
    /// `window-minimum-height`.
    pub window_minimum_height: u32,
}

/// Window classes the application always floats: its own windows (the
/// preferences window) and the preferences preview tool.
///
/// The preferences window lists them and the user can edit or remove them
/// like any other rule.
pub const APP_FLOATING_CLASSES: [&str; 3] = [
    "tessera",
    "app.tesseratiling.Tessera",
    "preferences_preview",
];

impl WindowRuleSet {
    /// Adds each [`APP_FLOATING_CLASSES`] entry that the list does not name yet.
    pub fn add_app_floating_classes(&mut self) {
        for id in APP_FLOATING_CLASSES {
            if !self.floating_rules.iter().any(|rule| rule.id == id) {
                self.floating_rules.push(WindowRule::new(id));
            }
        }
    }

    /// The rules with their glob patterns lowercased, ready to match.
    ///
    /// A glob pattern matches case-insensitively, so the comparison lowercases
    /// it on every window. Normalizing the rules lowercases the patterns once,
    /// and the comparison then matches them without copying them again.
    pub fn normalize(&self) -> Arc<WindowRuleSet> {
        Arc::new(self.lowercased())
    }

    /// The rules with every glob pattern lowercased.
    ///
    /// Only the glob patterns are lowercased: the title patterns are regular
    /// expressions and the identity selectors are matched case-sensitively.
    fn lowercased(&self) -> WindowRuleSet {
        WindowRuleSet {
            floating_rules: self
                .floating_rules
                .iter()
                .map(|rule| WindowRule {
                    id: rule.id.to_ascii_lowercase(),
                    window_titles: rule.window_titles.clone(),
                    selector: rule.selector.clone(),
                    role: rule.role,
                    enabled: rule.enabled,
                    open_in_main: rule.open_in_main,
                    sticky: rule.sticky,
                    open_fullscreen: rule.open_fullscreen,
                    float_placement: rule.float_placement,
                })
                .collect(),
            workspace_rules: self
                .workspace_rules
                .iter()
                .map(|rule| WorkspaceRule {
                    id: rule.id.to_ascii_lowercase(),
                    window_titles: rule.window_titles.clone(),
                    destination: rule.destination.clone(),
                    scope: rule.scope,
                    enabled: rule.enabled,
                })
                .collect(),
            floating_is_blacklist: self.floating_is_blacklist,
            float_small_windows: self.float_small_windows,
            small_window_size: self.small_window_size,
            window_minimum_width: self.window_minimum_width,
            window_minimum_height: self.window_minimum_height,
        }
    }
}

impl Default for WindowRuleSet {
    fn default() -> Self {
        Self {
            floating_rules: APP_FLOATING_CLASSES
                .iter()
                .map(|id| WindowRule::new(*id))
                .collect(),
            workspace_rules: Vec::new(),
            floating_is_blacklist: true,
            float_small_windows: true,
            small_window_size: SMALL_WINDOW_SIZE_DEFAULT,
            window_minimum_width: 0,
            window_minimum_height: 0,
        }
    }
}
