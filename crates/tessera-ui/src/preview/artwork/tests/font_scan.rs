// SPDX-License-Identifier: GPL-3.0-or-later
//! What a picture with letters shows while the system fonts are read. The scan is one per process,
//! so each test needs a process of its own, as Nextest gives it.
use super::*;
use crate::toolkit::component::{NodeKind, PreviewFrame, TreeNode};
use crate::toolkit::factory::{Position, ResolvedNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::Rect;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use tessera_core::layout::LayoutId;
use tessera_ui_test_support::assert_eq;

const PATIENCE: Duration = Duration::from_secs(5);

/// A card of the Layouts page. The one of `Maximized` has "+1", "+2" and "+3" on it; the one of
/// `Tall` has no letter.
fn card(layout: LayoutId, cap_width: Option<f64>, reduced_motion: bool) -> PictureSpec {
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("card"),
        NodeKind::Preview,
    )
    .with_preview(PreviewFrame {
        layout: Some(layout),
        aspect: 0.625,
        cap_width,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    });
    let node = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 64,
            height: 40,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(DrawnValues::DEFAULT),
    );
    PictureSpec {
        source: PictureSource::of(&node),
        context: PictureContext {
            dark: false,
            high_contrast: false,
            size: (64.0, 40.0),
            playback: Playback::Still,
        },
        pixels: (128, 80),
        reduced_motion,
        still_bytes: picture_preparation_bytes(128, 80, false),
        frame_bytes: picture_preparation_bytes(128, 80, false),
    }
}

fn still_card(layout: LayoutId) -> PictureSpec {
    card(layout, Some(64.0), true)
}

/// Asks the picture worker for a frame, as every toolkit does.
fn submit(
    queue: &PictureQueue,
    spec: &PictureSpec,
    playback: Playback,
) -> Receiver<Option<(Frame, Thumbnail)>> {
    let (send, receive) = channel();
    let spec = spec.clone();
    let accepted = queue
        .submit(
            PictureCancellation::default(),
            move || {
                let frame = spec.source.artwork(PictureContext {
                    playback,
                    ..spec.context
                })?;
                let pixels = frame.raster(spec.pixels.0, spec.pixels.1)?;
                Some((frame, pixels))
            },
            move |result| {
                let _ = send.send(result.flatten());
            },
        )
        .is_ok();
    assert!(accepted, "the queue has room");
    receive
}

/// One picture place with a worker of its own.
struct Place {
    player: PicturePlayer,
    queue: PictureQueue,
    now: u128,
    action: PictureAction,
}

impl Place {
    fn open(spec: PictureSpec) -> Self {
        let mut place = Self {
            player: PicturePlayer::default(),
            queue: PictureQueue::new(4),
            now: 0,
            action: PictureAction::default(),
        };
        place.show(true);
        place.send(PictureEvent::Input(Box::new(spec)));
        place
    }

    fn send(&mut self, event: PictureEvent) {
        self.action = self.player.event(self.now, event);
    }

    fn show(&mut self, visible: bool) {
        self.send(PictureEvent::Visibility {
            visible,
            attached: true,
        });
    }

    /// Lets the wait that the player asked for pass and returns its length.
    fn wake(&mut self) -> u64 {
        let wait = self.action.wake_ms.expect("the place goes on by itself");
        self.now += u128::from(wait);
        self.send(PictureEvent::Wake);
        wait
    }

    /// Prepares the frame that the player asked for and returns what the place shows then.
    fn prepare(&mut self) -> Thumbnail {
        let (ticket, playback) = self.action.prepare.expect("a frame is asked for");
        let spec = self.player.spec().expect("a picture").clone();
        let (frame, pixels) = submit(&self.queue, &spec, playback)
            .recv_timeout(PATIENCE)
            .expect("the picture waits for the font scan")
            .expect("the picture is drawn");
        self.send(PictureEvent::Prepared {
            ticket,
            duration_ms: frame.duration_ms,
            loop_ms: frame.loop_ms,
            frame_ms: frame.frame_ms,
            letters_pending: frame.letters_pending,
        });
        assert_eq!(self.action.show, Some(playback));
        pixels
    }
}

/// Starts the scan of a new window and holds it.
fn hold_the_scan() -> Sender<()> {
    let release = gate_font_scan_for_test();
    load_artwork_fonts();
    release
}

/// Returns when the scan has ended, well or not.
fn end_of_the_scan() -> std::thread::Result<()> {
    FONT_PRELOAD
        .lock()
        .expect("the preload lock")
        .take()
        .expect("the scan was started")
        .join()
}

fn let_the_scan_end(release: &Sender<()>) {
    release.send(()).expect("the scan is held");
    end_of_the_scan().expect("the font scan");
}

/// The picture of `spec` with its letters, and with letters that nobody can see. Needs the fonts.
fn with_and_without_letters(spec: &PictureSpec) -> [Thumbnail; 2] {
    let frame = spec.source.artwork(spec.context).expect("a picture");
    assert!(frame.svg().contains("<text "), "the picture has letters");
    let hidden = frame
        .svg()
        .replace("<text ", r#"<text visibility="hidden" "#);
    let (width, height) = spec.pixels;
    [frame.svg(), &hidden].map(|svg| Frame::raster_svg(svg, width, height).expect("pixels"))
}

fn assert_same(shown: &Thumbnail, wanted: &Thumbnail, what: &str) {
    assert_eq!(
        (shown.width, shown.height),
        (wanted.width, wanted.height),
        "{what}"
    );
    assert!(shown.rgba == wanted.rgba, "{what}: other pixels");
}

#[test]
fn a_picture_with_letters_does_not_wait_for_the_font_scan() {
    let _held = hold_the_scan();
    let queue = PictureQueue::new(4);
    let pictures = [LayoutId::Maximized, LayoutId::Tall]
        .map(|layout| submit(&queue, &still_card(layout), Playback::Still));
    let arrived = pictures.map(|picture| matches!(picture.recv_timeout(PATIENCE), Ok(Some(_))));
    assert_eq!(arrived, [true, true], "with letters, and the one behind it");
}

#[test]
fn letters_come_after_the_font_scan_once_and_without_motion() {
    let release = hold_the_scan();
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    let first = place.prepare();
    for _ in 0..30 {
        let wait = place.wake();
        assert!(wait >= 50, "a place at rest wakes after {wait} ms");
        assert_eq!(place.action.prepare, None, "nothing new can be drawn yet");
    }
    let_the_scan_end(&release);
    place.wake();
    assert_eq!(
        place.action.prepare.map(|(_, playback)| playback),
        Some(Playback::Still)
    );
    let last = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");

    let [complete, without] = with_and_without_letters(&spec);
    assert!(complete.rgba != without.rgba, "the letters can be seen");
    assert_same(&first, &without, "only the letters are missing at first");
    assert_same(&last, &complete, "the letters arrive");
}

#[test]
fn a_scan_that_starts_after_the_request_does_not_lose_the_letters() {
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    assert!(place.action.prepare.is_some(), "asked before the scan");
    let release = hold_the_scan();
    place.prepare();
    let_the_scan_end(&release);
    place.wake();
    let last = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert_same(
        &last,
        &with_and_without_letters(&spec)[0],
        "the letters arrive",
    );
}

#[test]
fn a_scan_that_ends_between_the_request_and_the_job_needs_one_still() {
    let release = hold_the_scan();
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    assert!(place.action.prepare.is_some(), "asked during the scan");
    let_the_scan_end(&release);
    let only = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert_same(
        &only,
        &with_and_without_letters(&spec)[0],
        "the letters are there",
    );
}

#[test]
fn a_hidden_picture_waits_for_nothing_and_has_its_letters_when_it_is_shown_again() {
    let release = hold_the_scan();
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    place.prepare();
    place.show(false);
    assert_eq!((place.action.prepare, place.action.wake_ms), (None, None));
    place.now += 1000;
    place.send(PictureEvent::Wake);
    assert_eq!(place.action, PictureAction::default(), "a late timer");
    let_the_scan_end(&release);
    place.show(true);
    let shown = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert_same(
        &shown,
        &with_and_without_letters(&spec)[0],
        "the letters are there",
    );
}

#[test]
fn an_occluded_picture_waits_for_nothing_and_has_its_letters_when_it_can_be_seen() {
    let release = hold_the_scan();
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    place.send(PictureEvent::Occlusion { visible: false });
    place.prepare();
    assert_eq!(place.action.wake_ms, None, "nobody sees the place");
    let_the_scan_end(&release);
    place.send(PictureEvent::Occlusion { visible: true });
    let shown = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert_same(
        &shown,
        &with_and_without_letters(&spec)[0],
        "the letters are there",
    );
}

#[test]
fn a_scan_whose_thread_cannot_start_loses_no_letters() {
    scan_fonts(|_| Err(std::io::Error::other("no thread is left")));
    let spec = still_card(LayoutId::Maximized);
    let mut place = Place::open(spec.clone());
    let only = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert_same(
        &only,
        &with_and_without_letters(&spec)[0],
        "the letters are there",
    );
}

#[test]
fn an_animated_picture_goes_on_during_the_font_scan() {
    let _held = hold_the_scan();
    let mut place = Place::open(card(LayoutId::Maximized, None, false));
    place.prepare();
    place.wake();
    assert!(
        matches!(place.action.prepare, Some((_, Playback::At(_)))),
        "{:?}",
        place.action
    );
    place.prepare();
}

/// The lines about the first frame and the letters that `run` logs, in order.
fn logged_steps(run: impl FnOnce()) -> Vec<&'static str> {
    let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = std::sync::Arc::clone(&lines);
    let subscriber = tessera_ui_test_support::first_frame::subscriber(move |line| {
        sink.lock().unwrap().push(line.to_owned());
    });
    tracing::subscriber::with_default(subscriber, run);
    let lines = lines.lock().unwrap();
    lines
        .iter()
        .filter_map(|line| {
            [FIRST_FRAME, WITHOUT_LETTERS, LETTERS]
                .into_iter()
                .find(|step| line.starts_with("first-frame ") && line.contains(step))
        })
        .collect()
}

const FIRST_FRAME: &str = " message=picture first frame ";
const WITHOUT_LETTERS: &str = " diagnostic=without_letters ";
const LETTERS: &str = " diagnostic=letters ";

#[test]
fn the_log_tells_a_first_frame_without_letters_from_the_letters_that_follow() {
    let release = hold_the_scan();
    let steps = logged_steps(|| {
        let mut place = Place::open(still_card(LayoutId::Maximized));
        place.prepare();
        let_the_scan_end(&release);
        place.wake();
        place.prepare();
    });
    assert_eq!(steps, [WITHOUT_LETTERS, FIRST_FRAME, LETTERS]);
}

#[test]
fn the_log_has_no_letters_after_a_font_scan_that_fails() {
    let release = hold_the_scan();
    let steps = logged_steps(|| {
        let mut place = Place::open(still_card(LayoutId::Maximized));
        place.prepare();
        drop(release);
        assert!(end_of_the_scan().is_err(), "the scan fails");
        place.wake();
        place.prepare();
    });
    assert_eq!(steps, [WITHOUT_LETTERS, FIRST_FRAME]);
}

#[test]
fn the_log_does_not_give_the_letters_of_one_picture_to_the_next() {
    let _held = hold_the_scan();
    let steps = logged_steps(|| {
        let mut place = Place::open(still_card(LayoutId::Maximized));
        place.prepare();
        place.send(PictureEvent::Input(Box::new(still_card(LayoutId::Tall))));
        place.prepare();
    });
    assert_eq!(steps, [WITHOUT_LETTERS, FIRST_FRAME]);
}

#[test]
fn the_log_keeps_waiting_for_the_letters_of_a_picture_with_a_new_size() {
    let release = hold_the_scan();
    let steps = logged_steps(|| {
        let mut place = Place::open(still_card(LayoutId::Maximized));
        place.prepare();
        let_the_scan_end(&release);
        place.send(PictureEvent::Input(Box::new(PictureSpec {
            pixels: (64, 40),
            ..still_card(LayoutId::Maximized)
        })));
        place.prepare();
    });
    assert_eq!(steps, [WITHOUT_LETTERS, FIRST_FRAME, LETTERS]);
}

#[test]
fn a_font_scan_that_fails_leaves_the_picture_without_letters() {
    let release = hold_the_scan();
    let mut place = Place::open(still_card(LayoutId::Maximized));
    let first = place.prepare();
    drop(release);
    assert!(end_of_the_scan().is_err(), "the scan fails");
    place.wake();
    let last = place.prepare();
    assert_eq!(place.action.wake_ms, None, "the picture is final");
    assert!(!place.action.clear);
    assert_same(&last, &first, "the picture stays");
}
