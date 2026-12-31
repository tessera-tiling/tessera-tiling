// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use windows_reactor::test::{
    ComponentHost, ComponentServices, ComponentTimerRegistration, RecordingAdapter,
};
use windows_reactor::{Key, component};

#[derive(Default)]
struct Services {
    timers: AtomicUsize,
}

struct Timer;
impl ComponentTimerRegistration for Timer {
    fn cancel(&self) {}
}

impl ComponentServices for Services {
    fn spawn_background(&self, work: Box<dyn FnOnce() + Send>) {
        work();
    }

    fn set_timeout(
        &self,
        _: Duration,
        _: Box<dyn FnOnce() + Send>,
    ) -> Arc<dyn ComponentTimerRegistration> {
        self.timers.fetch_add(1, Ordering::SeqCst);
        Arc::new(Timer)
    }
}

fn input(reduced: bool) -> PictureInput {
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;
    let node = tessera_ui::preferences::pages::previews::sample_preview(
        &NodeId::root(Surface::Preferences),
        "animated",
        tessera_core::layout::LayoutId::Tall,
        &DrawnValues::DEFAULT,
        None,
        5,
        Some(tessera_core::layout::LayoutOptions::default()),
    );
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 32,
            height: 20,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    PictureInput {
        node,
        resolved: Rc::new(resolved),
        context: PictureContext {
            dark: false,
            high_contrast: false,
            size: (32.0, 20.0),
            playback: Playback::Still,
        },
        name: String::new(),
        reduced,
    }
}

fn finish_worker() {
    let (send, receive) = std::sync::mpsc::channel();
    assert!(
        PictureQueue::shared()
            .submit(
                PictureCancellation::default(),
                || (),
                move |_| {
                    let _ = send.send(());
                }
            )
            .is_ok(),
        "queue marker"
    );
    receive
        .recv_timeout(Duration::from_secs(20))
        .expect("worker marker");
}

fn mounted(reduced: bool, services: &Arc<Services>) -> ComponentHost<RecordingAdapter> {
    ComponentHost::mount_with_services(
        RecordingAdapter::default(),
        services.clone(),
        [component::<Picture>("picture", input(reduced))],
    )
}

/// The source and the opacity of each image that has a source.
fn drawn_images(
    host: &ComponentHost<RecordingAdapter>,
) -> Vec<(windows_reactor::ImageSource, f64)> {
    use windows_reactor::test::{ObjectType, PropertyId, PropertyValue};
    let graph = host.runtime().graph();
    graph
        .objects()
        .filter(|object| graph.kind(*object) == Some(ObjectType::Image))
        .filter_map(|object| {
            let properties = graph.properties(object)?;
            let find = |id| properties.iter().find(|property| property.id == id);
            match (
                &find(PropertyId::Source)?.value,
                &find(PropertyId::Opacity)?.value,
            ) {
                (PropertyValue::ImageSource(source), PropertyValue::F64(opacity)) => {
                    Some((source.clone(), *opacity))
                }
                _ => None,
            }
        })
        .collect()
}

/// The pixels of the still in the size of `input`, at the DPI of the system.
fn still_pixels() -> windows_reactor::ImageSource {
    let input = input(false);
    // SAFETY: this only queries the system DPI.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96);
    let physical = |dips: f64| (dips * f64::from(dpi) / 96.0).round() as u32;
    let (width, height) = (
        physical(input.context.size.0),
        physical(input.context.size.1),
    );
    let frame = PictureSource::of(&input.resolved)
        .artwork(input.context)
        .expect("the still");
    let bgra = crate::preferences::svg::artwork_bgra(&frame, width, height).expect("pixels");
    windows_reactor::ImageSource::pixels(PixelImage::new(width, height, bgra))
}

#[test]
fn an_empty_place_shows_its_first_picture_without_a_decode_and_the_next_one_when_it_opens() {
    let services = Arc::new(Services::default());
    let mut host = mounted(false, &services);
    assert!(drawn_images(&host).is_empty(), "nothing is prepared yet");
    finish_worker();
    host.drain(64);
    let still = still_pixels();
    assert!(
        drawn_images(&host) == [(still.clone(), 1.0)],
        "the still is drawn, in pixels, with no event from XAML"
    );
    // The first frame of the animation is a PNG again and stays behind until XAML opens it.
    let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let images = loop {
        let _ = sender.send(PictureMessage::Wake);
        host.drain(64);
        finish_worker();
        host.drain(64);
        let images = drawn_images(&host);
        if images.len() > 1 {
            break images;
        }
        assert!(
            images == [(still.clone(), 1.0)],
            "the still stays until a frame is due"
        );
        assert!(Instant::now() < deadline, "no frame became due");
    };
    assert_eq!(images.len(), 2, "the still and the frame that loads");
    for (source, opacity) in &images {
        assert_eq!(*opacity, f64::from(u8::from(*source == still)));
    }
    let _ = sender.send(PictureMessage::Opened(2));
    host.drain(64);
    let images = drawn_images(&host);
    assert!(
        images.len() == 1 && images[0].1 == 1.0 && images[0].0 != still,
        "the animation replaced the still"
    );
}

fn check_playback(reduced: bool) {
    let services = Arc::new(Services::default());
    let mut host = mounted(reduced, &services);
    let before_ready = services.timers.load(Ordering::SeqCst);
    finish_worker();
    host.drain(64);
    let after_still = services.timers.load(Ordering::SeqCst);
    assert_eq!(
        after_still - before_ready,
        usize::from(!reduced),
        "the still starts playback only with motion enabled"
    );
    let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
    let _ = sender.send(PictureMessage::Opened(2));
    host.drain(64);
    assert_eq!(
        services.timers.load(Ordering::SeqCst),
        after_still,
        "a stale ticket does not start playback"
    );
}

#[test]
fn playback_waits_for_slow_preparation() {
    check_playback(false);
}

#[test]
fn reduced_motion_keeps_the_still_without_a_timer() {
    check_playback(true);
}

/// Whether the place takes anything but its still in 5 s of the test clock, well past the 2.2 s
/// for which an animated picture holds it.
#[cfg(debug_assertions)]
fn leaves_the_still(reduced: bool) -> bool {
    let at = |now| {
        crate::platform::set_picture_time_for_native_test(None, now).expect("the test clock");
    };
    at(Some(0));
    let mut host = mounted(reduced, &Arc::new(Services::default()));
    finish_worker();
    host.drain(64);
    let still = [(still_pixels(), 1.0)];
    assert!(drawn_images(&host) == still, "the place opens on the still");
    let sender = host.sender::<Picture>(&Key::from("picture")).unwrap();
    let left = (0..=5_000).step_by(100).any(|now| {
        at(Some(now));
        let _ = sender.send(PictureMessage::Wake);
        host.drain(64);
        finish_worker();
        host.drain(64);
        drawn_images(&host) != still
    });
    at(None);
    left
}

#[cfg(debug_assertions)]
#[test]
fn only_reduced_motion_keeps_the_still_past_its_hold() {
    assert!(leaves_the_still(false), "the clock drives the animation");
    assert!(!leaves_the_still(true), "reduced motion left the still");
}
