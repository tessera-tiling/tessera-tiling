// SPDX-License-Identifier: GPL-3.0-or-later
//! Global shortcuts on GNOME Shell: how a Tessera chord is spelled for the extension.
//!
//! The extension grabs accelerators in GTK spelling (`<Control><Alt>k`, `<Super>Left`), the one
//! `Meta.Display.grab_accelerator` parses. The pure translation lives here so the daemon decides
//! what is unresolvable (a key with no keysym name) before anything crosses the socket.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tessera_backend::facets::{
    BindingCollision, BindingOwner, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding,
    KeyChord, Modifiers, ProtocolKeymap, ShortcutAction, UnresolvedReason,
    plan_shortcut_registration,
};
use tessera_backend::operation::{DiagnosticCode, OperationResult, SystemClock};
use tessera_backend::registry::BackendError;
use tessera_backend_bridge::{BridgeEventRouter, BridgeSessionCore};
use tessera_core::actions::keys;

use crate::client::HotkeyReply;
use crate::client::bridge::GnomeBridgeClient;
use crate::error::GnomeIpcError;
use crate::error::{extension_gone, protocol_error};
use crate::session::{GnomePlatform, lock_client};

/// One accelerator the daemon asks the Shell to grab; `id` is the daemon's own handle for it
/// (the position of the binding it came from), echoed by every answer and by `hotkey_triggered`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GnomeHotkeyDto {
    pub id: u32,
    pub accelerator: String,
}

/// Why the Shell did not grab an accelerator.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GnomeHotkeyRefusal {
    /// A Shell or settings-daemon binding already owns it; `owner` names which one.
    Occupied,
    /// `Meta.Display.grab_accelerator` refused it: another client holds the accelerator, or it
    /// names no key the Shell knows. The Shell does not say which.
    Grabbed,
    /// A text-producing key with no Control, Alt or Super: the extension refuses to grab it, and the
    /// configured binding stays as written.
    UnmodifiedTextKey,
}

/// One accelerator that was not grabbed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GnomeHotkeyCollisionDto {
    pub id: u32,
    pub reason: GnomeHotkeyRefusal,
    /// The binding that holds it (`<schema> <key>`), when the Shell settings say so.
    #[serde(default)]
    pub owner: Option<String>,
}

/// The ids grabbed and refused by `register_hotkeys`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GnomeHotkeysRegistered {
    pub epoch: u64,
    pub operation_id: u64,
    pub registered: Vec<u32>,
    pub collisions: Vec<GnomeHotkeyCollisionDto>,
}

/// What an `unregister_hotkeys` achieved: how many grabs it let go of.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GnomeHotkeysReleased {
    pub epoch: u64,
    pub operation_id: u64,
    pub released: u32,
}

/// The keysym name of a configured key, or `None` when the key has no name the Shell can parse.
///
/// Config keys are neutral and case-insensitive (`return`, `escape`, `comma`, `f4`) or one
/// character; a one-character punctuation key takes its keysym name (`,` is `comma`). The
/// spelling table is the core one; only a lone character the Shell cannot parse is refused here.
pub fn keysym_name(key: &str) -> Option<String> {
    keys::accelerator_key(&keys::neutral_key(key))
        .filter(|name| name.len() > 1 || name.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// Accelerators one registration may carry.
pub const MAX_HOTKEYS_PER_REQUEST: usize = 256;
/// Accelerators grabbed at once, every connection together; more are refused as grabbed.
pub const MAX_GRABS: usize = 256;
/// `Shell.ActionMode` bits a grabbed accelerator works in: normal and overview, not on the lock
/// screen and not in a modal dialog.
pub const HOTKEY_MODES: u32 = 3;

/// The prefix of the media keys (`XF86AudioPlay`), none of which types text.
const MEDIA_KEY_PREFIX: &str = "xf86";

/// Keysyms the Shell may report for a key that types nothing, besides the named keys of the core table
/// (the keypad Enter, the other spellings of Tab, Page Up and Page Down, Print, Pause, Scroll
/// Lock and the Menu key).
const OTHER_NON_TEXT_KEYSYMS: &[&str] = &[
    "kp_enter",
    "iso_left_tab",
    "prior",
    "next",
    "print",
    "pause",
    "scroll_lock",
    "menu",
];

/// What the extension needs to refuse a grab without Control, Alt or Super on a key that types
/// text, which it must also decide for an accelerator that never went through `keysym_name`: a
/// key is exempt when it is one of `non_text_keysyms` (lower case), an F-key up to
/// `max_function_key`, or starts with `non_text_prefix`; any other key types text. The words of
/// the refusals are the wire spelling of [`GnomeHotkeyRefusal`].
#[must_use]
pub fn extension_rule() -> serde_json::Value {
    let named = keys::non_text_keys()
        .filter_map(keysym_name)
        .map(|keysym| keysym.to_ascii_lowercase());
    let non_text: std::collections::BTreeSet<String> = named
        .chain(
            OTHER_NON_TEXT_KEYSYMS
                .iter()
                .map(|&keysym| keysym.to_owned()),
        )
        .collect();
    serde_json::json!({
        "non_text_keysyms": non_text,
        "max_function_key": keys::MAX_FUNCTION_KEY,
        "max_hotkeys": MAX_HOTKEYS_PER_REQUEST,
        "max_grabs": MAX_GRABS,
        "modes": HOTKEY_MODES,
        "non_text_prefix": MEDIA_KEY_PREFIX,
        "refusals": {
            "occupied": GnomeHotkeyRefusal::Occupied,
            "grabbed": GnomeHotkeyRefusal::Grabbed,
            "unmodified_text_key": GnomeHotkeyRefusal::UnmodifiedTextKey,
        },
    })
}

/// The accelerator string of `chord`, or `None` when its key has no keysym name.
pub fn accelerator(chord: &KeyChord) -> Option<String> {
    let key = keysym_name(&chord.key)?;
    let Modifiers {
        control,
        alt,
        shift,
        super_key,
    } = chord.modifiers;
    let mut out = String::new();
    for (held, name) in [
        (control, "<Control>"),
        (alt, "<Alt>"),
        (shift, "<Shift>"),
        (super_key, "<Super>"),
    ] {
        if held {
            out.push_str(name);
        }
    }
    out.push_str(&key);
    Some(out)
}

/// GNOME Shell accelerator keymap implementing [`ProtocolKeymap`].
#[derive(Clone, Copy, Debug, Default)]
pub struct GnomeKeymap;

impl ProtocolKeymap for GnomeKeymap {
    type Slot = String;

    fn is_printable_key(&self, key: &str) -> bool {
        keysym_name(key).is_some() && keys::types_text(key)
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        accelerator(chord).ok_or(UnresolvedReason::KeysymUnmapped)
    }
}

/// True when `chord` has no Control, Alt or Super and its key types text (letter, digit,
/// punctuation, space). Shift alone does not make it safe; F-keys and the keys of `keysym_name`
/// that type nothing are exempt.
pub fn is_unmodified_text_key(chord: &KeyChord) -> bool {
    GnomeKeymap.is_printable_key(&chord.key) && !chord.modifiers.guards_text_key()
}

/// What a registration sends, and what it already refused before sending.
#[doc(hidden)]
pub struct Plan {
    /// The accelerators for the extension, each under the position of its binding.
    pub entries: Vec<GnomeHotkeyDto>,
    /// Bindings that never leave the daemon: a key with no keysym name, a chord repeated.
    pub refused: Vec<(u32, BindingCollision)>,
    /// The id of the first binding: every id of one registration is `base` plus the binding's
    /// position, and `base` differs between registrations, so an id names one grab ever.
    pub base: u32,
}

/// Spells every binding for the extension using [`plan_shortcut_registration`]. The id is `base`
/// plus the binding's position, so an answer names the binding it is about without the extension
/// knowing anything of actions, and a trigger left over from an earlier registration never names
/// a grab of this one.
#[doc(hidden)]
pub fn plan_registration(bindings: &[KeyBinding], base: u32) -> Plan {
    let planned = plan_shortcut_registration(&GnomeKeymap, bindings);
    let id_for = |index: usize| {
        let index = u32::try_from(index).expect("hotkey binding count exceeds protocol id range");
        base.checked_add(index)
            .expect("hotkey registration exceeds protocol id range")
    };
    let entries = planned
        .entries
        .into_iter()
        .map(|entry| GnomeHotkeyDto {
            id: id_for(entry.index),
            accelerator: entry.slot,
        })
        .collect();
    let refused = planned
        .collisions
        .into_iter()
        .map(|collision| (id_for(collision.index), collision.collision))
        .collect();
    Plan {
        entries,
        refused,
        base,
    }
}

/// A registration as the extension answered it, read against what was sent.
#[doc(hidden)]
pub struct Judged {
    /// The grabbed ids.
    pub registered: Vec<u32>,
    /// Every binding that is not grabbed, by position, with who holds it.
    pub collisions: Vec<(u32, BindingCollision)>,
    /// Every accelerator sent is either grabbed or refused, once, and nothing else is claimed.
    pub complete: bool,
}

#[doc(hidden)]
pub fn judge_registration(
    bindings: &[KeyBinding],
    plan: &Plan,
    answer: &GnomeHotkeysRegistered,
) -> Judged {
    let sent: HashSet<u32> = plan.entries.iter().map(|entry| entry.id).collect();
    let binding_of = |id: u32| bindings.get(usize::try_from(id.checked_sub(plan.base)?).ok()?);
    let mut complete = true;
    let mut registered = Vec::new();
    let mut grabbed = HashSet::new();
    for &id in &answer.registered {
        match binding_of(id).filter(|_| sent.contains(&id)) {
            Some(_) => {
                if grabbed.insert(id) {
                    registered.push(id);
                }
            }
            None => complete = false,
        }
    }
    let mut collisions = plan.refused.clone();
    let mut refused = HashSet::new();
    for collision in &answer.collisions {
        let Some(binding) = binding_of(collision.id).filter(|_| sent.contains(&collision.id))
        else {
            complete = false;
            continue;
        };
        if grabbed.contains(&collision.id) || !refused.insert(collision.id) {
            complete = false;
            continue;
        }
        let owner = match (collision.reason, &collision.owner) {
            (GnomeHotkeyRefusal::Occupied, owner) => BindingOwner::Occupied {
                owner: owner.clone(),
            },
            (GnomeHotkeyRefusal::Grabbed, _) => BindingOwner::Grabbed,
            (GnomeHotkeyRefusal::UnmodifiedTextKey, _) => BindingOwner::Unresolved {
                reason: UnresolvedReason::UnmodifiedTextKey,
            },
        };
        collisions.push((
            collision.id,
            BindingCollision {
                binding: binding.clone(),
                owner,
            },
        ));
    }
    complete &= sent
        .iter()
        .all(|id| grabbed.contains(id) || refused.contains(id));
    collisions.sort_by_key(|(id, _)| *id);
    Judged {
        registered,
        collisions,
        complete,
    }
}

/// What the driver knows of its grabs: the bindings it was last asked for (to grab again on a
/// new connection), and what the last grab on a new connection came to (for the app to read, as
/// it reads a keymap reregistration). Active id routing is delegated to [`BridgeEventRouter`].
pub(crate) struct HotkeyBook {
    router: Arc<BridgeEventRouter>,
    inner: Mutex<BookInner>,
}

#[derive(Default)]
struct BookInner {
    wanted: Option<Vec<KeyBinding>>,
    restored: Option<Result<OperationResult<HotkeyRegisterOutcome>, BackendError>>,
    /// Retains id-to-action mappings across generations so presses already queued
    /// on the wire before a re-registration still resolve to their original action.
    known: std::collections::HashMap<u32, ShortcutAction>,
}

type Restored = Result<OperationResult<HotkeyRegisterOutcome>, BackendError>;

impl Default for HotkeyBook {
    fn default() -> Self {
        Self::new(Arc::new(BridgeEventRouter::new()))
    }
}

impl HotkeyBook {
    pub(crate) fn new(router: Arc<BridgeEventRouter>) -> Self {
        Self {
            router,
            inner: Mutex::default(),
        }
    }

    pub(crate) fn action(&self, id: u32) -> Option<ShortcutAction> {
        self.router
            .lookup_hotkey(id)
            .or_else(|| self.lock().known.get(&id).copied())
    }

    fn lock(&self) -> MutexGuard<'_, BookInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wanted(&self) -> Option<Vec<KeyBinding>> {
        self.lock().wanted.clone()
    }

    /// Starts a registration: what is wanted is remembered before anything is sent, so a
    /// registration that is never answered (a timeout, a lost connection) is still grabbed again
    /// when the extension is back. Returns the first id of the registration and what was wanted
    /// before.
    fn begin(&self, bindings: &[KeyBinding]) -> (u32, Option<Vec<KeyBinding>>) {
        let mut inner = self.lock();
        let before = inner.wanted.replace(bindings.to_vec());
        // A restoration nobody read is about the registration this one replaces.
        inner.restored = None;
        (self.router.next_hotkey_base(), before)
    }

    /// The extension refused or could not take the registration: nothing changed, so what was
    /// wanted before is wanted still.
    fn revert(&self, before: Option<Vec<KeyBinding>>) {
        self.lock().wanted = before;
    }

    fn settle(&self, base: u32, bindings: &[KeyBinding], registered_ids: &[u32]) {
        {
            let mut inner = self.lock();
            for &id in registered_ids {
                if let Some(offset) = id.checked_sub(base)
                    && let Ok(index) = usize::try_from(offset)
                    && let Some(binding) = bindings.get(index)
                {
                    inner.known.insert(id, binding.action);
                }
            }
        }
        self.router.record_hotkeys(base, bindings, registered_ids);
    }

    /// Nothing is to be grabbed again.
    fn clear(&self) {
        let mut inner = self.lock();
        inner.wanted = None;
        inner.restored = None;
        inner.known.clear();
        self.router.clear_hotkeys();
    }

    fn store_restored(&self, restored: Restored) {
        self.lock().restored = Some(restored);
    }

    pub(crate) fn take_restored(&self) -> Option<Restored> {
        self.lock().restored.take()
    }
}

impl GnomePlatform {
    /// Sends `bindings` to the extension and judges the answer. `Applied` only when the extension
    /// accounted for every accelerator it was sent; any other answer is `Partial` (what it did
    /// grab still triggers its action) and an unanswered one is `ConfirmationTimeout`.
    pub(crate) fn grab(
        &self,
        core: &BridgeSessionCore<GnomeBridgeClient>,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let (base, before) = self.hotkeys.begin(bindings);
        let plan = plan_registration(bindings, base);
        let reply = {
            let mut client = lock_client(&self.client);
            let epoch = client.epoch();
            client.submit_register_hotkeys(epoch, core.next_operation(), plan.entries.clone())
        };
        // Whatever the extension did with an unanswered registration, it may have grabbed any
        // chord it was sent: each one is routed until an answer says otherwise.
        let unanswered_ids = || {
            plan.entries
                .iter()
                .map(|entry| entry.id)
                .collect::<Vec<_>>()
        };
        let answer = match reply {
            Err(error) => {
                self.hotkeys.settle(base, bindings, &unanswered_ids());
                return Err(hotkey_error(error));
            }
            Ok(HotkeyReply::Done(answer)) => answer,
            Ok(HotkeyReply::Unsupported) => {
                self.hotkeys.revert(before);
                return Ok(OperationResult::Unsupported {
                    reason: DiagnosticCode::CapabilityUnavailable,
                });
            }
            Ok(HotkeyReply::Denied(reason)) => {
                self.hotkeys.revert(before);
                return Ok(OperationResult::Denied { reason });
            }
            Ok(HotkeyReply::TimedOut) => {
                self.hotkeys.settle(base, bindings, &unanswered_ids());
                return Ok(OperationResult::timed_out());
            }
        };
        let judged = judge_registration(bindings, &plan, &answer);
        self.hotkeys.settle(base, bindings, &judged.registered);
        if !judged.complete {
            return Ok(OperationResult::unconfirmed());
        }
        Ok(OperationResult::applied(
            HotkeyRegisterOutcome::Executed {
                collisions: judged
                    .collisions
                    .into_iter()
                    .map(|(_, collision)| collision)
                    .collect(),
            },
            &SystemClock,
        ))
    }

    /// Grabs the bindings last asked for again, on a connection that does not hold them (the
    /// Shell restarted, or the extension was enabled again). A refusal is logged: nobody is
    /// waiting for this answer.
    pub(crate) fn restore_hotkeys(&self, core: &BridgeSessionCore<GnomeBridgeClient>) {
        let Some(wanted) = self.hotkeys.wanted() else {
            return;
        };
        let restored = self.grab(core, &wanted);
        match &restored {
            Ok(OperationResult::Applied { observed, .. }) => {
                for collision in observed.collisions() {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::GNOME_WAYLAND_SLUG,
                        &format_args!(
                            "a global shortcut is taken after the extension came back collision={}",
                            collision
                        ),
                    );
                }
            }
            Ok(other) => tessera_backend::trace::log_lost_integration(
                crate::adapter::GNOME_WAYLAND_SLUG,
                &format_args!("global shortcuts were not grabbed again other={:?}", other),
            ),
            Err(error) => tessera_backend::trace::log_lost_integration(
                crate::adapter::GNOME_WAYLAND_SLUG,
                &format_args!("global shortcuts were not grabbed again error={}", error),
            ),
        }
        // The app reads it through `poll_reregister_keymap`, which is how it learns that the
        // shortcuts it believes registered are not (or are with other collisions).
        self.hotkeys.store_restored(restored);
    }
}

/// True when the link to the extension is gone, which takes every grab with it.
fn lost_connection(error: &GnomeIpcError) -> bool {
    matches!(
        error,
        GnomeIpcError::Fault(tessera_backend_bridge::IpcFault::Disconnected) | GnomeIpcError::Io(_)
    )
}

fn hotkey_error(error: GnomeIpcError) -> BackendError {
    if lost_connection(&error) {
        extension_gone()
    } else {
        protocol_error(error)
    }
}

impl GnomePlatform {
    /// Releases every grab; see [`Self::grab`] for what is kept when the answer does not say so.
    pub(crate) fn release(
        &self,
        core: &BridgeSessionCore<GnomeBridgeClient>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        let reply = {
            let mut client = lock_client(&self.client);
            let epoch = client.epoch();
            client.submit_unregister_hotkeys(epoch, core.next_operation())
        };
        // Local routing and `wanted` are dropped only once the extension's answer says the grabs
        // are gone. A refusal or an unanswered command may leave them held, so they stay routed
        // (and are grabbed again on the next connection) until a release is confirmed.
        let released = match reply {
            Ok(HotkeyReply::Done(answer)) => {
                self.hotkeys.clear();
                answer.released
            }
            // Nothing was asked of the extension: that is not a release. The grabs went with
            // the connection, so what was wanted is forgotten.
            Ok(HotkeyReply::Unsupported) => {
                self.hotkeys.clear();
                return Ok(OperationResult::Unsupported {
                    reason: DiagnosticCode::CapabilityUnavailable,
                });
            }
            Ok(HotkeyReply::Denied(reason)) => return Ok(OperationResult::Denied { reason }),
            Ok(HotkeyReply::TimedOut) => {
                return Ok(OperationResult::timed_out());
            }
            Err(error) => {
                // A lost connection takes its grabs with it; any other failure says nothing.
                if lost_connection(&error) {
                    self.hotkeys.clear();
                }
                return Err(hotkey_error(error));
            }
        };
        Ok(OperationResult::applied(
            if released == 0 {
                HotkeyUnregisterOutcome::NoOp
            } else {
                HotkeyUnregisterOutcome::Executed
            },
            &SystemClock,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(key: &str, modifiers: Modifiers) -> KeyChord {
        KeyChord {
            key: key.to_owned(),
            modifiers,
        }
    }

    #[test]
    fn every_named_key_has_its_keysym_and_text_class() {
        for neutral in keys::named_key_spellings() {
            assert_eq!(
                keysym_name(neutral),
                keys::accelerator_key(neutral),
                "{neutral}"
            );
            assert_eq!(
                is_unmodified_text_key(&chord(neutral, Modifiers::NONE)),
                keys::types_text(neutral),
                "{neutral}"
            );
        }
    }

    #[test]
    fn modifiers_are_spelled_in_a_fixed_order() {
        let all = Modifiers {
            control: true,
            alt: true,
            shift: true,
            super_key: true,
        };
        assert_eq!(
            accelerator(&chord("k", all)).as_deref(),
            Some("<Control><Alt><Shift><Super>k")
        );
        assert_eq!(
            accelerator(&chord("k", Modifiers::NONE)).as_deref(),
            Some("k")
        );
    }

    #[test]
    fn neutral_key_names_become_keysym_names() {
        let alt = Modifiers {
            alt: true,
            ..Modifiers::NONE
        };
        for (key, expected) in [
            ("space", "space"),
            ("enter", "Return"),
            ("RETURN", "Return"),
            ("esc", "Escape"),
            ("left", "Left"),
            ("backspace", "BackSpace"),
            ("comma", "comma"),
            (",", "comma"),
            ("J", "j"),
            ("7", "7"),
            ("f4", "F4"),
            ("F12", "F12"),
        ] {
            assert_eq!(
                accelerator(&chord(key, alt)),
                Some(format!("<Alt>{expected}")),
                "{key}"
            );
        }
    }

    #[test]
    fn a_key_with_no_keysym_name_is_unresolved() {
        for key in ["", "nonsense-key", "f0", "f36", "fx", "é", "ab"] {
            assert_eq!(keysym_name(key), None, "{key:?}");
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use super::*;
    use crate::protocol::{GnomeEvent, GnomeResponse};

    #[test]
    fn the_registration_answer_names_each_refusal_and_its_owner() {
        let reply: GnomeResponse = serde_json::from_str(
            r#"{"type":"hotkeys_registered","payload":{"epoch":5,"operation_id":9,
            "registered":[1,2],"collisions":[
              {"id":3,"reason":"occupied","owner":"org.gnome.desktop.wm.keybindings switch-input-source"},
              {"id":4,"reason":"grabbed"}]}}"#,
        )
        .unwrap();
        let GnomeResponse::HotkeysRegistered(answer) = reply else {
            panic!("not a registration answer");
        };
        assert_eq!(answer.registered, vec![1, 2]);
        assert_eq!(answer.collisions[0].reason, GnomeHotkeyRefusal::Occupied);
        assert_eq!(
            answer.collisions[0].owner.as_deref(),
            Some("org.gnome.desktop.wm.keybindings switch-input-source")
        );
        assert_eq!(answer.collisions[1].reason, GnomeHotkeyRefusal::Grabbed);
        assert_eq!(answer.collisions[1].owner, None);
    }

    #[test]
    fn the_release_answer_counts_what_was_released() {
        let reply: GnomeResponse = serde_json::from_str(
            r#"{"type":"hotkeys_released","payload":{"epoch":5,"operation_id":10,"released":2}}"#,
        )
        .unwrap();
        assert!(matches!(
            reply,
            GnomeResponse::HotkeysReleased(GnomeHotkeysReleased {
                operation_id: 10,
                released: 2,
                ..
            })
        ));
    }

    #[test]
    fn a_triggered_hotkey_is_a_sequenced_event_of_its_epoch() {
        let event: GnomeEvent = serde_json::from_str(
            r#"{"event":"hotkey_triggered","payload":{"seq":7,"epoch":5,"hotkey_id":3}}"#,
        )
        .unwrap();
        assert_eq!((event.seq(), event.epoch()), (7, 5));
        assert_eq!(
            event,
            GnomeEvent::HotkeyTriggered {
                seq: 7,
                epoch: 5,
                hotkey_id: 3,
            }
        );
    }
}
