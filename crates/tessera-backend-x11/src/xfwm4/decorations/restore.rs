// SPDX-License-Identifier: GPL-3.0-or-later
//! Restoring the decorations Tessera hid: one batch of writes, then the settle of each frame.

use super::*;

/// Puts the saved hints back, then deletes the memento, for every window in
/// `windows`; one result per window, in order.
///
/// A window without a memento was never hidden by Tessera and stays as it
/// is, and so does one whose hints a client rewrote since: only what Tessera
/// hid is restored. An original that xfwm4 acts on
/// ([`SavedMotifHints::is_effective`]) is rewritten exactly. For any other
/// original, and for a window that had no hints, `MWM_DECOR_ALL` goes first
/// and the frame is read once: an original xfwm4 does not act on would leave
/// the window undecorated, and so would deleting the property. Only once the
/// frame shows is the original written back, or the property deleted, so
/// xfwm4 has read `MWM_DECOR_ALL` before either reaches it. A frame not
/// shown yet is `Partial`: `MWM_DECOR_ALL` and the memento stay, and asking
/// again once the inventory reports the frame finishes the restore. Every
/// window gets its `MWM_DECOR_ALL` before any frame is read.
///
/// A window xfwm4 no longer manages (withdrawn, so off `_NET_CLIENT_LIST`)
/// gets no frame to await: its original goes back at once, and xfwm4 reads
/// it when the client maps the window again. A client list that cannot be
/// read reads every frame, as before.
pub(super) fn restore_all(
    connection: &RustConnection,
    root: Window,
    windows: &[WindowId],
    atoms: &Atoms,
    clock: &dyn Clock,
) -> Vec<RestoreResult> {
    let (mut results, pending) = begin_all(connection, root, windows, atoms, clock);
    settle_pending(connection, pending, &mut results, atoms, clock);
    results
}

/// One window's outcome of a restore.
pub(super) type RestoreResult = Result<OperationResult<DecorationOutcome>, BackendError>;

/// How far the first phase of a restore got with one window.
#[derive(Debug)]
pub(super) enum BeginRestore {
    /// Nothing of Tessera's to restore.
    NoOp,
    /// Restored at once; no frame to await.
    Finished,
    /// `MWM_DECOR_ALL` is written; the frame is still to be awaited.
    Awaiting(Window, SavedMotifHints),
}

/// A window whose frame is awaited, and where its result goes.
pub(super) struct Pending {
    pub(super) index: usize,
    pub(super) window: WindowId,
    pub(super) raw: Window,
    pub(super) saved: SavedMotifHints,
}

/// The restored outcome of one window: executed, or a no-op.
pub(super) fn restored(
    window: WindowId,
    executed: bool,
    clock: &dyn Clock,
) -> OperationResult<DecorationOutcome> {
    let decorations = Decorations::Restored;
    OperationResult::Applied {
        observed: if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        },
        at: clock.now(),
    }
}

/// First phase: restores what needs no frame and writes `MWM_DECOR_ALL` on
/// the rest. Windows to await get a provisional `Executed` result that
/// [`settle_pending`] replaces.
pub(super) fn begin_all(
    connection: &RustConnection,
    root: Window,
    windows: &[WindowId],
    atoms: &Atoms,
    clock: &dyn Clock,
) -> (Vec<RestoreResult>, Vec<Pending>) {
    let managed = ewmh::read_client_list(connection, root, atoms).ok();
    let mut results = Vec::with_capacity(windows.len());
    let mut pending = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        let withdrawn = managed
            .as_ref()
            .is_some_and(|clients| !clients.contains(window));
        let began =
            raw_window(*window).and_then(|raw| begin_restore(connection, raw, withdrawn, atoms));
        results.push(match began {
            Ok(BeginRestore::Awaiting(raw, saved)) => {
                pending.push(Pending {
                    index,
                    window: *window,
                    raw,
                    saved,
                });
                Ok(restored(*window, true, clock))
            }
            Ok(BeginRestore::Finished) => Ok(restored(*window, true, clock)),
            Ok(BeginRestore::NoOp) => Ok(restored(*window, false, clock)),
            Err(error) => Err(error),
        });
    }
    (results, pending)
}

/// Second phase: reads `_NET_FRAME_EXTENTS` once per pending window and
/// finishes each restore whose frame already shows. A frame not reported yet
/// is `Partial`, never a wait: the caller reads the inventory again and asks
/// again, and the second call finishes the cleanup.
pub(super) fn settle_pending(
    connection: &RustConnection,
    pending: Vec<Pending>,
    results: &mut [RestoreResult],
    atoms: &Atoms,
    clock: &dyn Clock,
) {
    for pending in pending {
        results[pending.index] = match frame_is(connection, pending.raw, atoms, true) {
            Ok(true) => finish_restore(connection, pending.raw, pending.saved, atoms)
                .map(|()| restored(pending.window, true, clock)),
            // The memento stays: xfwm4 shows the frame once it reads
            // `MWM_DECOR_ALL`, and a later restore finishes the cleanup.
            Ok(false) => Ok(OperationResult::Partial {
                observed: None,
                detail: tessera_backend::DiagnosticCode::IncompleteObservation,
            }),
            Err(error) => Err(error),
        };
    }
}

pub(super) fn begin_restore(
    connection: &RustConnection,
    raw: Window,
    withdrawn: bool,
    atoms: &Atoms,
) -> Result<BeginRestore, BackendError> {
    let Some(saved) = read_saved(connection, raw, atoms)? else {
        return Ok(BeginRestore::NoOp);
    };
    // A client that wrote its own hints while the window was hidden owns
    // them now: the original is stale and the property stays as it is.
    if !holds_tessera_hints(connection, raw, &saved, atoms)? {
        delete(connection, raw, atoms.tessera_saved_motif_wm_hints)?;
        return Ok(BeginRestore::NoOp);
    }
    if withdrawn || saved.is_effective(atoms.motif_wm_hints) {
        finish_restore(connection, raw, saved, atoms)?;
        return Ok(BeginRestore::Finished);
    }
    write(
        connection,
        raw,
        atoms.motif_wm_hints,
        atoms.motif_wm_hints,
        &saved.shown(atoms.motif_wm_hints),
    )?;
    Ok(BeginRestore::Awaiting(raw, saved))
}

/// Writes the original back, or deletes the property when there was none,
/// then deletes the memento.
pub(super) fn finish_restore(
    connection: &RustConnection,
    raw: Window,
    saved: SavedMotifHints,
    atoms: &Atoms,
) -> Result<(), BackendError> {
    match saved {
        SavedMotifHints::Present { type_, items } => {
            write(connection, raw, atoms.motif_wm_hints, type_, &items)?;
        }
        SavedMotifHints::Absent => delete(connection, raw, atoms.motif_wm_hints)?,
    }
    delete(connection, raw, atoms.tessera_saved_motif_wm_hints)
}
