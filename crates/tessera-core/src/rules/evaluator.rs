// SPDX-License-Identifier: GPL-3.0-or-later
//! The window evaluator: the one place that turns observed window knowledge into verdicts.
//!
//! Three projections read the same facts, so the session inventory, focus guard, layout and
//! adapters cannot drift apart:
//!
//! - **Inventory** ([`ManageabilityFacts::eligibility`]): which top-level windows a backend lists.
//!   An adapter maps what its platform says of a window (EWMH state and type atoms, a
//!   `skipTaskbar` flag, `Meta.WindowType`, an AX subrole, `WS_EX_*` styles) into neutral facts;
//!   a window that is not [`Eligibility::Manageable`] stays out of the snapshot, and its
//!   [`IneligibleReason`] is what a diagnostic shows.
//! - **Managed and focus** ([`managed_verdict`]): whether the tiler manages a listed window and
//!   whether the focus guard keeps it.
//! - **Placement** ([`placement_verdict`]): whether an observed window is authorized to hold a
//!   tiled frame, and the reason when it is not.

use super::kind::{
    ManagedVerdict, UnmanagedReason, WindowKind, WindowTraits, WindowType, WindowVerdict,
    effective_window_kind,
};
#[cfg(doc)]
use super::should_float;
use crate::observed::{Observed, Unobserved, Window, WindowMembership};

/// What is known of a window's title.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TitleKnowledge {
    /// The title is empty.
    #[default]
    Absent,
    /// The title is not empty.
    Present,
    /// The window did not answer in time: neither yes nor no, so the question is
    /// asked again later.
    Unknown,
}

/// Why a window is not one the tiler manages.
///
/// A machine-readable cause, not user-facing text: a presentation must localize it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum IneligibleReason {
    /// The window belongs to a process that outranks Tessera (a privilege boundary).
    OutranksCaller,
    /// The window is the desktop itself.
    Desktop,
    /// The window is not on screen.
    NotVisible,
    /// The shell or the app hid the window (another virtual desktop).
    HiddenByShell,
    /// The window never takes focus (on-screen keyboards, overlays).
    NeverFocuses,
    /// A palette or helper: no taskbar button, and it did not ask for one.
    Helper,
    /// A dialog or popup of another window, and it did not ask for a listing.
    Owned,
    /// The window's type is one that keeps its own geometry (dock, splash, menu, ...).
    NonTileableType,
    /// The window is transient for another one.
    Transient,
    /// The window has no title.
    NoTitle,
}

impl IneligibleReason {
    /// Stable identifier for logs and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OutranksCaller => "outranks_caller",
            Self::Desktop => "desktop",
            Self::NotVisible => "not_visible",
            Self::HiddenByShell => "hidden_by_shell",
            Self::NeverFocuses => "never_focuses",
            Self::Helper => "helper",
            Self::Owned => "owned",
            Self::NonTileableType => "non_tileable_type",
            Self::Transient => "transient",
            Self::NoTitle => "no_title",
        }
    }
}

/// Whether a window is one the tiler manages, as far as the answers so far say.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Eligibility {
    Manageable,
    /// The window is left out, for this reason.
    Ineligible(IneligibleReason),
    /// Everything else qualifies; only the title is [`TitleKnowledge::Unknown`].
    Undecided,
}

impl Eligibility {
    /// The reason a window is left out; `None` when it is manageable or still undecided.
    #[must_use]
    pub const fn reason(self) -> Option<IneligibleReason> {
        match self {
            Self::Ineligible(reason) => Some(reason),
            Self::Manageable | Self::Undecided => None,
        }
    }
}

/// What a platform says about one top-level window, in neutral names.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ManageabilityFacts {
    /// The window is on screen.
    pub visible: bool,
    /// The shell or the app hid the window (another virtual desktop).
    pub hidden_by_shell: bool,
    /// A palette or helper: no taskbar button by default.
    pub helper: bool,
    /// The window asks for a taskbar button whatever else it is.
    pub requests_listing: bool,
    /// The window never takes focus (on-screen keyboards, overlays).
    pub never_focuses: bool,
    /// The window is a dialog or popup of another window.
    pub owned: bool,
    /// The window is the desktop itself.
    pub desktop: bool,
    /// Whether the title is empty, or could not be read yet.
    pub title: TitleKnowledge,
    /// The window's type in the platform's vocabulary, mapped to the neutral one; `None` when
    /// the platform names none.
    pub window_type: Option<WindowType>,
    /// The window is transient for another window.
    pub transient: bool,
    /// The window belongs to a process that outranks the caller. Privilege boundaries are a
    /// contract rule; adapters supply only the observed fact.
    pub outranks_caller: bool,
}

impl ManageabilityFacts {
    /// The verdict: [`Eligibility::Undecided`] only when nothing else rules the window out and
    /// the title is unknown, so the caller asks again later instead of dropping the window.
    #[must_use]
    pub const fn eligibility(self) -> Eligibility {
        if let Some(reason) = self.exclusion() {
            return Eligibility::Ineligible(reason);
        }
        match self.title {
            TitleKnowledge::Absent => Eligibility::Ineligible(IneligibleReason::NoTitle),
            TitleKnowledge::Present => Eligibility::Manageable,
            TitleKnowledge::Unknown => Eligibility::Undecided,
        }
    }

    /// Whether the shell hid a window the tiler would manage but for the hiding: one that sits
    /// on another virtual desktop. An app can hide its own window the same way; the caller then
    /// names the window's own desktop.
    #[must_use]
    pub const fn is_on_other_desktop(self) -> bool {
        self.hidden_by_shell
            && matches!(
                Self {
                    hidden_by_shell: false,
                    ..self
                }
                .eligibility(),
                Eligibility::Manageable
            )
    }

    /// The first rule that rules the window out whatever its title says.
    const fn exclusion(&self) -> Option<IneligibleReason> {
        if self.outranks_caller {
            return Some(IneligibleReason::OutranksCaller);
        }
        if self.desktop {
            return Some(IneligibleReason::Desktop);
        }
        if !self.visible {
            return Some(IneligibleReason::NotVisible);
        }
        if self.hidden_by_shell {
            return Some(IneligibleReason::HiddenByShell);
        }
        if self.never_focuses {
            return Some(IneligibleReason::NeverFocuses);
        }
        if !self.requests_listing {
            if self.helper {
                return Some(IneligibleReason::Helper);
            }
            if self.owned {
                return Some(IneligibleReason::Owned);
            }
        }
        if let Some(window_type) = self.window_type
            && !window_type.is_tileable()
        {
            return Some(IneligibleReason::NonTileableType);
        }
        if self.transient {
            return Some(IneligibleReason::Transient);
        }
        None
    }
}

/// The one verdict of a window: whether the tiler manages it, and whether it floats.
///
/// One place decides, so the session inventory, the debug inspection and the adapters cannot
/// drift apart: an adapter maps its own vocabulary to a [`WindowKind`] and to the traits it
/// read, and reads the verdict from here.
///
/// The window is judged by [`effective_window_kind`] of its kind, off screen included. Fixed
/// precedence: a system surface, then a modal or child window (a transient one), then a fixed
/// size. Modal precedes fixed size, the same order [`should_float`] reports them in. A window
/// floats when nothing tiles it: a child of another window, a modal, a fixed-size one, a system
/// surface, and one that is off screen. Being managed is distinct from being a pointer-focus
/// candidate: a modal window is unmanaged, but a backend may still keep it observed because the
/// modal captures input; that is a backend concern, not modelled here.
pub const fn managed_verdict(kind: WindowKind, traits: WindowTraits) -> ManagedVerdict {
    let kind = effective_window_kind(kind, traits.off_screen);
    let window = if kind.is_system_surface() {
        WindowVerdict::Unmanaged(UnmanagedReason::NonTileableType)
    } else if traits.modal {
        WindowVerdict::Unmanaged(UnmanagedReason::Modal)
    } else if kind.is_child() {
        WindowVerdict::Unmanaged(UnmanagedReason::Transient)
    } else if traits.fixed_size {
        WindowVerdict::Unmanaged(UnmanagedReason::FixedSize)
    } else {
        WindowVerdict::Managed
    };
    ManagedVerdict {
        window,
        floating: window.unmanaged_reason().is_some() || traits.off_screen,
    }
}

/// Why a window holds no tiled frame. The order of the variants is the precedence
/// [`placement_verdict`] reports them in.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum UntiledReason {
    /// The window belongs to this process; own windows are never managed.
    OwnProcess,
    Minimized,
    /// Whether the window is minimized was not observed; an unknown never authorizes a frame.
    MinimizedUnknown,
    /// The window is on another Space of its platform.
    OffSpace,
    /// Whether the window is on another Space was not observed.
    OffSpaceUnknown,
    Fullscreen,
    /// Whether the window is fullscreen was not observed.
    FullscreenUnknown,
    Maximized,
    /// The window is on every workspace: visible everywhere, it takes no slot. Its user
    /// floating state is left as it was.
    Sticky,
    /// The user, a rule or overflow handling floats the window. A window state the platform
    /// imposes (minimized, another Space, fullscreen, maximized) outranks it.
    Floating,
    /// The window is transient for another window, with or without a known parent identity.
    Transient,
    Modal,
    FixedSize,
}

/// The placement projection of one window.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PlacementVerdict {
    /// The window may hold a tiled frame.
    Tiled,
    /// The window holds no tiled frame, for this reason.
    Untiled(UntiledReason),
}

impl PlacementVerdict {
    pub const fn is_tiled(self) -> bool {
        matches!(self, Self::Tiled)
    }

    /// The reason the window holds no tiled frame; `None` when it tiles.
    pub const fn untiled_reason(self) -> Option<UntiledReason> {
        match self {
            Self::Tiled => None,
            Self::Untiled(reason) => Some(reason),
        }
    }

    /// The tiling state this verdict puts the window in.
    pub const fn class(self) -> WindowPlacementClass {
        use UntiledReason::*;
        match self {
            Self::Tiled => WindowPlacementClass::Tiled,
            Self::Untiled(reason) => match reason {
                OwnProcess | Sticky | Transient | Modal | FixedSize => {
                    WindowPlacementClass::Excluded
                }
                Floating => WindowPlacementClass::Floating,
                Minimized => WindowPlacementClass::Minimized,
                OffSpace => WindowPlacementClass::OtherSpace,
                Fullscreen => WindowPlacementClass::Fullscreen,
                Maximized => WindowPlacementClass::Maximized,
                MinimizedUnknown | OffSpaceUnknown | FullscreenUnknown => {
                    WindowPlacementClass::Undetermined
                }
            },
        }
    }
}

/// The one tiling state of a window that every consumer reads, so no two of them can
/// classify the same window differently. [`UntiledReason`] keeps the finer reason for
/// diagnostics.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowPlacementClass {
    /// The window may hold a tiled frame.
    Tiled,
    /// The user, a rule or overflow handling floats the window.
    Floating,
    Fullscreen,
    Maximized,
    Minimized,
    /// The window is on another Space or virtual desktop of its platform.
    OtherSpace,
    /// The window is never tiled: an own-process, sticky, transient, modal or fixed-size
    /// window.
    Excluded,
    /// A state that decides tiling was not read; the window is left where it is.
    Undetermined,
}

/// Which of a window's states keeps it out of tiling, on what was observed.
///
/// `minimized` and `membership` are passed in so the session can supply its effective
/// values (a pending intent wins over the observed one). A fact the platform reported as
/// true keeps the window out with its own reason. A fact that was not observed is judged by
/// what a wrong guess costs: an unread minimized, off-Space or fullscreen state never
/// authorizes a frame (tiling a hidden or fullscreen window moves it), while an unknown
/// maximized, modal, parent, fixed-size or own-process state is neutral (an ordinary window
/// keeps its tile). A state
/// the platform cannot report at all is neutral too: it never becomes known, so failing
/// closed on it would keep every window of that platform out of tiling.
pub fn placement_verdict(
    window: &Window,
    minimized: Observed<bool>,
    membership: &WindowMembership,
) -> PlacementVerdict {
    use UntiledReason::*;
    let observed = &window.observed;
    let reason = if observed.own_process.is_known_true() {
        OwnProcess
    } else if let Some(reason) = fail_closed(minimized, Minimized, MinimizedUnknown) {
        reason
    } else if let Some(reason) = fail_closed(observed.off_space, OffSpace, OffSpaceUnknown) {
        reason
    } else if let Some(reason) = fail_closed(observed.fullscreen, Fullscreen, FullscreenUnknown) {
        reason
    } else if observed.maximized.is_known_true() {
        Maximized
    } else if membership.is_sticky() {
        Sticky
    } else if window.is_floating() {
        Floating
    } else if observed.parent.is_transient() {
        Transient
    } else if observed.modal.is_known_true() {
        Modal
    } else if observed.fixed_size.is_known_true() {
        FixedSize
    } else {
        return PlacementVerdict::Tiled;
    };
    PlacementVerdict::Untiled(reason)
}

const fn fail_closed(
    fact: Observed<bool>,
    known: UntiledReason,
    unknown: UntiledReason,
) -> Option<UntiledReason> {
    match fact {
        Observed::Known(true) => Some(known),
        Observed::Known(false) | Observed::Unknown(Unobserved::Unsupported) => None,
        Observed::Unknown(Unobserved::Unread) => Some(unknown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed() -> ManageabilityFacts {
        ManageabilityFacts {
            visible: true,
            title: TitleKnowledge::Present,
            ..ManageabilityFacts::default()
        }
    }

    #[test]
    fn each_rule_names_its_reason() {
        use IneligibleReason::*;
        let table = [
            (
                "outranks",
                ManageabilityFacts {
                    outranks_caller: true,
                    ..listed()
                },
                OutranksCaller,
            ),
            (
                "desktop",
                ManageabilityFacts {
                    desktop: true,
                    ..listed()
                },
                Desktop,
            ),
            (
                "invisible",
                ManageabilityFacts {
                    visible: false,
                    ..listed()
                },
                NotVisible,
            ),
            (
                "cloaked",
                ManageabilityFacts {
                    hidden_by_shell: true,
                    ..listed()
                },
                HiddenByShell,
            ),
            (
                "no focus",
                ManageabilityFacts {
                    never_focuses: true,
                    ..listed()
                },
                NeverFocuses,
            ),
            (
                "helper",
                ManageabilityFacts {
                    helper: true,
                    ..listed()
                },
                Helper,
            ),
            (
                "owned",
                ManageabilityFacts {
                    owned: true,
                    ..listed()
                },
                Owned,
            ),
            (
                "dock",
                ManageabilityFacts {
                    window_type: Some(WindowType::Dock),
                    ..listed()
                },
                NonTileableType,
            ),
            (
                "transient",
                ManageabilityFacts {
                    transient: true,
                    ..listed()
                },
                Transient,
            ),
            (
                "untitled",
                ManageabilityFacts {
                    title: TitleKnowledge::Absent,
                    ..listed()
                },
                NoTitle,
            ),
        ];
        for (name, facts, reason) in table {
            assert_eq!(
                facts.eligibility(),
                Eligibility::Ineligible(reason),
                "{name}"
            );
            assert_eq!(facts.eligibility().reason(), Some(reason), "{name}");
        }
    }

    #[test]
    fn an_unreported_or_ordinary_type_does_not_exclude() {
        for window_type in [None, Some(WindowType::Normal), Some(WindowType::Unknown)] {
            let facts = ManageabilityFacts {
                window_type,
                ..listed()
            };
            assert_eq!(
                facts.eligibility(),
                Eligibility::Manageable,
                "{window_type:?}"
            );
        }
    }

    #[test]
    fn a_listing_request_rescues_a_helper_but_not_a_non_tileable_type() {
        let helper = ManageabilityFacts {
            helper: true,
            requests_listing: true,
            ..listed()
        };
        assert_eq!(helper.eligibility(), Eligibility::Manageable);
        let splash = ManageabilityFacts {
            window_type: Some(WindowType::Splash),
            requests_listing: true,
            ..listed()
        };
        assert_eq!(
            splash.eligibility(),
            Eligibility::Ineligible(IneligibleReason::NonTileableType)
        );
    }
}
