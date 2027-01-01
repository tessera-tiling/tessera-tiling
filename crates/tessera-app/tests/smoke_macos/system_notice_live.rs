// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the answer to a system notice reaches the callback of the application, through the
//! AppKit loop and the notification delegate that the application itself starts with. Run it only
//! inside the signed `app.tesseratiling.Smoke` bundle, with no other copy of that bundle open: macOS
//! tells the two apart by the identifier alone. It never asks for a permission and removes only its
//! own notice.
//!
//! The offers and the receipt are those of a real session, unchanged, over the fake backend: no
//! window of the desktop is read or moved. `swap_offer_live` covers the windows.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use tessera_app_test_support::harness::{
    Fixture, Input, SCREEN_A, SCREEN_B, app_metadata, fixture_with, rect, snapshot, window,
};
use tessera_backend::facets::WindowMetadata;
use tessera_backend::{MinimumClientSize, WindowId};
use tessera_core::commands::Command;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, NoticeAction};
use tessera_ui::preferences::SwapAnswer;
use tessera_ui::toolkit::tray::notification_of;
use tessera_ui::tray::TrayAction;
use tessera_ui::{AppLifecycle, NativeNotificationBackend, NotificationAccess, Timers};
use tessera_ui_platform_macos::notification::UserNotificationCenterBackend;
use tessera_ui_test_support::macos::notification_center::{
    Cleanup, Press, System, Unseen, look, press, ran, stays_compact, whole_comparison,
};

/// How long the search for a target may take, and then how long an answer may take.
const LIMIT: Duration = Duration::from_secs(3);

/// The main thread only serves AppKit, as in the application. The scenario waits on its own thread.
/// Returns why the case could not be observed: that is UNRUN, never a pass.
pub(super) fn run() -> Option<String> {
    let adapter = Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    let quitter = Rc::clone(&adapter);
    let result = Rc::new(RefCell::new(None));
    let done = Rc::clone(&result);
    let mut scenario = None;
    adapter.every(
        Duration::from_millis(100),
        Box::new(move || {
            if !scenario
                .get_or_insert_with(|| std::thread::spawn(answers))
                .is_finished()
            {
                return true;
            }
            *done.borrow_mut() = scenario.take().map(std::thread::JoinHandle::join);
            quitter.quit();
            false
        }),
    );
    adapter.run(&[]);
    let ended = result.borrow_mut().take();
    match ended {
        Some(Ok(Ok(()))) => {
            println!("test result: ok. 1 passed; 0 failed");
            None
        }
        Some(Ok(Err(reason))) => Some(reason),
        Some(Err(panic)) => std::panic::resume_unwind(panic),
        None => panic!("the AppKit loop ended before the scenario"),
    }
}

fn answers() -> Result<(), String> {
    use SwapAnswer::{Apply, Dismiss, Undo};
    // Every notice exists before the first one is posted, so that a broken setup shows nothing.
    // Outside the bundle the case ends right after this, which checks the setup alone.
    let applied = Swap::refused("Check apply");
    let control = Swap::refused("Check control");
    let offer = Swap::refused("Check offer");
    let expansion = Swap::refused("Check expansion");
    let (apply, app) = (applied.offer.clone(), applied.app);
    let receipt = applied.receipt();
    let words = receipt.text.clone();
    let center = Center::new()?;

    // The buttons first: they prove that this program receives an answer at all.
    center.post(apply, app).button(Apply)?;
    center.post(receipt, &words).button(Undo)?;

    // The control is an offer with one change: its text answers. Without it the silence of the
    // unchanged offer would prove nothing.
    let mut answering = control.offer;
    answering.body_action = true;
    let control = center.post(answering, control.app);
    control.press(Press::Text, Some(Apply))?;
    match center.actions.recv_timeout(LIMIT) {
        Err(RecvTimeoutError::Timeout) => {
            return Err(
                "control: the buttons answer, but a press on a text that should answer brought \
                 nothing. Either macOS does not take this press for a click, or Tessera loses the \
                 answer of a text"
                    .into(),
            );
        }
        received => assert_eq!(
            received.as_ref(),
            Ok(&control.action(Apply).action),
            "control"
        ),
    }
    let offer = center.post(offer.offer, offer.app);
    offer.press(Press::Text, None)?;
    offer.silent_until(offer.until);

    // The expansion must neither answer nor use up the offer. An offer that it had applied would
    // send `Apply` before the answer to this press, and then nothing.
    let expansion = center.post(expansion.offer, expansion.app);
    expansion.expand()?;
    expansion.button(Dismiss)?;
    expansion.silent_until(Instant::now() + Duration::from_secs(1));
    Ok(())
}

/// A session that refused a swap and offers another layout for it.
struct Swap {
    session: Fixture,
    /// The application of its windows. The offer names it, which tells one notice from another.
    app: &'static str,
    offer: HudNotice,
}

impl Swap {
    /// Window 1 needs a column of its own on a monitor 800 pixels high.
    fn refused(app: &'static str) -> Self {
        let mut desk = snapshot();
        desk.screen = rect(0, 0, 2560, 800);
        desk.outputs[0].frame = Some(rect(0, 0, 1280, 800));
        desk.outputs[1].frame = Some(rect(1280, 0, 1280, 800));
        desk.windows = [(1, SCREEN_A), (2, SCREEN_A), (3, SCREEN_A), (4, SCREEN_B)]
            .map(|(id, output)| {
                let x = if output == SCREEN_A { 10 } else { 1290 };
                window(id, output, rect(x, 10, 640, 700))
            })
            .into();
        let mut session = fixture_with(
            "per-workspace-layouts: false\nlayouts: [tall, bsp, row]\n\
             independent-layouts-per-output: true\ntessera-output-layouts: { A: tall, B: row }\n",
            Some(desk),
        );
        for (id, height) in [(1, 700), (2, 300), (3, 300)] {
            session.shared.metadata.lock().unwrap().insert(
                WindowId::new(id),
                WindowMetadata {
                    minimum_size: Some(MinimumClientSize { width: 100, height }),
                    ..app_metadata(app, app, app)
                },
            );
        }
        *session.shared.apply_frames.lock().unwrap() = true;
        session.handle(Input::Start).expect("the session starts");
        ticks(&mut session);
        let refused = session.session.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }));
        assert!(refused.result.is_err(), "the swap does not fit");
        let offer = with_answer(refused.feedback, SwapAnswer::Apply);
        assert!(offer.text.contains(app), "no {app} in {:?}", offer.text);
        Self {
            session,
            app,
            offer,
        }
    }

    /// What the session posts once it receives the action of the first button.
    fn receipt(mut self) -> HudNotice {
        let apply = button_of(&self.offer, SwapAnswer::Apply).expect("an offer");
        let apply = Input::Tray(apply.action.clone());
        let mut said = self.session.session.handle(apply).feedback;
        said.extend(ticks(&mut self.session));
        with_answer(said, SwapAnswer::Undo)
    }
}

fn ticks(session: &mut Fixture) -> Vec<HudNotice> {
    let mut said = Vec::new();
    for _ in 0..12 {
        let handled = session.session.handle(Input::Tick);
        handled.result.expect("the session ticks");
        said.extend(handled.feedback);
    }
    said
}

fn button_of(notice: &HudNotice, wanted: SwapAnswer) -> Option<&NoticeAction> {
    let (first, second) = notice.actions.as_ref()?;
    std::iter::once(first).chain(second).find(
        |button| matches!(&button.action, TrayAction::AnswerSwap { answer, .. } if *answer == wanted),
    )
}

fn with_answer(said: Vec<HudNotice>, answer: SwapAnswer) -> HudNotice {
    said.into_iter()
        .find(|notice| button_of(notice, answer).is_some())
        .unwrap_or_else(|| panic!("the session posts no notice with {answer:?}"))
}

/// Posts through the shipped backend and receives every action that a notice runs.
struct Center {
    backend: UserNotificationCenterBackend,
    localizer: Localizer,
    ran: mpsc::Sender<TrayAction>,
    actions: mpsc::Receiver<TrayAction>,
    _cleanup: Cleanup<System>,
    _pictures: tempfile::TempDir,
}

impl Center {
    fn new() -> Result<Self, String> {
        if !tessera_ui_platform_macos::permission::accessibility_trusted() {
            return Err("this bundle has no Accessibility permission".into());
        }
        let pictures = tempfile::tempdir().expect("a private folder");
        let backend = UserNotificationCenterBackend::new(Arc::new(
            tessera_ui::application::UnsupportedOpener,
        ))
        .with_picture_directory(Some(pictures.path().join("pictures")));
        // Any other status could make the first post ask the person.
        let access = backend.access();
        if access != NotificationAccess::Granted {
            return Err(format!("this bundle may not show notices: {access:?}"));
        }
        let cleanup = Cleanup::claim(System)?;
        let (ran, actions) = mpsc::channel();
        Ok(Self {
            backend,
            localizer: Localizer::with_locale("en"),
            ran,
            actions,
            _cleanup: cleanup,
            _pictures: pictures,
        })
    }

    /// Posts `notice` as it is. Only this notice of the scenario says `mark`.
    fn post(&self, notice: HudNotice, mark: &str) -> Posted<'_> {
        let until =
            Instant::now() + tessera_ui::notification::native_notice_lifetime(notice.hold_longer);
        let ran = self.ran.clone();
        self.backend
            .post(
                &notification_of("Tessera", &notice),
                &self.localizer,
                Arc::new(move |action| {
                    let _ = ran.send(action);
                }),
            )
            .expect("Notification Center accepts the notice");
        Posted {
            center: self,
            notice,
            mark: mark.to_owned(),
            until,
        }
    }
}

/// One notice of the scenario. Its text names it and its actions carry the identity of its own
/// offer, so neither an older banner nor a late answer passes for it.
struct Posted<'a> {
    center: &'a Center,
    notice: HudNotice,
    mark: String,
    /// Tessera refuses every answer after its own deadline, which is never earlier than this.
    until: Instant,
}

impl Posted<'_> {
    fn action(&self, answer: SwapAnswer) -> &NoticeAction {
        button_of(&self.notice, answer)
            .unwrap_or_else(|| panic!("{}: no button for {answer:?}", self.mark))
    }

    /// Presses `target` of this notice once, early enough for an answer to still count. `brings` is
    /// the only action that the press may run.
    fn press(&self, target: Press<'_>, brings: Option<SwapAnswer>) -> Result<(), String> {
        let code = press(&self.mark, target, LIMIT)
            .map_err(|unseen| self.unrun(brings, Duration::ZERO, &unseen.to_string()))?;
        match ran(code) {
            Some(true) => {}
            Some(false) => panic!("{}: macOS refused the press ({})", self.mark, code.0),
            None => {
                let why = format!("macOS does not say whether it took the press ({})", code.0);
                return Err(self.unrun(brings, LIMIT, &why));
            }
        }
        if Instant::now() + LIMIT > self.until {
            let why = "the press came too late to be answered";
            return Err(self.unrun(brings, LIMIT, why));
        }
        Ok(())
    }

    /// Why the case ends without a verdict. An action that the press may not run is a failure even
    /// then, so after a press this waits for one.
    fn unrun(&self, brings: Option<SwapAnswer>, wait: Duration, why: &str) -> String {
        let allowed = brings.map(|answer| &self.action(answer).action);
        match self.center.actions.recv_timeout(wait) {
            Ok(action) if Some(&action) != allowed => {
                panic!("{}: {action:?} arrived, and {why}", self.mark)
            }
            _ => format!("{}: {why}", self.mark),
        }
    }

    /// Presses a button. Its action is the next one to arrive.
    fn button(&self, answer: SwapAnswer) -> Result<(), String> {
        let NoticeAction { label, action } = self.action(answer);
        let label = label.resolve(&self.center.localizer);
        self.press(Press::Button(&label), Some(answer))?;
        let received = self.center.actions.recv_timeout(LIMIT);
        assert_eq!(received.as_ref(), Ok(action), "{}: the answer", self.mark);
        Ok(())
    }

    /// Shows the whole comparison with the action of macOS. It has to be absent before and drawn
    /// after: that macOS took the press does not prove that the notice grew. Of a verified notice a
    /// missing or wrong picture is a failure. Only what was not seen is UNRUN.
    fn expand(&self) -> Result<(), String> {
        let unseen = |unseen: Unseen| match unseen {
            Unseen::NoTarget(_) => panic!("{}: the comparison: {unseen}", self.mark),
            _ => self.unrun(None, Duration::ZERO, &unseen.to_string()),
        };
        assert!(
            stays_compact(&self.mark, LIMIT).map_err(unseen)?,
            "{}: the notice shows the whole comparison before it expands",
            self.mark
        );
        self.press(Press::Expand, None)?;
        look(&self.mark, LIMIT, |drawn| {
            whole_comparison(drawn)?.then_some(())
        })
        .map_err(unseen)
    }

    /// No action arrives until `end`. A closed channel is not silence.
    fn silent_until(&self, end: Instant) {
        let left = end.saturating_duration_since(Instant::now());
        assert_eq!(
            self.center.actions.recv_timeout(left),
            Err(RecvTimeoutError::Timeout),
            "{}: nothing may answer",
            self.mark
        );
    }
}
