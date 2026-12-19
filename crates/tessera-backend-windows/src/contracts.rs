// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-backend` contract implementations for Windows User32/DWM.

use tessera_backend::driver::{Judgment, Mechanism, RequestDecision};
use tessera_backend::facets::{GeometryOutcome, KeyChord, ProtocolKeymap, UnresolvedReason};
use tessera_backend::registry::BackendError;
use tessera_core::geometry::{Edges, Rect};
use tessera_core::layout::WindowId;

use crate::client::Win32Client;
use crate::hotkeys::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, types_text, virtual_key};
use crate::session::WindowsUser32Session;
use crate::types::{DesktopLayout, Hwnd, RawRect};

/// Win32 [`ProtocolKeymap`] resolving chord names to `(RegisterHotKey mods, VK)` slots.
#[derive(Clone, Copy, Debug, Default)]
pub struct Win32Keymap;

impl ProtocolKeymap for Win32Keymap {
    type Slot = (u32, u32);

    fn is_printable_key(&self, key: &str) -> bool {
        virtual_key(key).is_some_and(types_text)
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        let vk = virtual_key(&chord.key).ok_or(UnresolvedReason::KeysymUnmapped)?;
        let m = &chord.modifiers;
        let mods = [
            (m.alt, MOD_ALT),
            (m.control, MOD_CONTROL),
            (m.shift, MOD_SHIFT),
            (m.super_key, MOD_WIN),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0u32, |acc, (_, flag)| acc | flag);
        Ok((mods, vk))
    }
}

/// Captured geometry state between the request and observation steps.
pub struct SentGeometry {
    layout: DesktopLayout,
    previous_dwm: RawRect,
    observed_dwm: RawRect,
}

/// Logical frames observed after a Windows geometry request.
pub struct ObservedGeometry {
    pub(super) effective: Rect,
    pub(super) previous: Option<Rect>,
}

/// [`Mechanism`] adapter for Windows User32/DWM geometry requests.
pub struct WindowsGeometryMutation<'a, C: Win32Client + 'static> {
    session: &'a WindowsUser32Session<C>,
    window: WindowId,
    target: Rect,
}

impl<'a, C: Win32Client + 'static> WindowsGeometryMutation<'a, C> {
    /// Creates a mutation strategy for `window` to `target`.
    #[must_use]
    pub const fn new(session: &'a WindowsUser32Session<C>, window: WindowId, target: Rect) -> Self {
        Self {
            session,
            window,
            target,
        }
    }
}

/// The request step of a mutation whose native call failed: a refusal the session maps to an
/// outcome settles it, anything else is a backend error.
pub(crate) fn short_circuit_from_error<C: Win32Client + 'static, S, T>(
    session: &WindowsUser32Session<C>,
    err: crate::error::Win32CallError,
) -> Result<RequestDecision<S, T>, BackendError> {
    Ok(RequestDecision::ShortCircuit(Judgment::from(
        session.map_call_error::<T>(err)?,
    )))
}

impl<C: Win32Client + 'static> Mechanism for WindowsGeometryMutation<'_, C> {
    type Sent = SentGeometry;
    type Observed = ObservedGeometry;
    type Outcome = GeometryOutcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        let hwnd = Hwnd::from_window_id(self.window);

        let win_rect = match self.session.client.get_window_rect(hwnd) {
            Ok(r) => r,
            Err(e) => return short_circuit_from_error(self.session, e),
        };
        let dwm_bounds = match self.session.client.get_dwm_extended_frame_bounds(hwnd) {
            Ok(b) => b,
            Err(e) => return short_circuit_from_error(self.session, e),
        };

        let margins = Edges::from(win_rect).margins_beyond(Edges::from(dwm_bounds));
        let layout = self.session.desktop_layout()?;
        let target_monitor =
            WindowsUser32Session::<C>::monitor_for_logical_target(layout.placed(), self.target)
                .ok_or_else(|| {
                    BackendError::malformed("monitors", "no monitors found for geometry request")
                })?;
        let target_physical = target_monitor.physical_rect(self.target)?;

        let observed_dwm = match self.session.place_frame(hwnd, target_physical, margins) {
            Ok(b) => b,
            Err(e) => return short_circuit_from_error(self.session, e),
        };

        Ok(RequestDecision::Continue(SentGeometry {
            layout,
            previous_dwm: dwm_bounds,
            observed_dwm,
        }))
    }

    fn observe(&mut self, sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        let Some(effective) = WindowsUser32Session::<C>::monitor_for_raw_rect(
            sent.layout.placed(),
            sent.observed_dwm,
        )
        .and_then(|p| p.logical_rect(sent.observed_dwm).ok()) else {
            return Ok(None);
        };
        let previous = WindowsUser32Session::<C>::monitor_for_raw_rect(
            sent.layout.placed(),
            sent.previous_dwm,
        )
        .and_then(|p| p.logical_rect(sent.previous_dwm).ok());
        Ok(Some(ObservedGeometry {
            effective,
            previous,
        }))
    }
}

#[cfg(test)]
mod tests {
    use crate::hotkeys::{MOD_ALT, MOD_CONTROL};
    use tessera_backend::facets::{
        BindingOwner, KeyBinding, KeyChord, Modifiers, ShortcutAction, UnresolvedReason,
        plan_shortcut_registration,
    };

    use super::Win32Keymap;

    #[test]
    fn win32_keymap_plans_registrations_guards_text_keys_and_dedups() {
        let bindings = [
            KeyBinding {
                action: ShortcutAction::FocusMain,
                chord: KeyChord {
                    modifiers: Modifiers {
                        alt: true,
                        ..Default::default()
                    },
                    key: "j".to_owned(),
                },
            },
            KeyBinding {
                action: ShortcutAction::FocusLeft,
                chord: KeyChord {
                    modifiers: Modifiers::default(),
                    key: "k".to_owned(),
                },
            },
            KeyBinding {
                action: ShortcutAction::SwapMain,
                chord: KeyChord {
                    modifiers: Modifiers {
                        alt: true,
                        ..Default::default()
                    },
                    key: "J".to_owned(),
                },
            },
            KeyBinding {
                action: ShortcutAction::FocusRight,
                chord: KeyChord {
                    modifiers: Modifiers {
                        control: true,
                        ..Default::default()
                    },
                    key: "not_a_key".to_owned(),
                },
            },
            KeyBinding {
                action: ShortcutAction::ShrinkMain,
                chord: KeyChord {
                    modifiers: Modifiers::default(),
                    key: "F4".to_owned(),
                },
            },
        ];

        let plan = plan_shortcut_registration(&Win32Keymap, &bindings);
        assert_eq!(plan.entries.len(), 2);
        assert_eq!(plan.entries[0].slot, (MOD_ALT, b'J' as u32));
        assert_eq!(plan.entries[1].slot, (0, 0x73)); // VK_F4
        assert_eq!(plan.collisions.len(), 3);
        assert_eq!(
            plan.collisions[0].collision.owner,
            BindingOwner::Unresolved {
                reason: UnresolvedReason::UnmodifiedTextKey
            }
        );
        assert_eq!(plan.collisions[1].collision.owner, BindingOwner::Duplicate);
        assert_eq!(
            plan.collisions[2].collision.owner,
            BindingOwner::Unresolved {
                reason: UnresolvedReason::KeysymUnmapped
            }
        );
        let _ = MOD_CONTROL;
    }
}
