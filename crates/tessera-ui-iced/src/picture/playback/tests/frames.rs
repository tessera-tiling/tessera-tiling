// SPDX-License-Identifier: GPL-3.0-or-later
//! Which frames a picture keeps and which it lets go.

use super::*;

#[test]
fn replacing_the_visible_frame_releases_the_old_frame() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Pixels {
        data: [u8; 4],
        drops: Arc<AtomicUsize>,
    }
    impl AsRef<[u8]> for Pixels {
        fn as_ref(&self) -> &[u8] {
            &self.data
        }
    }
    impl Drop for Pixels {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }
    let drops = Arc::new(AtomicUsize::new(0));
    let bytes = iced::advanced::graphics::core::Bytes::from_owner(Pixels {
        data: [1, 2, 3, 255],
        drops: Arc::clone(&drops),
    });
    let first = Image::from_rgba(1, 1, bytes);
    let retained = first.clone();
    let mut state = State {
        image: Some(first),
        ..State::default()
    };
    state.image = Some(Image::from_rgba(1, 1, vec![4, 5, 6, 255]));
    assert_eq!(
        drops.load(Ordering::SeqCst),
        0,
        "an external clone still owns the old bytes"
    );
    drop(retained);
    assert_eq!(
        drops.load(Ordering::SeqCst),
        1,
        "the adapter released its old frame"
    );
}

#[test]
fn discarding_future_frames_keeps_the_visible_image() {
    let budget = PictureBudget::new(8);
    let mut state = State::default();
    let visible = Image::from_rgba(1, 1, vec![1, 2, 3, 255]);
    state.image = Some(visible.clone());
    assert!(
        state
            .sender
            .send(Delivery::Ready {
                ticket: 1,
                image: Some((
                    PreparedImage {
                        image: Image::from_rgba(1, 1, vec![4, 5, 6, 255]),
                        reservation: budget.reserve(8).unwrap(),
                    },
                    0,
                    0,
                    0,
                    false,
                )),
            })
            .is_ok()
    );
    state.apply(
        0,
        PictureAction {
            discard_non_visible: true,
            ..PictureAction::default()
        },
    );
    assert!(budget.reserve(8).is_some());
    assert_eq!(state.image, Some(visible));
}
