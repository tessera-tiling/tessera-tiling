// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[derive(Default)]
struct IcedArtwork {
    case: Option<tessera_ui_test_support::conformance::ArtworkCase>,
    store: crate::mirror::MirrorStore,
    peer: Option<crate::mirror::IcedPeer>,
    panes: crate::shell::Panes,
    elapsed: std::time::Duration,
}

impl tessera_ui_test_support::conformance::RealizedStillArtwork for IcedArtwork {
    fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
        use tessera_ui::toolkit::peers::Peer;
        if self
            .case
            .as_ref()
            .is_some_and(|old| old.node.id != case.node.id)
            && let Some(mut peer) = self.peer.take()
        {
            peer.remove();
        }
        match &mut self.peer {
            Some(peer) => peer.update(&case.node),
            None => self.peer = Some(crate::mirror::IcedPeer::new(&case.node, &self.store)),
        }
        let mut items = crate::surface_draw::plan(&self.store, case.node.id.surface());
        crate::surface_draw::picture_motion(
            &mut items,
            case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal,
        );
        self.panes.test_show(
            iced::Size::new(case.size.0 as f32, case.size.1 as f32),
            case.dark,
            items,
        );
        self.elapsed = std::time::Duration::ZERO;
        self.case = Some(case.clone());
    }

    fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
        let case = self.case.as_ref().unwrap();
        let mut pixels = render_scaled_on(
            self.panes.test_items(),
            case.size,
            case.dark,
            None,
            case.scale,
            Some(iced::Color::TRANSPARENT),
            self.elapsed,
        );
        crate::surface_draw::offscreen::premultiplied_to_straight_rgba(&mut pixels);
        tessera_ui::thumbnail::Thumbnail {
            width: (case.size.0 * case.scale) as usize,
            height: (case.size.1 * case.scale) as usize,
            rgba: pixels,
        }
    }

    fn decoration_exposed(&self) -> bool {
        let items = self.panes.test_items();
        let tree = crate::a11y::tree(items, "", false, None);
        let id = crate::a11y::node_id(&self.case.as_ref().unwrap().node.id);
        tree.nodes.iter().any(|(node, _)| *node == id) || items.iter().any(crate::a11y::focusable)
    }

    fn close(&mut self) {
        self.panes.test_close();
        if let Some(mut peer) = self.peer.take() {
            use tessera_ui::toolkit::peers::Peer;
            peer.remove();
        }
        self.case = None;
    }
}

#[test]
fn iced_still_artwork_1x() {
    tessera_ui_test_support::conformance::assert_still_artwork_at_scale(
        &mut IcedArtwork::default(),
        1,
    );
}

#[test]
fn iced_still_artwork_2x() {
    tessera_ui_test_support::conformance::assert_still_artwork_at_scale(
        &mut IcedArtwork::default(),
        2,
    );
}

impl tessera_ui_test_support::conformance::RealizedArtwork for IcedArtwork {
    fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
        tessera_ui_test_support::conformance::RealizedStillArtwork::show(self, case);
    }
    fn advance(&mut self, elapsed_ms: u32) {
        self.elapsed = std::time::Duration::from_millis(u64::from(elapsed_ms));
    }
    fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
        tessera_ui_test_support::conformance::RealizedStillArtwork::capture(self)
    }
    fn decoration_exposed(&self) -> bool {
        tessera_ui_test_support::conformance::RealizedStillArtwork::decoration_exposed(self)
    }
    fn close(&mut self) {
        tessera_ui_test_support::conformance::RealizedStillArtwork::close(self);
    }
}

#[test]
fn iced_artwork_without_smil_or_native_paths() {
    tessera_ui_test_support::conformance::assert_artwork_conforms(&mut IcedArtwork::default());
}

#[test]
fn iced_still_artwork_rejects_shifted_output() {
    use tessera_ui_test_support::conformance::{
        RealizedStillArtwork, assert_still_artwork_at_scale,
    };

    struct Shifted(IcedArtwork);
    impl RealizedStillArtwork for Shifted {
        fn show(&mut self, case: &tessera_ui_test_support::conformance::ArtworkCase) {
            self.0.show(case);
            self.0.panes.test_shift(2);
        }
        fn capture(&mut self) -> tessera_ui::thumbnail::Thumbnail {
            self.0.capture()
        }
        fn decoration_exposed(&self) -> bool {
            self.0.decoration_exposed()
        }
        fn close(&mut self) {
            self.0.close();
        }
    }
    let error = std::panic::catch_unwind(|| {
        assert_still_artwork_at_scale(&mut Shifted(IcedArtwork::default()), 1)
    })
    .expect_err("the shifted artwork must fail");
    let message = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        message.contains("artwork pixel"),
        "unexpected failure: {message}"
    );
}
