// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced HUD surface and where each session puts it.
//!
//! Task 4 Steps 2/6: [`placement_for`] maps the session facts to the [`HudPlacement`]
//! the HUD takes there. The window manager moves it on X11, macOS and Windows; the
//! layer surface places itself on wlr-layer-shell Wayland compositors; GNOME Wayland
//! has no layer shell, and without a session type there is no compositor to promise,
//! so the compositor puts the window where it lands. The factory's [`IcedHud`] peer
//! carries that placement and defaults to `Surface`.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudPlacement, HudSurface, NativeWindow};
use tessera_ui::provider::{Platform, UiSessionFacts};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::Peer;

use crate::mirror::{IcedPeer, MirrorStore};

/// The window the session names before the iced window opens: zero until then.
pub(crate) const UNPLACED: NativeWindow = NativeWindow {
    id: 0,
    width: 0,
    height: 0,
};

/// Whether `desktop` (an `XDG_CURRENT_DESKTOP` colon-separated list) names GNOME,
/// which has no wlr-layer-shell.
fn is_gnome(desktop: Option<&str>) -> bool {
    desktop.is_some_and(|list| {
        list.split(':')
            .any(|part| part.trim().eq_ignore_ascii_case("gnome"))
    })
}

/// Where the iced HUD goes on `facts`: the window manager on X11, macOS and Windows,
/// the layer surface on layer-shell Wayland, nowhere promised elsewhere.
#[must_use]
pub fn placement_for(facts: &UiSessionFacts<'_>) -> HudPlacement {
    if facts.os != Platform::Linux {
        return HudPlacement::WindowManager(UNPLACED);
    }
    if facts
        .session_type
        .is_some_and(|session| session.eq_ignore_ascii_case("x11"))
    {
        return HudPlacement::WindowManager(UNPLACED);
    }
    let wayland = facts
        .session_type
        .is_some_and(|session| session.eq_ignore_ascii_case("wayland"));
    if wayland && facts.desktop.is_some() && !is_gnome(facts.desktop) {
        HudPlacement::Surface
    } else {
        HudPlacement::Unsupported
    }
}

/// The HUD surface peer: a mirror-backed node that also satisfies [`HudSurface`].
pub struct IcedHud {
    record: IcedPeer,
    placement: HudPlacement,
}

impl IcedHud {
    pub(crate) fn new(node: &ResolvedNode, store: &MirrorStore) -> Self {
        Self {
            record: IcedPeer::new(node, store),
            placement: HudPlacement::Surface,
        }
    }

    /// The peer with `placement` instead of the default `Surface`.
    #[must_use]
    pub fn with_placement(mut self, placement: HudPlacement) -> Self {
        self.placement = placement;
        self
    }
}

impl Peer for IcedHud {
    fn update(&mut self, node: &ResolvedNode) {
        self.record.update(node);
    }
    fn move_to(&mut self, index: usize) {
        self.record.move_to(index);
    }
    fn remove(&mut self) {
        self.record.remove();
    }
}

impl HudSurface for IcedHud {
    // shortcut: Task 4 Step 6 — the iced HUD is an in-window overlay, not a
    // compositing surface; the placement is honest, the window lands then.
    fn show(&self, _tree: &Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        self.placement
    }
    fn place_within(&self, _area: Rect) {}
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect as LayoutRect;

    use super::*;

    fn facts(
        os: Platform,
        desktop: Option<&'static str>,
        session_type: Option<&'static str>,
    ) -> UiSessionFacts<'static> {
        UiSessionFacts::new(os)
            .with_desktop(desktop)
            .with_session_type(session_type)
    }

    fn resolved() -> ResolvedNode {
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("hud"),
            NodeKind::Hud,
        );
        ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(LayoutRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    }

    /// X11 facts give `WindowManager`; Wayland facts with a layer shell give
    /// `Surface`; Wayland facts without one give `Unsupported`.
    #[test]
    fn hud_placement_per_session() {
        for desktop in [None, Some("GNOME"), Some("KDE"), Some("ubuntu:GNOME")] {
            let placement = placement_for(&facts(Platform::Linux, desktop, Some("x11")));
            assert!(
                matches!(placement, HudPlacement::WindowManager(_)),
                "X11 with desktop {desktop:?} must be window-managed"
            );
        }
        for desktop in ["KDE", "Hyprland", "Sway", "labwc", "niri"] {
            assert_eq!(
                placement_for(&facts(Platform::Linux, Some(desktop), Some("wayland"))),
                HudPlacement::Surface,
                "layer-shell Wayland on {desktop} must place itself"
            );
        }
        for desktop in [None, Some("GNOME"), Some("ubuntu:GNOME")] {
            assert_eq!(
                placement_for(&facts(Platform::Linux, desktop, Some("wayland"))),
                HudPlacement::Unsupported,
                "Wayland with desktop {desktop:?} promises no placement"
            );
        }
        for session in [None, Some("tty")] {
            assert_eq!(
                placement_for(&facts(Platform::Linux, Some("KDE"), session)),
                HudPlacement::Unsupported,
                "session {session:?} promises no placement"
            );
        }
        for os in [Platform::MacOs, Platform::Windows] {
            assert!(
                matches!(
                    placement_for(&facts(os, None, None)),
                    HudPlacement::WindowManager(_)
                ),
                "{os:?} moves the HUD through its window manager"
            );
        }
    }

    /// The peer defaults to `Surface` and carries an explicit placement.
    #[test]
    fn hud_peer_carries_its_placement() {
        let store = MirrorStore::new();
        let node = resolved();
        let hud = IcedHud::new(&node, &store);
        assert_eq!(hud.placement(), HudPlacement::Surface);
        let windowed =
            IcedHud::new(&node, &store).with_placement(HudPlacement::WindowManager(UNPLACED));
        assert_eq!(windowed.placement(), HudPlacement::WindowManager(UNPLACED));
        assert!(store.get(&node.id).is_some(), "the HUD node is mirrored");
    }
}
