// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::{
    geometry::{Insets, Rect},
    observed::{InitialFrame, matching_frame},
};
fn r(x: i32, w: u32) -> Rect {
    Rect::new(x, 10, w, 50).unwrap()
}
#[test]
fn target_keeps_partial_frames_and_fits_missing_monitors() {
    let screens = [(r(-200, 100), r(-200, 100)), (r(0, 100), r(0, 90))];
    for (frame, want) in [
        (r(10, 50), r(10, 50)),
        (r(-10, 50), r(-10, 50)),
        (r(200, 50), r(40, 50)),
        (r(200, 150), r(0, 90)),
    ] {
        assert_eq!(
            InitialFrame {
                frame,
                extents: None
            }
            .target(None, screens),
            want
        );
    }
    assert_eq!(
        InitialFrame {
            frame: r(10, 50),
            extents: Some(Insets {
                left: 5,
                right: 0,
                top: 0,
                bottom: 0
            })
        }
        .target(Some(Insets::default()), screens),
        r(15, 45)
    );
}
#[test]
fn matches_in_order_without_reusing_a_claim() {
    let mut rows = vec![
        ("b", r(1, 20), 0),
        ("a", r(2, 20), 1),
        ("a", r(1, 20), 2),
        ("a", r(1, 20), 3),
    ];
    for expected in [Some(2), Some(3), None] {
        let i = matching_frame("a", r(1, 20), rows.iter().map(|&(a, f, _)| (a, f)));
        assert_eq!(i.map(|i| rows.remove(i).2), expected);
    }
}
#[test]
fn record_once_until_forgotten() {
    use tessera_core::{OutputId, Session, WorkspaceId, layout::WindowId, observed::Window};
    let id = WindowId::new(1);
    let mut w = Window::new(id, OutputId::new(0), WorkspaceId::new(1));
    w.observed.frame = Some(r(1, 20));
    w.record_first_frame();
    w.observed.frame = Some(r(2, 20));
    w.record_first_frame();
    let mut s = Session::default();
    s.windows.insert(id, w);
    s.record_first_frame(id);
    assert_eq!(
        s.window_mut(id)
            .unwrap()
            .model
            .initial
            .take()
            .unwrap()
            .frame,
        r(1, 20)
    );
    s.record_first_frame(id);
    assert_eq!(s.window(id).unwrap().model.initial.unwrap().frame, r(2, 20));
}
