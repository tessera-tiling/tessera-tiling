// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Raw EWMH/ICCCM client-message dispatch and frame request encoding.

use tessera_backend::{FrameExtents, WindowId};
use tessera_backend_x11::client::controller;
use tessera_backend_x11::xfwm4::ewmh::{self, window_sticky_dispatch, workspace_throw_dispatch};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use x11rb::protocol::xproto::{CLIENT_MESSAGE_EVENT, EventMask};

#[test]
fn frame_encoding_preserves_negative_origins_and_decorations() {
    let target = Rect::new(-1920, 0, 800, 600).unwrap();
    let encoded = controller::encode_frame_request(
        target,
        ewmh::FrameShape {
            decorations: FrameExtents::new(2, 2, 24, 2),
            client_side: None,
        },
    )
    .unwrap();
    assert_eq!(encoded.x, Some(-1920));
    assert_eq!(encoded.y, Some(0));
    assert_eq!(encoded.width, Some(796));
    assert_eq!(encoded.height, Some(574));
}

#[test]
fn frame_encoding_sends_client_side_shadows_outside_the_tile() {
    let target = Rect::new(-1920, 0, 800, 600).unwrap();
    let encoded = controller::encode_frame_request(
        target,
        ewmh::FrameShape {
            decorations: FrameExtents::default(),
            client_side: Some(FrameExtents::new(51, 51, 40, 62)),
        },
    )
    .unwrap();
    assert_eq!(encoded.x, Some(-1971));
    assert_eq!(encoded.y, Some(-40));
    assert_eq!(encoded.width, Some(902));
    assert_eq!(encoded.height, Some(702));
}

#[test]
fn minimize_request_is_a_root_change_state_message_with_iconic_state() {
    // ICCCM 4.1.4: WM_CHANGE_STATE goes to the root window with the
    // SubstructureRedirect | SubstructureNotify mask; the client window is
    // carried in `window` and data[0] holds the requested WM_STATE (IconicState = 3).
    let (root, window, wm_change_state) = (0x0999, 0x1234, 0x0200);
    let dispatch = ewmh::change_state_dispatch(root, window, wm_change_state);

    assert_eq!(dispatch.destination, root);
    assert_eq!(
        dispatch.event_mask,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY
    );

    let event = &dispatch.event;
    assert_eq!(event.response_type, CLIENT_MESSAGE_EVENT);
    assert_eq!(event.format, 32);
    assert_eq!(event.window, window);
    assert_eq!(event.type_, wm_change_state);
    assert_eq!(event.data.as_data32()[0], ewmh::ICONIC_STATE);
    assert_eq!(ewmh::ICONIC_STATE, 3);
    assert_eq!(event.data.as_data32()[1..5], [0, 0, 0, 0]);
}

#[test]
fn throw_dispatch_targets_root_with_redirect_mask_and_net_wm_desktop_atom() {
    let dispatch =
        workspace_throw_dispatch(0x99, WindowId::new(0x5678), 105, WorkspaceId::new(3)).unwrap();

    // EWMH: root-window SendEvent with SubstructureRedirect|SubstructureNotify,
    // xfwm4-4.20.0 `src/events.c:1913` handles `_NET_WM_DESKTOP` (format 32).
    assert_eq!(dispatch.destination, 0x99);
    assert_eq!(
        dispatch.event_mask,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY
    );
    assert_eq!(dispatch.event.window, 0x5678);
    assert_eq!(dispatch.event.type_, 105);
    assert_eq!(dispatch.event.format, 32);
    assert_eq!(dispatch.event.data.as_data32(), [3, 2, 0, 0, 0]);
}

#[test]
fn throw_dispatch_rejects_window_ids_outside_the_x11_range() {
    assert!(
        workspace_throw_dispatch(1, WindowId::new(u64::MAX), 105, WorkspaceId::new(0)).is_err()
    );
}

#[test]
fn sticky_dispatch_targets_root_with_all_desktops_when_marking_sticky() {
    let dispatch =
        window_sticky_dispatch(0x99, WindowId::new(0x5678), 105, true, WorkspaceId::new(3))
            .unwrap();

    assert_eq!(dispatch.destination, 0x99);
    assert_eq!(
        dispatch.event_mask,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY
    );
    assert_eq!(dispatch.event.window, 0x5678);
    assert_eq!(dispatch.event.type_, 105);
    assert_eq!(dispatch.event.format, 32);
    assert_eq!(
        dispatch.event.data.as_data32(),
        [ewmh::ALL_DESKTOPS, 2, 0, 0, 0]
    );
}

#[test]
fn sticky_dispatch_targets_current_workspace_when_unsticking() {
    let dispatch =
        window_sticky_dispatch(0x99, WindowId::new(0x5678), 105, false, WorkspaceId::new(3))
            .unwrap();

    assert_eq!(dispatch.destination, 0x99);
    assert_eq!(
        dispatch.event_mask,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY
    );
    assert_eq!(dispatch.event.window, 0x5678);
    assert_eq!(dispatch.event.type_, 105);
    assert_eq!(dispatch.event.format, 32);
    assert_eq!(dispatch.event.data.as_data32(), [3, 2, 0, 0, 0]);
}

#[test]
fn sticky_dispatch_rejects_window_ids_outside_the_x11_range() {
    assert!(
        window_sticky_dispatch(1, WindowId::new(u64::MAX), 105, true, WorkspaceId::new(0)).is_err()
    );
}

#[test]
fn fullscreen_dispatch_targets_root_with_add_or_remove_of_the_fullscreen_atom() {
    // EWMH 1.3 `_NET_WM_STATE` client message: data32 carries the action
    // (1 = ADD, 0 = REMOVE), the `_NET_WM_STATE_FULLSCREEN` atom, no second
    // atom, and source indication 2 (a pager/tool); delivery is the root
    // window with SubstructureRedirect|SubstructureNotify, the only message
    // xfwm4 honors (`src/events.c:1913-1941`).
    let (root, window, net_wm_state, fullscreen) = (0x0999, 0x1234, 0x0200, 0x0201);
    for (enable, action) in [(true, 1), (false, 0)] {
        let dispatch = ewmh::fullscreen_dispatch(root, window, net_wm_state, fullscreen, enable);

        assert_eq!(dispatch.destination, root);
        assert_eq!(
            dispatch.event_mask,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY
        );

        let event = &dispatch.event;
        assert_eq!(event.response_type, CLIENT_MESSAGE_EVENT);
        assert_eq!(event.format, 32);
        assert_eq!(event.window, window);
        assert_eq!(event.type_, net_wm_state);
        assert_eq!(event.data.as_data32(), [action, fullscreen, 0, 2, 0]);
    }
}
#[test]
fn decorated_frames_wrap_the_client_and_keep_the_target_origin() {
    let shape = ewmh::FrameShape {
        decorations: FrameExtents::new(2, 2, 24, 2),
        client_side: None,
    };
    let client = Rect::new(102, 124, 796, 574).unwrap();
    let frame = Rect::new(100, 100, 800, 600).unwrap();
    assert_eq!(shape.frame_of(client), Some(frame));
    assert_eq!(shape.client_of(frame), Some(client));
    // NorthWestGravity: the outer origin is sent, the client size follows.
    assert_eq!(shape.request(frame), Some((100, 100, 796, 574)));
}

#[test]
fn client_side_decorated_frames_exclude_the_invisible_shadow() {
    // A GTK4 window without server decorations and a 51px shadow, as
    // observed on xfwm4 4.20.0 (`_NET_FRAME_EXTENTS = 0,0,0,0`).
    let shape = ewmh::FrameShape {
        decorations: FrameExtents::default(),
        client_side: Some(FrameExtents::new(51, 51, 51, 51)),
    };
    let client = Rect::new(-51, -51, 1062, 841).unwrap();
    let visible = Rect::new(0, 0, 960, 739).unwrap();
    assert_eq!(shape.frame_of(client), Some(visible));
    assert_eq!(shape.client_of(visible), Some(client));
    // The shadow goes outside the tile, so the visible edge lands on it.
    assert_eq!(shape.request(visible), Some((-51, -51, 1062, 841)));
    // A tile smaller than nothing cannot be encoded.
    assert_eq!(
        ewmh::FrameShape {
            decorations: FrameExtents::new(10, 10, 10, 10),
            client_side: None,
        }
        .request(Rect::new(0, 0, 20, 20).unwrap()),
        None
    );
}

#[test]
fn net_wm_desktop_client_message_format() {
    let event = ewmh::build_net_wm_desktop_client_message(0x5678, 0x1234, 3);
    assert_eq!(event.response_type, CLIENT_MESSAGE_EVENT);
    assert_eq!(event.format, 32);
    assert_eq!(event.window, 0x5678);
    assert_eq!(event.type_, 0x1234);
    assert_eq!(event.data.as_data32()[0], 3);
    assert_eq!(event.data.as_data32()[1], 2);
    assert_eq!(event.data.as_data32()[2..5], [0, 0, 0]);
}
