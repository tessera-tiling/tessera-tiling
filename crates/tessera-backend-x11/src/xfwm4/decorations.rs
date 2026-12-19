// SPDX-License-Identifier: GPL-3.0-or-later
//! Hiding and restoring Xfwm4 decorations through `_MOTIF_WM_HINTS`.
//!
//! xfwm4-4.20.0 re-reads `_MOTIF_WM_HINTS` whenever a client changes it
//! (`src/events.c:1677-1682`) and applies it at once, republishing
//! `_NET_FRAME_EXTENTS` (`src/client.c:1098-1128`, `src/hints.c:568-580`).
//! `MWM_DECOR_ALL` brings the decorations back. Deleting the property does
//! not: without hints the decoration block is skipped
//! (`src/client.c:1023-1034`).
//!
//! Each change makes several synchronous X11 round trips; the session asks
//! only when decoration state changes, not on every tick.
//!
//! A fullscreen xfwm4 window publishes no `_NET_FRAME_EXTENTS`
//! (`src/frame.c:1220-1279`). The adapter still writes `MWM_DECOR_ALL`; the
//! frame returns when the window leaves fullscreen, and a later restore
//! finishes the cleanup.
//!
//! Before its first change Tessera copies the original value, or its
//! absence, to `_TESSERA_SAVED_MOTIF_WM_HINTS` on the window itself. The copy
//! outlives a crash of Tessera, a remap and a restart of the window manager:
//! when a client withdraws, xfwm4 deletes only `_NET_WM_STATE`,
//! `_NET_WM_DESKTOP` and `_NET_WM_ALLOWED_ACTIONS`, and on its own exit or
//! restart (`remap`) not even those (`src/client.c:2115-2123`, `:2226`). Any
//! later session can therefore restore the window, with no state kept in
//! memory.

use tessera_backend::operation::Clock;
use tessera_backend::{
    BackendError, DecorationFacet, DecorationOutcome, DecorationRefusal, Decorations,
    OperationResult, WindowId, WindowType,
};
use x11rb::errors::ConnectionError;
use x11rb::protocol::shape::ConnectionExt as _;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, PropMode, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::client::raw_window;
use crate::error::malformed;
use crate::error::protocol_error;
use crate::error::window_failure;
use crate::xfwm4::ewmh::{self, Atoms, MOTIF_WM_HINTS, TESSERA_SAVED_MOTIF_WM_HINTS};

mod property;
mod restore;
use property::*;
use restore::*;

/// `MWM_HINTS_DECORATIONS`: the `decorations` field is meaningful
/// (xfwm4-4.20.0 `src/hints.h:46`).
pub const MWM_HINTS_DECORATIONS: u32 = 1 << 1;
/// `MWM_DECOR_ALL`: every decoration (`src/hints.h:57`).
pub const MWM_DECOR_ALL: u32 = 1 << 0;

/// Items xfwm4 needs to decode `_MOTIF_WM_HINTS` (`src/hints.h:42`).
const MWM_HINTS_ELEMENTS: usize = 3;
/// Index of the `flags` item (`PropMwmHints`, `src/hints.h:141-147`).
const FLAGS: usize = 0;
/// Index of the `decorations` item.
const DECORATIONS: usize = 2;

/// Tag of a memento for a window that had no `_MOTIF_WM_HINTS`.
const ABSENT_TAG: u32 = 0;
/// Tag of a memento that carries the original property.
const PRESENT_TAG: u32 = 1;

/// `_MOTIF_WM_HINTS` as Tessera writes it: five `CARD32`, in wire order.
///
/// Pattern: none; a plain wire value with the two values Tessera writes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MotifWmHints {
    pub flags: u32,
    pub functions: u32,
    pub decorations: u32,
    pub input_mode: u32,
    pub status: u32,
}

impl MotifWmHints {
    /// No decoration: xfwm4 drops the title bar and the border together
    /// (`src/client.c:1031-1041`). What a window gets when it had no hints
    /// xfwm4 decodes; any other original keeps its other fields
    /// ([`SavedMotifHints::hidden`]).
    pub const HIDDEN: Self = Self::decorations(0);

    /// Every decoration, the only value that brings them back
    /// (`src/client.c:1031-1034`).
    pub const ALL_DECORATIONS: Self = Self::decorations(MWM_DECOR_ALL);

    const fn decorations(decorations: u32) -> Self {
        Self {
            flags: MWM_HINTS_DECORATIONS,
            functions: 0,
            decorations,
            input_mode: 0,
            status: 0,
        }
    }

    /// The property items, in wire order.
    pub const fn items(self) -> [u32; 5] {
        [
            self.flags,
            self.functions,
            self.decorations,
            self.input_mode,
            self.status,
        ]
    }
}

/// What `_MOTIF_WM_HINTS` held before Tessera first hid the decorations of a
/// window.
///
/// The memento is stored on the window itself as
/// `_TESSERA_SAVED_MOTIF_WM_HINTS`, a `CARDINAL[]`: `[0]` when the property
/// was absent, `[1, type, items…]` for the original type and 32-bit items.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SavedMotifHints {
    /// The window had no `_MOTIF_WM_HINTS`.
    Absent,
    /// The original property, exactly: its type and its items.
    Present { type_: Atom, items: Vec<u32> },
}

impl SavedMotifHints {
    /// The memento's property items.
    pub fn encode(&self) -> Vec<u32> {
        match self {
            Self::Absent => vec![ABSENT_TAG],
            Self::Present { type_, items } => [PRESENT_TAG, *type_]
                .into_iter()
                .chain(items.iter().copied())
                .collect(),
        }
    }

    /// Whether xfwm4 acts on this original, which is whether restoring it
    /// brings the decorations back by itself.
    ///
    /// xfwm4-4.20.0 decodes the property only with its own type
    /// (`motif_type`) and from at least three items (`src/hints.c:113-122`),
    /// and applies the decorations only when `MWM_HINTS_DECORATIONS` is set
    /// (`src/client.c:1027`). `HIDDEN` cleared `HAS_BORDER`, and a value xfwm4
    /// does not act on never sets it again.
    pub fn is_effective(&self, motif_type: Atom) -> bool {
        self.decoded(motif_type)
            .is_some_and(|items| items[FLAGS] & MWM_HINTS_DECORATIONS != 0)
    }

    /// The `_MOTIF_WM_HINTS` items that hide the decorations of a window with
    /// this original.
    ///
    /// Only the decorations change: the original's other fields (`functions`,
    /// `input_mode`, `status`, and their flags) stay, so a client that is not
    /// closable stays so when xfwm4 reads the value again on a remap or a
    /// restart. An original xfwm4 does not decode has no field in effect and
    /// gets [`MotifWmHints::HIDDEN`], as does a window that had none.
    pub fn hidden(&self, motif_type: Atom) -> Vec<u32> {
        self.with_decorations(motif_type, MotifWmHints::HIDDEN)
    }

    /// The `_MOTIF_WM_HINTS` items a restore writes first to show the frame
    /// of a window with this original, while it waits for xfwm4: every
    /// decoration, and the other fields kept as [`Self::hidden`] keeps them,
    /// so a restore that times out leaves no closable window behind. An
    /// original xfwm4 does not decode gets [`MotifWmHints::ALL_DECORATIONS`].
    pub fn shown(&self, motif_type: Atom) -> Vec<u32> {
        self.with_decorations(motif_type, MotifWmHints::ALL_DECORATIONS)
    }

    /// The original with `MWM_HINTS_DECORATIONS` in its flags and the
    /// decorations of `plain`, or `plain` itself when xfwm4 does not decode
    /// the original.
    fn with_decorations(&self, motif_type: Atom, plain: MotifWmHints) -> Vec<u32> {
        match self.decoded(motif_type) {
            Some(items) => {
                let mut written = items.to_vec();
                written[FLAGS] |= MWM_HINTS_DECORATIONS;
                written[DECORATIONS] = plain.decorations;
                written
            }
            None => plain.items().to_vec(),
        }
    }

    /// The original's items when xfwm4 decodes them: its own type
    /// (`motif_type`) and at least three items (`src/hints.c:113-122`).
    fn decoded(&self, motif_type: Atom) -> Option<&[u32]> {
        match self {
            Self::Present { type_, items }
                if *type_ == motif_type && items.len() >= MWM_HINTS_ELEMENTS =>
            {
                Some(items)
            }
            _ => None,
        }
    }

    /// Decodes the raw bytes of a format-32 memento.
    ///
    /// A value Tessera did not write is refused rather than guessed, so a
    /// restore never writes back something that was not the original.
    pub fn decode(bytes: &[u8]) -> Result<Self, BackendError> {
        let malformed =
            |detail: String| BackendError::malformed(TESSERA_SAVED_MOTIF_WM_HINTS, detail);
        let items = ewmh::parse_cardinals(TESSERA_SAVED_MOTIF_WM_HINTS, bytes)
            .map_err(|error| malformed(error.to_string()))?;
        match items.as_slice() {
            [ABSENT_TAG] => Ok(Self::Absent),
            [PRESENT_TAG, type_, rest @ ..] if *type_ != u32::from(AtomEnum::NONE) => {
                Ok(Self::Present {
                    type_: *type_,
                    items: rest.to_vec(),
                })
            }
            [] => Err(malformed("carries no value".to_owned())),
            [tag, ..] => Err(malformed(format!(
                "tag {tag} with {} items is not a saved value",
                items.len()
            ))),
        }
    }
}

/// Adapts xfwm4's Motif hints behind the neutral
/// decorations facet.
impl DecorationFacet for crate::session::Xfwm4Session {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        self.drive_reread(|| {
            let _op = crate::session::TracedOp::begin(self);
            match decorations {
                Decorations::Hidden => {
                    let raw = raw_window(window)?;
                    hide(
                        &self.connection,
                        self.root,
                        raw,
                        window,
                        &self.atoms,
                        self.clock.as_ref(),
                    )
                }
                Decorations::Restored => restore_all(
                    &self.connection,
                    self.root,
                    &[window],
                    &self.atoms,
                    self.clock.as_ref(),
                )
                .pop()
                .unwrap_or_else(|| {
                    // `restore_all` answers once per window; no answer means no
                    // state was read, never a window that is restored.
                    Err(BackendError::fault(
                        tessera_backend::BackendOperation::DecorationSet,
                        tessera_backend::FaultKind::Internal,
                        format!("no restore result for window {window:?}"),
                    ))
                }),
            }
        })
    }

    /// Restores every window in one pass: `MWM_DECOR_ALL` reaches all the
    /// windows that need it first, then each frame is read once, never
    /// awaited; a frame not shown yet is `Partial` and a later call finishes it.
    fn restore_all(
        &self,
        windows: &[WindowId],
    ) -> Vec<Result<OperationResult<DecorationOutcome>, BackendError>> {
        let _op = crate::session::TracedOp::begin(self);
        restore_all(
            &self.connection,
            self.root,
            windows,
            &self.atoms,
            self.clock.as_ref(),
        )
    }
}

/// Saves the original hints once, then writes them with no decoration
/// ([`SavedMotifHints::hidden`]).
///
/// A window xfwm4 would keep decorated is refused before anything is
/// written, so a refusal is never a silent no-op. The result is `Applied`
/// only once `_NET_FRAME_EXTENTS` reads zero, as a restore awaits it non-zero;
/// a frame xfwm4 still reports at the one read after the write is `Partial`,
/// and the caller reads the inventory again.
fn hide(
    connection: &RustConnection,
    root: Window,
    raw: Window,
    window: WindowId,
    atoms: &Atoms,
    clock: &dyn Clock,
) -> Result<OperationResult<DecorationOutcome>, BackendError> {
    crate::client::ensure_client(connection, root, atoms, window)?;
    if let Some(reason) = refusal(connection, raw, atoms)? {
        return Err(BackendError::DecorationsRefused { window, reason });
    }
    // A window hidden before keeps its first memento, unless a client wrote
    // its own hints since: that value is the original now, and the stale
    // memento would overwrite it on the restore. A value Tessera wrote is
    // never saved, or the hidden value would be recorded as the original.
    let (saved, already_hidden) = match read_saved(connection, raw, atoms)? {
        Some(saved) if holds_tessera_hints(connection, raw, &saved, atoms)? => (saved, true),
        _ => {
            let saved = current_hints(connection, raw, atoms)?;
            write(
                connection,
                raw,
                atoms.tessera_saved_motif_wm_hints,
                AtomEnum::CARDINAL.into(),
                &saved.encode(),
            )?;
            (saved, false)
        }
    };
    // xfwm4-4.20.0 reads the property only with its own type
    // (`src/hints.c:113-116`).
    write(
        connection,
        raw,
        atoms.motif_wm_hints,
        atoms.motif_wm_hints,
        &saved.hidden(atoms.motif_wm_hints),
    )?;
    // The write is a request: the frame is gone only once xfwm4 reports it.
    if !frame_is(connection, raw, atoms, false)? {
        return Ok(OperationResult::Partial {
            observed: None,
            detail: tessera_backend::DiagnosticCode::IncompleteObservation,
        });
    }
    let outcome = if already_hidden {
        DecorationOutcome::NoOp {
            window,
            decorations: Decorations::Hidden,
        }
    } else {
        DecorationOutcome::Executed {
            window,
            decorations: Decorations::Hidden,
        }
    };
    Ok(OperationResult::Applied {
        observed: outcome,
        at: clock.now(),
    })
}

/// What `_MOTIF_WM_HINTS` holds now, as a memento would keep it.
fn current_hints(
    connection: &RustConnection,
    raw: Window,
    atoms: &Atoms,
) -> Result<SavedMotifHints, BackendError> {
    match ewmh::read_property(connection, raw, atoms.motif_wm_hints)? {
        None => Ok(SavedMotifHints::Absent),
        Some(property) if property.format == 32 => Ok(SavedMotifHints::Present {
            type_: property.type_,
            items: ewmh::parse_cardinals(MOTIF_WM_HINTS, &property.bytes)
                .map_err(malformed(MOTIF_WM_HINTS))?,
        }),
        Some(property) => Err(BackendError::malformed(
            MOTIF_WM_HINTS,
            format!("format {} cannot be saved exactly", property.format),
        )),
    }
}

/// Why xfwm4 would keep the decorations of this window, if it would.
fn refusal(
    connection: &RustConnection,
    raw: Window,
    atoms: &Atoms,
) -> Result<Option<DecorationRefusal>, BackendError> {
    // A client-side-decorated window draws its own title bar, which Motif
    // hints do not remove; `MWM_DECOR_ALL` would add a frame around it
    // (`src/client.c:4381-4425`).
    let client_side =
        ewmh::read_property(connection, raw, atoms.gtk_frame_extents)?.is_some_and(|property| {
            client_side_decorated(property.type_, property.format, &property.bytes)
        });
    if client_side {
        return Ok(Some(DecorationRefusal::ClientSide));
    }
    let fullscreen = match ewmh::read_property(connection, raw, atoms.net_wm_state)? {
        Some(property) => {
            ewmh::parse_net_wm_state(&property.bytes, &atoms.table())
                .map_err(malformed(ewmh::NET_WM_STATE))?
                .fullscreen
        }
        None => false,
    };
    if fullscreen {
        return Ok(Some(DecorationRefusal::Fullscreen));
    }
    if bounding_shaped(connection, raw)? {
        return Ok(Some(DecorationRefusal::Shaped));
    }
    if never_decorated_type(&ewmh::read_window_types(connection, raw, atoms)?) {
        return Ok(Some(DecorationRefusal::WindowType));
    }
    Ok(None)
}

/// Whether xfwm4 never decorates a window with these `_NET_WM_WINDOW_TYPE`
/// values. The live Xfce test (xfwm4 4.20.0-1build1) shows a tooltip listed
/// before a dock is skipped, and that desktop, dock and splash windows are
/// never decorated. Any other leading type is not refused.
fn never_decorated_type(types: &[WindowType]) -> bool {
    let decisive = types
        .iter()
        .copied()
        .find(|kind| *kind != WindowType::Tooltip);
    matches!(
        decisive,
        Some(WindowType::Desktop | WindowType::Dock | WindowType::Splash)
    )
}

/// Whether xfwm4 takes a window with this `_GTK_FRAME_EXTENTS` for
/// client-side decorated: exactly four `CARDINAL` values in format 32,
/// whatever they are ([`ewmh::gtk_frame_extents`]). A value beyond `i32` is
/// still a client-side-decorated window, refused as such.
pub fn client_side_decorated(type_: Atom, format: u8, bytes: &[u8]) -> bool {
    ewmh::gtk_frame_extents(type_, format, bytes).is_some()
}

/// Whether the window has a shaped bounding region, whose decorations
/// xfwm4 never changes (`src/client.c:1027-1029`, `:1442-1465`).
fn bounding_shaped(connection: &RustConnection, raw: Window) -> Result<bool, BackendError> {
    let cookie = match connection.shape_query_extents(raw) {
        Ok(cookie) => cookie,
        // Without the extension no window can be shaped.
        Err(ConnectionError::UnsupportedExtension) => return Ok(false),
        Err(error) => {
            return Err(BackendError::fault(
                tessera_backend::BackendOperation::DecorationSet,
                crate::error::XFault::fault_kind(&error),
                error.to_string(),
            ));
        }
    };
    cookie
        .reply()
        .map(|reply| reply.bounding_shaped)
        .map_err(|error| {
            window_failure(raw, tessera_backend::BackendOperation::DecorationSet, error)
        })
}

#[cfg(test)]
mod tests {
    use super::has_frame;
    use tessera_backend::FrameExtents;

    #[test]
    fn extents_whose_sum_wraps_are_still_a_frame() {
        let max = i32::MAX as u32;
        assert!(has_frame(FrameExtents::new(max, 1, max, 1)));
        assert!(has_frame(FrameExtents::new(0, 0, 24, 0)));
        assert!(!has_frame(FrameExtents::default()));
    }
}

#[cfg(test)]
mod never_decorated_tests {
    use super::*;

    #[test]
    fn desktop_dock_and_splash_are_never_decorated() {
        assert!(never_decorated_type(&[WindowType::Desktop]));
        assert!(never_decorated_type(&[WindowType::Dock]));
        assert!(never_decorated_type(&[WindowType::Splash]));
    }

    #[test]
    fn tooltip_listed_before_dock_is_skipped() {
        assert!(never_decorated_type(&[
            WindowType::Tooltip,
            WindowType::Dock
        ]));
    }

    #[test]
    fn ordinary_and_untyped_windows_are_decorated() {
        assert!(!never_decorated_type(&[]));
        assert!(!never_decorated_type(&[WindowType::Normal]));
    }
}
