// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure window rules the app only applies: the natural client size a window
//! has before Tessera orders it geometry, and the decoration verdict of one
//! window. Neither rule reads a clock.

use crate::observed::WindowOwner;
use std::collections::{BTreeMap, HashSet, VecDeque};

use crate::layout::WindowId;
use crate::{OutputId, Session, Window};

/// How many windows that left the inventory keep their frozen size. A desktop
/// holds far fewer windows than this at once, so a window that comes back
/// finds its size, while the sizes of windows that were closed for good do not
/// pile up: the oldest is forgotten first. The inventory cannot tell a close
/// from a vanish, so a returning number keeps its
/// size unless the application has changed.
pub const DEPARTED_LIMIT: usize = 256;

/// One window's size and whether Tessera has taken its geometry over.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Entry {
    size: (u32, u32),
    frozen: bool,
}

/// The client size each window had before Tessera ordered it any geometry.
///
/// `float-small-windows`
/// judges this size, not the live one: a window Tessera tiled below
/// `small-window-size` (a crowded layout, or a client the window manager
/// clamped) must not float itself by the geometry Tessera sent.
///
/// A window's size is its own until Tessera plans a tile for it. Until then
/// the size follows every observation, so a client that maps small and grows
/// by itself (a splash screen) is judged by the size it grew to. [`freeze`]
/// marks the plan: from then on the size is the last one the window had on
/// its own, and observations no longer change it.
///
/// A backend may take a window out of the inventory without closing it (a
/// Windows desktop switch cloaks the windows of the other desktop), and the
/// window comes back at the geometry Tessera left it at. The frozen size of a
/// window that left is kept, up to [`DEPARTED_LIMIT`] windows, and handed
/// back when the same window id returns. An unfrozen size is not: it is only
/// what the window measured, and its next first sight measures it again.
///
/// [`freeze`]: Self::freeze
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NaturalSizes {
    /// Last known application of each live or frozen window, through metadata gaps.
    owners: BTreeMap<WindowId, WindowOwner>,
    /// The windows the inventory shows.
    entries: BTreeMap<WindowId, Entry>,
    /// The frozen sizes of the windows that left the inventory, oldest first.
    departed: VecDeque<(WindowId, (u32, u32))>,
}

impl NaturalSizes {
    /// A missing name alone never breaks continuity.
    pub fn replaced(&self, window: &Window) -> bool {
        let identity = &window.observed.identity;
        self.owners
            .get(&window.id())
            .is_some_and(|old| old.replaced(&identity.class, &identity.executable))
    }

    pub(crate) fn bind(&mut self, window: &Window) -> bool {
        let id = window.id();
        let identity = &window.observed.identity;
        let replaced = self
            .owners
            .entry(id)
            .or_default()
            .observe(&identity.class, &identity.executable);
        if replaced {
            self.entries.remove(&id);
            let _ = self.take_departed(id);
        }
        replaced
    }

    /// Records what the inventory shows of `window` and answers the size
    /// `float-small-windows` judges for it.
    pub fn observe(&mut self, window: WindowId, observed: (u32, u32)) -> (u32, u32) {
        if let Some(entry) = self.entries.get_mut(&window) {
            if !entry.frozen {
                entry.size = observed;
            }
            return entry.size;
        }
        let entry = match self.take_departed(window) {
            Some(size) => Entry { size, frozen: true },
            None => Entry {
                size: observed,
                frozen: false,
            },
        };
        self.entries.insert(window, entry);
        entry.size
    }

    /// Tessera planned a tile for `window`: the size it has now is the last
    /// one that is its own. A window the inventory never showed has none, so
    /// there is nothing to freeze.
    pub fn freeze(&mut self, window: WindowId) {
        if let Some(entry) = self.entries.get_mut(&window) {
            entry.frozen = true;
        }
    }

    /// `window` was already tiled by an earlier run: `size` is the one it had before that.
    fn restore(&mut self, window: WindowId, size: (u32, u32)) {
        self.entries.insert(window, Entry { size, frozen: true });
    }

    /// Forgets the windows the inventory no longer shows, keeping the frozen
    /// size of the ones that left, in case they come back.
    pub fn retain_alive(&mut self, alive: &HashSet<WindowId>) {
        let Self {
            entries,
            departed,
            owners,
        } = self;
        entries.retain(|window, entry| {
            let shown = alive.contains(window);
            if !shown && entry.frozen {
                departed.push_back((*window, entry.size));
            }
            shown
        });
        while departed.len() > DEPARTED_LIMIT {
            departed.pop_front();
        }
        owners.retain(|id, _| alive.contains(id) || departed.iter().any(|(old, _)| old == id));
    }

    /// The frozen size of `window` if it left the inventory and is back.
    fn take_departed(&mut self, window: WindowId) -> Option<(u32, u32)> {
        let index = self.departed.iter().position(|(id, _)| *id == window)?;
        self.departed.remove(index).map(|(_, size)| size)
    }
}

/// What the decoration policy wants for one window now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Want {
    Hide,
    Restore,
    /// No change: a fullscreen or minimized window keeps the state it has,
    /// so once it was seen it is not asked about, whatever happened to it
    /// before, until it comes back or the session exits.
    Keep,
}

/// What the policy wants for `window`: a tiled window is bare with
/// `hide_tiled`, every other window is decorated. Tiled means it takes a
/// slot on its workspace, whichever workspace is active, so switching
/// workspaces changes nothing. A window that is fullscreen, minimized or on
/// another Space is left as it is.
pub fn decoration_want(
    window: &Window,
    hide_tiled: bool,
    tiling_enabled: bool,
    tiled_outputs: &[OutputId],
) -> Want {
    if is_away(window) {
        return Want::Keep;
    }
    let tiled =
        tiling_enabled && tiled_outputs.contains(&window.output()) && window.placement().is_tiled();
    if hide_tiled && tiled {
        Want::Hide
    } else {
        Want::Restore
    }
}

/// Whether `window` is fullscreen, minimized or on another Space: the policy
/// leaves it as it is until it comes back. A state that was not observed counts as away:
/// the policy does not move a window it cannot see.
pub fn is_away(window: &Window) -> bool {
    !(window.observed.fullscreen.is_known_false()
        && window.observed.minimized.is_known_false()
        && window.observed.off_space.is_known_false())
}

impl Session {
    /// The size `float-small-windows` judges `window` by with this
    /// observation. The call answers before [`Session::observe`] records it.
    ///
    /// `observed` is the size the window just measured. It is the answer
    /// when the session has no size of its own for the window yet. A frozen
    /// window keeps the size it had. A window that left the inventory comes
    /// back with the frozen size it left with.
    pub fn natural_size(&self, window: WindowId, observed: (u32, u32)) -> (u32, u32) {
        match self.natural_sizes.entries.get(&window) {
            Some(entry) if entry.frozen => entry.size,
            Some(_) => observed,
            None => self
                .natural_sizes
                .departed
                .iter()
                .find(|(id, _)| *id == window)
                .map_or(observed, |(_, size)| *size),
        }
    }

    /// Tessera planned a tile for `window`: the size it has now is the last
    /// one that is its own, so the geometry Tessera sends cannot float it
    /// later. A window the inventory never showed has no size to freeze.
    pub fn freeze_natural_size(&mut self, window: WindowId) {
        self.natural_sizes.freeze(window);
    }

    /// The size `window` had before Tessera tiled it; `None` for one that never was a tile.
    pub fn frozen_natural_size(&self, window: WindowId) -> Option<(u32, u32)> {
        let entry = self.natural_sizes.entries.get(&window)?;
        entry.frozen.then_some(entry.size)
    }

    /// `window` still has the tile of an earlier run of Tessera: `size` is the one it had before
    /// that, so `float-small-windows` judges it.
    pub fn restore_natural_size(&mut self, window: WindowId, size: (u32, u32)) {
        self.natural_sizes.restore(window, size);
    }
}
