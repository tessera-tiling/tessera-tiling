// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcuts facet: chords, bindings and their collisions.

use std::fmt;

use crate::registry::BackendError;

mod form;
mod plan;
mod query;
mod registration;

pub use form::{LayoutKey, ShortcutForm, entry_is_unchanged, latin_keys};
pub use plan::{
    GrabPlan, IndexedCollision, PlannedEntry, PlannedGrab, PlannedRegistration, ProtocolKeymap,
    plan_grabs, plan_shortcut_registration,
};
pub use query::{
    ShortcutQueryRequest, ShortcutQueryResult, ShortcutQueryState, shortcut_query_deadline,
};
pub use registration::{
    GNOME_MEDIA_KEY_PREFIX, GNOME_OTHER_NON_TEXT_KEYSYMS, GNOME_SHORTCUT_SCRIPT,
    GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyRegistrar,
    HotkeyReleaseEvidence, HotkeyRepeatPolicy, HotkeyUnregisterOutcome, account_hotkey_reply,
    command_outcome_unknown, hotkey_registration_outcome, hotkey_repeat_policy,
    lock_mask_grab_verdict, normalize_reserved_shortcuts, register_hotkeys, replace_hotkeys,
    unregister_hotkeys,
};

/// Keyboard modifiers, spelled the way the configuration spells them.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Modifiers {
    pub control: bool,
    /// `option`.
    pub alt: bool,
    pub shift: bool,
    /// `command`; the super modifier.
    pub super_key: bool,
}

impl Modifiers {
    pub const NONE: Self = Self {
        control: false,
        alt: false,
        shift: false,
        super_key: false,
    };

    pub const fn is_empty(self) -> bool {
        !(self.control || self.alt || self.shift || self.super_key)
    }

    /// The key would capture ordinary typing without a guarding modifier.
    pub const fn refuses_text_key(self, types_text: bool) -> bool {
        types_text && !self.guards_text_key()
    }

    /// Control, Alt or Super: the modifiers that keep a text key from capturing typing.
    pub const fn guards_text_key(self) -> bool {
        self.control || self.alt || self.super_key
    }

    /// Stable spelling used by configuration and diagnostics.
    pub fn as_str(self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.control {
            parts.push("ctrl");
        }
        if self.alt {
            parts.push("alt");
        }
        if self.shift {
            parts.push("shift");
        }
        if self.super_key {
            parts.push("super");
        }
        parts.join("+")
    }
}

/// A key plus its modifiers, independent of any keymap.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct KeyChord {
    /// Key name, either a canonical key name (`j`, `space`, `Return`, `F4`) or
    /// the configuration's neutral spelling (`enter`, `left`, `esc`, `,`).
    ///
    /// The session passes the configured key through unchanged; the backend
    /// adapter owns the translation to its protocol key, so no caller
    /// canonicalises it beforehand.
    pub key: String,
    pub modifiers: Modifiers,
}

impl fmt::Display for KeyChord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let modifiers = self.modifiers.as_str();
        if modifiers.is_empty() {
            formatter.write_str(&self.key)
        } else {
            write!(formatter, "{modifiers}+{}", self.key)
        }
    }
}

/// A command a shortcut triggers.
///
/// The action vocabulary lives in `tessera-core`, next to the table the
/// commands and the default chords come from. The backend re-exports it so the
/// adapter names the same actions the core dispatches, and so no crate below
/// this one can declare a second list of ids.
pub use tessera_core::actions::ShortcutAction;

/// One configured shortcut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyBinding {
    pub chord: KeyChord,
    pub action: ShortcutAction,
}

/// Level of shortcut conflict detection provided by a backend adapter.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ConflictDetection {
    /// The adapter cannot detect conflicts before attempting to bind/grab
    /// (e.g., event tap without exclusive registration).
    #[default]
    None,
    /// The adapter detects conflicts only when registration/grabbing fails,
    /// but cannot identify who owns the shortcut (e.g., a passive grab refused by the server).
    RegistrationOnly,
    /// The adapter queries the window manager or system shortcut database
    /// authoritatively. It knows the owning command or application when the
    /// database names one ([`BindingOwner::Occupied`]); a database that lists
    /// reserved chords without naming them reports [`BindingOwner::System`].
    Authoritative,
}

impl fmt::Display for ConflictDetection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => formatter.write_str("none"),
            Self::RegistrationOnly => formatter.write_str("registration-only"),
            Self::Authoritative => formatter.write_str("authoritative"),
        }
    }
}

/// Who already owns a chord.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BindingOwner {
    /// Shortcut owned by an external application; owner is populated when authoritative.
    Occupied { owner: Option<String> },
    /// A duplicate inside Tessera's own binding list.
    Duplicate,
    /// Another client of the window system already holds the chord (the
    /// grab is refused as already taken); which one is not known.
    Grabbed,
    /// The operating system reserves the chord for one of its own shortcuts
    /// (a reserved-shortcut registry that does not say which), so the
    /// registration is refused up front instead of shadowing or losing the key.
    System,
    /// The backend cannot resolve the chord's key, so it is not installed.
    /// `reason` says why.
    Unresolved { reason: UnresolvedReason },
}

/// Why the backend cannot resolve a chord's key; the app words it for the user.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnresolvedReason {
    /// The key name has no keysym in the backend's pure mapping table.
    KeysymUnmapped,
    /// The keysym is not in the session's current keyboard map.
    KeyNotInLayout,
    /// The chord is a text-producing key with no Control, Alt or Super: the backend refuses it
    /// on this profile because a global grab would capture ordinary typing. The configured
    /// binding is kept untouched.
    UnmodifiedTextKey,
}

impl BindingOwner {
    /// Creates an occupied binding owner with an optional owner string.
    #[must_use]
    pub fn occupied(owner: Option<String>) -> Self {
        Self::Occupied { owner }
    }

    /// Convenience constructor for an occupied binding owner with a known command name.
    #[must_use]
    pub fn occupied_command(command: impl Into<String>) -> Self {
        Self::Occupied {
            owner: Some(command.into()),
        }
    }

    /// Owner name or command if known.
    #[must_use]
    pub fn owner(&self) -> Option<&str> {
        match self {
            Self::Occupied { owner } => owner.as_deref(),
            _ => None,
        }
    }

    /// Resolves the level of conflict detection associated with this collision.
    #[must_use]
    pub fn conflict_detection(&self) -> ConflictDetection {
        match self {
            Self::Occupied { owner: Some(_) } | Self::Duplicate | Self::System => {
                ConflictDetection::Authoritative
            }
            Self::Occupied { owner: None } | Self::Grabbed => ConflictDetection::RegistrationOnly,
            Self::Unresolved { .. } => ConflictDetection::None,
        }
    }
}
impl BindingOwner {
    /// Fluent diagnostic message id for this collision owner.
    #[must_use]
    pub const fn diagnostic_id(&self) -> &'static str {
        match self {
            Self::Occupied { .. } => "log-warning-shortcut-collision-occupied",
            Self::Duplicate => "log-warning-shortcut-collision-duplicate",
            Self::Grabbed => "log-warning-shortcut-collision-grabbed",
            Self::System => "log-warning-shortcut-collision-system",
            Self::Unresolved { .. } => "log-warning-shortcut-collision-unresolved",
        }
    }

    /// Maps a platform hotkey-grab refusal into either a collision owner (`Ok(Some(..))` when
    /// `already_taken` is true) or a `GlobalHotkeyRegister` protocol error.
    pub fn hotkey_refusal(
        already_taken: bool,
        detail: impl Into<String>,
    ) -> Result<Option<Self>, BackendError> {
        if already_taken {
            Ok(Some(Self::occupied(None)))
        } else {
            Err(BackendError::protocol(
                crate::capabilities::BackendOperation::GlobalHotkeyRegister,
                detail,
            ))
        }
    }
}

impl UnresolvedReason {
    /// Fluent diagnostic message id explaining why the key could not be resolved.
    #[must_use]
    pub const fn diagnostic_id(self) -> &'static str {
        match self {
            Self::KeysymUnmapped => "log-warning-shortcut-unresolved-unmapped",
            Self::KeyNotInLayout => "log-warning-shortcut-unresolved-absent",
            Self::UnmodifiedTextKey => "log-warning-shortcut-unresolved-unmodified",
        }
    }
}

impl fmt::Display for BindingOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Occupied { owner: Some(cmd) } => write!(f, "already bound to {cmd}"),
            Self::Occupied { owner: None } => {
                write!(
                    f,
                    "already bound to an external application (unknown owner)"
                )
            }
            Self::Duplicate => write!(f, "bound to more than one Tessera action"),
            Self::Grabbed => write!(f, "already taken by another client"),
            Self::System => write!(f, "reserved by a system shortcut"),
            Self::Unresolved { reason } => write!(f, "cannot be registered: {reason}"),
        }
    }
}

impl fmt::Display for UnresolvedReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeysymUnmapped => write!(f, "keysym is not in the pure mapping table"),
            Self::KeyNotInLayout => {
                write!(f, "key is absent from the current keyboard layout")
            }
            Self::UnmodifiedTextKey => {
                write!(
                    f,
                    "text key without Control, Alt or Super cannot be a global shortcut here"
                )
            }
        }
    }
}

/// Why one binding was not installed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BindingCollision {
    pub binding: KeyBinding,
    pub owner: BindingOwner,
}

impl fmt::Display for BindingCollision {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.owner {
            BindingOwner::Occupied {
                owner: Some(command),
            } => write!(
                formatter,
                "{} is already bound to {command}",
                self.binding.chord
            ),
            BindingOwner::Occupied { owner: None } => write!(
                formatter,
                "{} is already bound to an external application (unknown owner)",
                self.binding.chord
            ),
            BindingOwner::Duplicate => write!(
                formatter,
                "{} is bound to more than one Tessera action",
                self.binding.chord
            ),
            BindingOwner::Grabbed => write!(
                formatter,
                "{} is already taken by another application",
                self.binding.chord
            ),
            BindingOwner::System => write!(
                formatter,
                "{} is reserved by a system shortcut",
                self.binding.chord
            ),
            BindingOwner::Unresolved { reason } => write!(
                formatter,
                "{} cannot be registered: {reason}",
                self.binding.chord
            ),
        }
    }
}
