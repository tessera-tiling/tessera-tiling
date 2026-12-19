// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Duration;
use tessera_ui::hud::{HUD_CARD, HudPhase};
use tessera_ui_windows::*;

fn dispatched_hud() -> WinUiSessionHud {
    let mut hud = WinUiSessionHud::new(Duration::from_millis(2000));
    hud.dispatch();
    hud
}

#[test]
fn hud_tokens_match_the_spec_overlay() {
    assert_eq!(HUD_CARD.vertical_center_percent, 44);
    assert_eq!(HUD_CARD.fade_in_scale_percent, 96);
    let points = HUD_CARD.fade_in_points();
    assert_eq!(points.len(), 4);
    for (got, want) in points.iter().zip([0.0, 0.0, 0.58, 1.0]) {
        assert!((got - want).abs() < 1e-12, "ease point {got} != {want}");
    }
}

#[test]
fn fade_ease_runs_zero_to_one_monotonic() {
    assert_eq!(HUD_CARD.fade_in_ease(0.0), 0.0);
    assert_eq!(HUD_CARD.fade_in_ease(1.0), 1.0);
    let mut last = 0.0;
    for step in 1..=10 {
        let eased = HUD_CARD.fade_in_ease(f64::from(step) / 10.0);
        assert!(eased >= last, "ease must not fall back at step {step}");
        last = eased;
    }
}

#[test]
fn undispatched_show_fails_closed() {
    let mut hud = WinUiSessionHud::new(Duration::from_millis(2000));
    assert!(!hud.is_available());
    hud.show();
    assert_eq!(hud.generation(), 0);
    assert!(!hud.is_visible());
    assert_eq!(hud.opacity(), 0.0);
}

#[test]
fn dispatched_show_fades_scales_and_hides_on_schedule() {
    let mut hud = dispatched_hud();
    assert!(hud.is_available());
    hud.show();
    assert_eq!(hud.generation(), 1);
    assert!(hud.is_visible());
    assert_eq!(hud.opacity(), 0.0);
    assert!((hud.scale() - 0.96).abs() < 1e-12);

    let step = hud.advance(Duration::from_millis(u64::from(HUD_CARD.fade_in_ms)));
    assert_eq!(
        step.phase,
        HudPhase::Visible {
            elapsed: Duration::ZERO
        }
    );
    assert_eq!(hud.opacity(), 1.0);
    assert_eq!(hud.scale(), 1.0);

    let step = hud.advance(Duration::from_millis(2000));
    assert!(!step.visible);
    assert!(!hud.is_visible());
}

#[test]
fn a_second_notice_restarts_instead_of_hiding() {
    let mut hud = dispatched_hud();
    hud.show();
    hud.advance(Duration::from_millis(100));
    assert!(hud.opacity() > 0.0);
    hud.show();
    assert_eq!(hud.generation(), 2);
    assert!(hud.is_visible());
    assert_eq!(hud.opacity(), 0.0);
}

#[test]
fn card_origin_centers_at_44_percent() {
    let area = tessera_core::geometry::Rect::new(0, 0, 1920, 1080).expect("work area");
    let origin = WinUiSessionHud::card_origin(area, 400, 200).expect("card fits");
    assert_eq!(origin, tessera_core::geometry::Point::new(760, 375));
}

#[test]
fn card_origin_clamps_and_refuses_oversize() {
    let area = tessera_core::geometry::Rect::new(0, 0, 400, 200).expect("work area");
    let origin = WinUiSessionHud::card_origin(area, 400, 200).expect("exact fit");
    assert_eq!(origin, tessera_core::geometry::Point::new(0, 0));
    assert!(WinUiSessionHud::card_origin(area, 401, 200).is_none());
    assert!(WinUiSessionHud::card_origin(area, 0, 200).is_none());
}

#[test]
fn dialog_peer_keeps_name_enabled_state_and_open_lifecycle() {
    use std::rc::Rc;
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui::toolkit::peers::{DialogPeer, Peer};

    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let mut factory = WinUiToolkitFactory;
    let root_id = NodeId::root(Surface::Preferences);
    let resolve = |node: TreeNode| {
        let tree = Tree::new(node).expect("valid tree");
        ResolvedNode::of(
            tree.root(),
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 480,
                height: 400,
            }),
            &localizer,
            Rc::clone(&drawn),
        )
    };

    let node = TreeNode::new(root_id.keyed("dialog", "confirm"), NodeKind::Dialog)
        .with_accessible_name(TextRef::verbatim("Discard changes?"));
    let mut peer = factory.dialog(&resolve(node.clone()));
    assert!(!peer.is_sheet(), "dialog does not use the sheet peer");
    assert_eq!(peer.accessible_name(), Some("Discard changes?"));
    assert!(peer.enabled());
    assert!(!peer.is_open());
    peer.present();
    assert!(peer.is_open());

    let mut updated = node;
    updated.accessible_name = Some(TextRef::verbatim("Quit without saving?"));
    updated.enabled = false;
    peer.update(&resolve(updated));
    assert_eq!(peer.accessible_name(), Some("Quit without saving?"));
    assert!(!peer.enabled());
    assert!(peer.is_open());
    peer.close();
    assert!(!peer.is_open());
}
