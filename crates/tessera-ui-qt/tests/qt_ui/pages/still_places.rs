// SPDX-License-Identifier: GPL-3.0-or-later
//! A picture of the Layouts page arrives in a place that already has its size.

use std::sync::mpsc;
use std::time::Duration;

use tessera_ui::SectionId;
use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, wait_until_still};

/// The large picture, what stands around it, and the group under every picture of the page, which
/// moves when any of them changes its height.
const PLACES: [&str; 4] = [
    "layout-detail-preview",
    "layouts-detail",
    "layout-detail-heading",
    "layouts-behavior",
];

fn queue(job: impl FnOnce() + Send + 'static) {
    let queued = PictureQueue::shared().submit(PictureCancellation::default(), job, |_| {});
    assert!(queued.is_ok());
}

crate::support::qt_tests! {
    fn a_picture_and_its_neighbours_stand_still_when_it_arrives() {
        // Hold the only picture worker until the page without pictures is read. A test that fails
        // before that drops the sender, which frees the worker too.
        let (release, released) = mpsc::channel::<()>();
        queue(move || {
            let _ = released.recv();
        });
        let window = OpenWindow::builder().locale("en").open();
        window.show(SectionId::Layouts);
        wait_until_still(window.root);
        let places = || PLACES.map(|name| (name, window.root.item_rect(name)));
        let picture = PLACES[0];
        assert_eq!(window.text(picture, "ready"), "false");
        let empty = places();
        for (name, rect) in empty {
            let [_, _, width, height] = rect.unwrap_or_else(|| panic!("{name} is not shown"));
            assert!(width > 0.0 && height > 0.0, "{name} has no size: {width} x {height}");
        }

        release.send(()).expect("the worker waits");
        // A job behind the pictures: each of them is prepared when it runs.
        let (done, finished) = mpsc::channel();
        queue(move || {
            let _ = done.send(());
        });
        finished
            .recv_timeout(Duration::from_secs(30))
            .expect("the pictures are prepared");
        assert!(support::until(|| window.text(picture, "ready") == "true"));
        support::settle();
        assert_eq!(places(), empty);
    }
}
