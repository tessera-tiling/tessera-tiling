// SPDX-License-Identifier: GPL-3.0-or-later
//! What the loop does by itself. Each work that waits starts a turn, by a post or by the armed
//! timer, and without any the loop sleeps.

use std::cell::RefCell;
use std::rc::Rc;

use iced::futures::{StreamExt, stream};
use tessera_ui::application::ICED_FRAME;
use tessera_ui::hud::{Hud, HudNotice};

use super::*;

/// Sleeps as the loop does and runs the turns that a post or the armed timer starts, and no other,
/// until `done`.
fn turns_until(state: &mut State, shared: &Arc<Shared>, done: impl Fn(&State) -> bool) {
    turns_where(state, shared, None, done);
}

/// [`turns_until`] on a system that answers `minimized` when it is asked about a window. iced
/// redraws every window after a turn.
fn turns_where(
    state: &mut State,
    shared: &Arc<Shared>,
    minimized: Option<bool>,
    done: impl Fn(&State) -> bool,
) {
    let executor = iced::executor::Default::new().expect("an executor");
    let limit = Instant::now() + Duration::from_secs(5);
    while !done(state) {
        let at = due(state, shared).map_or(limit, |at| at.min(limit));
        let posts = shared.waker.clone().posts();
        let mut turn = stream::select(posts, crate::shell::turns::once_at(at)).boxed();
        executor.block_on(turn.next());
        assert!(Instant::now() < limit, "the loop sleeps over waiting work");
        let task = update(state, Message::Tick, shared);
        answer(state, shared, task, minimized);
        let windows: Vec<_> = state.panes.windows.keys().copied().collect();
        for window in windows {
            let _ = update(state, Message::Redrawn(window), shared);
        }
    }
}

/// Answers `minimized` to each question of `task`, and hands the loop the messages it gives.
pub(super) fn answer(
    state: &mut State,
    shared: &Arc<Shared>,
    task: iced::Task<Message>,
    minimized: Option<bool>,
) {
    use iced_runtime::Action;
    use iced_runtime::window::Action::GetMinimized;
    let Some(mut actions) = iced_runtime::task::into_stream(task) else {
        return;
    };
    let mut reported = Vec::new();
    iced::futures::executor::block_on(async {
        while let Some(action) = actions.next().await {
            match action {
                Action::Window(GetMinimized(_, reply)) => {
                    let _ = reply.send(minimized);
                }
                Action::Output(message @ Message::Minimized(..)) => reported.push(message),
                _ => {}
            }
        }
    });
    for message in reported {
        let _ = update(state, message, shared);
    }
}

/// Runs the turns that were asked for already.
pub(super) fn run_posts(state: &mut State, shared: &Arc<Shared>) {
    for _ in 0..10 {
        if !shared.waker.take() {
            return;
        }
        let _ = update(state, Message::Tick, shared);
    }
    panic!("the turns ask for each other");
}

fn due(state: &State, shared: &Shared) -> Option<Instant> {
    events::due(state, shared).map(|timer| timer.at)
}

fn long_ago() -> Instant {
    Instant::now()
        .checked_sub(Duration::from_secs(60))
        .expect("the machine runs for a minute")
}

fn click() -> accesskit::ActionRequest {
    accesskit::ActionRequest {
        action: accesskit::Action::Click,
        target_tree: accesskit::TreeId::ROOT,
        target_node: a11y::ROOT,
        data: None,
    }
}

/// The only card of `state`.
fn card(state: &mut State) -> &mut Slot {
    state.slots.values_mut().next().expect("a card shows")
}

/// Preferences are set up and closed, as in a daemon nobody uses.
#[test]
fn an_idle_daemon_sleeps() {
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::OpenWindows;
    let model = || tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    let runtime = crate::IcedRuntime::new(
        crate::runtime::IcedRenderer::Software,
        tessera_ui::hud::HudPlacement::Unsupported,
    );
    runtime.configure_preferences(
        model(),
        Rc::new(model),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    let mut state = State::default();
    let shared = &runtime.shared;
    run_posts(&mut state, shared);
    assert_eq!(due(&state, shared), None, "no work waits");

    // The page hears a report in the turn it starts.
    shared.report(PaneEvent::Closed(99));
    run_posts(&mut state, shared);
    assert!(shared.take_events().is_empty());
    assert_eq!(due(&state, shared), None);
}

#[test]
fn idle_wait_arms_only_due_work_and_preserves_posted_wakes() {
    let shared = Shared::new();
    let mut state = State::default();
    assert_eq!(due(&state, &shared), None);

    let ran = Rc::new(RefCell::new(Vec::new()));
    let note = |name: &'static str| {
        let ran = Rc::clone(&ran);
        move || ran.borrow_mut().push(name)
    };
    shared.once_after(Duration::from_millis(40), Box::new(note("later")));
    assert!(
        shared.waker.take(),
        "a sleeping loop arms the timer of a new callback"
    );
    let later = due(&state, &shared).expect("a callback waits");
    shared.once_after(Duration::from_millis(5), Box::new(note("sooner")));
    assert!(due(&state, &shared).is_some_and(|at| at < later));
    let beat = note("beat");
    let mut beats = 0;
    shared.every(
        Duration::from_millis(10),
        Box::new(move || {
            beat();
            beats += 1;
            beats < 2
        }),
    );
    let posted = note("posted");
    let (kept, trigger) = register_wake(
        &shared,
        Box::new(move || {
            posted();
            true
        }),
    );
    let cancelled = note("cancelled");
    let (registration, stale) = register_wake(
        &shared,
        Box::new(move || {
            cancelled();
            true
        }),
    );
    stale.trigger();
    drop(registration);
    stale.trigger();
    std::thread::spawn(move || trigger.trigger())
        .join()
        .expect("the post is made");

    turns_until(&mut state, &shared, |_| ran.borrow().len() >= 5);
    run_posts(&mut state, &shared);
    let ran = ran.borrow();
    let times = |name| ran.iter().filter(|run| **run == name).count();
    assert_eq!(
        ["posted", "sooner", "beat", "later", "cancelled"].map(times),
        [1, 1, 2, 1, 0],
        "{ran:?}"
    );
    assert_eq!(due(&state, &shared), None, "nothing is left to wait for");
    drop(kept);
}

/// The card, the guide, the windows, an assistive technology, the end of the program and a wake.
#[test]
fn every_post_starts_a_turn_from_any_thread() {
    type Post = Box<dyn Fn(&Shared) + Send>;
    let shared = Shared::new();
    let (kept, trigger) = register_wake(&shared, Box::new(|| true));
    let posts: [(&str, Post); 6] = [
        ("card", Box::new(|to| to.send(HudCommand::Destroy(1)))),
        ("guide", Box::new(|to| to.guide(None))),
        ("window", Box::new(|to| to.send_pane(PaneCommand::Close(1)))),
        (
            "assistive technology",
            Box::new(|to| to.send_action(window::Id::unique(), click())),
        ),
        ("quit", Box::new(Shared::request_quit)),
        ("wake", Box::new(move |_| trigger.trigger())),
    ];
    for (name, post) in posts {
        assert!(!shared.waker.take(), "{name}: nothing was posted yet");
        let to = Arc::clone(&shared);
        std::thread::spawn(move || post(&to))
            .join()
            .expect("the post is made");
        assert!(shared.waker.take(), "{name}");
    }
    drop(kept);
}

/// What a reader does in a window reaches the page without a timer.
#[test]
fn what_a_window_reports_starts_a_turn() {
    let shared = Shared::new();
    let mut state = State::default();
    state.panes.show(1, None, size(800., 600.), false, vec![]);
    let window = pane_window();
    state.panes.opened(1, window);
    for message in [
        Message::Hover(
            NodeId::root(tessera_ui::toolkit::id::Surface::Preferences),
            true,
        ),
        Message::Escape,
        Message::Undo,
        Message::Dark(true),
        Message::Resized(window, size(700., 500.)),
        Message::Closed(window),
    ] {
        let name = format!("{message:?}");
        let _ = update(&mut state, message, &shared);
        assert!(shared.waker.take(), "{name}");
        assert_eq!(shared.take_events().len(), 1, "{name}");
    }
}

#[test]
fn a_card_goes_away_by_itself() {
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    turns_until(&mut state, &runtime.shared, |state| !state.slots.is_empty());
    // Only now: a first turn slower than this would end the card before the test sees it.
    hud.set_timeout(Duration::from_millis(50));
    turns_until(&mut state, &runtime.shared, |state| state.slots.is_empty());
    run_posts(&mut state, &runtime.shared);
    assert_eq!(due(&state, &runtime.shared), None);
}

#[test]
fn a_card_fades_in_and_then_only_its_end_is_armed() {
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    run_posts(&mut state, &runtime.shared);
    let slot = card(&mut state);
    slot.view.reduced_motion = false;
    slot.shown = Instant::now();
    let end = slot.deadline;
    let frame = due(&state, &runtime.shared).expect("the fade needs frames");
    assert!(frame <= Instant::now() + ICED_FRAME);
    turns_until(&mut state, &runtime.shared, |state| {
        let slot = state.slots.values().next().expect("the card stays");
        !hud_draw::moves(&slot.view, slot.shown.elapsed())
    });
    assert_eq!(due(&state, &runtime.shared), end);
}

/// The system may not have named the window yet when the card opens.
#[test]
fn a_card_the_platform_did_not_dress_is_tried_again() {
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(8));
    hud.show(&Hud::tree(&HudNotice::told(Level::Info, "Work")));
    let mut state = State::default();
    run_posts(&mut state, &runtime.shared);
    let slot = card(&mut state);
    slot.attached = true;
    slot.shown = long_ago();
    let end = slot.deadline;
    state.dressed = false;
    let retry = due(&state, &runtime.shared).expect("the dress is tried again");
    assert!(retry <= Instant::now() + ICED_FRAME);
    state.dressed = true;
    assert_eq!(due(&state, &runtime.shared), end);
}

#[test]
fn the_pictures_of_a_swap_offer_arrive_by_themselves() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::HudPictureSource;
    let frames = |state: &State| {
        let slot = state.slots.values().next().expect("the card stays");
        let comparison = slot.view.comparison.as_ref().expect("two pictures");
        comparison.frames.as_ref().map(Arc::as_ptr)
    };
    let (runtime, hud) = hud_of_the_shell(Duration::from_secs(60));
    let mut notice = HudNotice::told(Level::Info, "Swap offer");
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Grid),
    ));
    hud.show(&Hud::tree(&notice));
    let mut state = State::default();
    run_posts(&mut state, &runtime.shared);
    // Past the fade and the comparison: no frame hides a worker that wakes nobody.
    let slot = card(&mut state);
    slot.shown = long_ago();
    let end = slot.deadline;
    let before = frames(&state);
    hud.place_within(Rect::new(0, 0, 430, 900).expect("a narrower work area"));
    turns_until(&mut state, &runtime.shared, |state| frames(state) != before);
    assert_eq!(due(&state, &runtime.shared), end);
}

/// A picture of a layout, which plays or stands still.
pub(super) fn picture(plays: bool) -> Item {
    Item {
        id: NodeId::root(tessera_ui::toolkit::id::Surface::Preferences).child("picture"),
        frame: (0, 0, 160, 100),
        widget: surface_draw::Widget::Picture(Box::new(crate::picture::Picture::sample(plays))),
        enabled: true,
        style: surface_draw::Style::default(),
        semantics: surface_draw::Semantics::default(),
    }
}

/// Opens a window with [`picture`] and runs the turns that its first request needs.
fn open_picture(state: &mut State, shared: &Arc<Shared>, plays: bool) -> window::Id {
    shared.send_pane(PaneCommand::Show {
        key: 1,
        parent: None,
        size: (400, 300),
        dark: false,
        items: vec![picture(plays)],
    });
    run_posts(state, shared);
    let window = state.panes.scenes[&1].window.expect("the window opens");
    let _ = update(state, Message::Rescaled(window, 1.0), shared);
    window
}

/// What the window of [`open_picture`] shows.
fn drawn(state: &State) -> Option<iced::widget::image::Handle> {
    let (.., (width, height), picture) = state.panes.pictures().next()?;
    picture.image(false, width, height)
}

#[test]
fn a_picture_of_a_window_is_prepared_and_played_by_itself() {
    for plays in [false, true] {
        let shared = Shared::new();
        let mut state = State::default();
        let window = open_picture(&mut state, &shared, plays);
        turns_until(&mut state, &shared, |state| drawn(state).is_some());
        if plays {
            let first = drawn(&state);
            turns_until(&mut state, &shared, |state| drawn(state) != first);
        } else {
            // The look at a running preparation ends with it: nothing is armed any more.
            turns_until(&mut state, &shared, |state| due(state, &shared).is_none());
        }
        a11y::adapter::detach(window);
    }
}

/// A minimized window holds its picture still and the loop sleeps. The picture plays on in a window
/// that only lost the focus, and on a system that cannot tell.
#[test]
fn a_picture_plays_until_its_window_is_minimized_and_again_when_it_is_restored() {
    let shared = Shared::new();
    let mut state = State::default();
    let window = open_picture(&mut state, &shared, true);
    turns_until(&mut state, &shared, |state| drawn(state).is_some());

    let task = update(&mut state, Message::Blur(window), &shared);
    answer(&mut state, &shared, task, Some(false));
    for minimized in [None, Some(false)] {
        let before = drawn(&state);
        turns_where(&mut state, &shared, minimized, |state| {
            drawn(state) != before
        });
    }

    turns_where(&mut state, &shared, Some(true), |state| {
        due(state, &shared).is_none()
    });
    run_posts(&mut state, &shared);
    assert_eq!(due(&state, &shared), None, "the loop sleeps");
    let still = drawn(&state);
    assert!(still.is_some(), "the still picture stays");

    let task = update(&mut state, Message::Focused(window), &shared);
    answer(&mut state, &shared, task, Some(false));
    plays_again(&mut state, &shared, still);
    a11y::adapter::detach(window);
}

/// Waits until the picture that was `still` moves. The first new picture is a still of its own.
fn plays_again(
    state: &mut State,
    shared: &Arc<Shared>,
    still: Option<iced::widget::image::Handle>,
) {
    turns_where(state, shared, Some(false), |state| drawn(state) != still);
    let fresh = drawn(state);
    turns_where(state, shared, Some(false), |state| drawn(state) != fresh);
}

/// Windows gives a minimized window no size, and restores it without the focus when the reader
/// works in another one.
#[test]
fn a_window_restored_without_the_focus_plays_its_picture_again() {
    let shared = Shared::new();
    let mut state = State::default();
    let window = open_picture(&mut state, &shared, true);
    turns_until(&mut state, &shared, |state| drawn(state).is_some());
    turns_where(&mut state, &shared, Some(true), |state| {
        due(state, &shared).is_none()
    });
    let still = drawn(&state);

    let task = update(
        &mut state,
        Message::Resized(window, size(400., 300.)),
        &shared,
    );
    answer(&mut state, &shared, task, Some(false));
    plays_again(&mut state, &shared, still);
    a11y::adapter::detach(window);
}
