// SPDX-License-Identifier: GPL-3.0-or-later
//! What the windows of this process tell a screen reader. `NoticeEvents` hears live regions only;
//! the window says a moved row and an opened page with a UI Automation notification.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation5, IUIAutomationElement, IUIAutomationEventHandler,
    IUIAutomationEventHandler_Impl, IUIAutomationNotificationEventHandler,
    IUIAutomationNotificationEventHandler_Impl, NotificationKind, NotificationProcessing,
    TreeScope_Subtree, UIA_EVENT_ID, UIA_LiveRegionChangedEventId,
};
use windows::core::{BSTR, Ref, Result};

use super::uia::pump_for;

/// How long nothing is said before a sentence counts as the last one.
const QUIET: Duration = Duration::from_millis(700);

struct Heard(Sender<String>);

windows::core::implement_decl! {
    impl Heard as Heard_Impl: [IUIAutomationEventHandler, IUIAutomationNotificationEventHandler]
}

impl Heard {
    fn own(sender: &Ref<IUIAutomationElement>) -> Result<Option<IUIAutomationElement>> {
        let element = sender.ok()?;
        // SAFETY: a plain read of the live element that raised the event.
        let process = unsafe { element.CurrentProcessId()? };
        Ok((process as u32 == std::process::id()).then(|| element.clone()))
    }

    fn say(&self, text: &BSTR) {
        let text = text.display().to_string();
        if !text.trim().is_empty() {
            // The test may have ended while the event was on its way.
            let _ = self.0.send(text);
        }
    }
}

impl IUIAutomationEventHandler_Impl for Heard_Impl {
    fn HandleAutomationEvent(
        &self,
        sender: Ref<IUIAutomationElement>,
        _event: UIA_EVENT_ID,
    ) -> Result<()> {
        if let Some(element) = Heard::own(&sender)? {
            // SAFETY: a plain read of the live element that raised the event.
            self.say(&unsafe { element.CurrentName()? });
        }
        Ok(())
    }
}

impl IUIAutomationNotificationEventHandler_Impl for Heard_Impl {
    fn HandleNotificationEvent(
        &self,
        sender: Ref<IUIAutomationElement>,
        _kind: NotificationKind,
        _processing: NotificationProcessing,
        text: &BSTR,
        _activity: &BSTR,
    ) -> Result<()> {
        if Heard::own(&sender)?.is_some() {
            self.say(text);
        }
        Ok(())
    }
}

/// Hears this process from a thread of its own until it is dropped.
pub struct Spoken {
    texts: Receiver<String>,
    stop: Option<Sender<()>>,
    listener: Option<JoinHandle<()>>,
}

impl Spoken {
    /// Returns when Windows has taken the listener.
    pub fn listen() -> Self {
        let (say, texts) = channel();
        let (stop, stopped) = channel::<()>();
        let (ready, started) = channel();
        let listener = std::thread::spawn(move || {
            // SAFETY: COM starts on this fresh thread and the handlers are removed on it.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .expect("a fresh thread joins the multithreaded COM apartment");
                let automation: IUIAutomation5 =
                    CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                        .expect("UI Automation");
                let desktop = automation.GetRootElement().expect("the desktop");
                let live: IUIAutomationEventHandler = Heard(say.clone()).into();
                let notices: IUIAutomationNotificationEventHandler = Heard(say).into();
                automation
                    .AddAutomationEventHandler(
                        UIA_LiveRegionChangedEventId,
                        &desktop,
                        TreeScope_Subtree,
                        None,
                        &live,
                    )
                    .expect("live regions are heard");
                automation
                    .AddNotificationEventHandler(&desktop, TreeScope_Subtree, None, &notices)
                    .expect("notifications are heard");
                let _ = ready.send(());
                let _ = stopped.recv();
                let _ = automation.RemoveAllEventHandlers();
            }
        });
        let end = Instant::now() + Duration::from_secs(20);
        while started.try_recv().is_err() {
            assert!(Instant::now() < end, "no listener for the announcements");
            assert!(!listener.is_finished(), "the listener ended");
            pump_for(Duration::from_millis(20));
        }
        Self {
            texts,
            stop: Some(stop),
            listener: Some(listener),
        }
    }

    /// Everything said since the last call, once nothing more comes.
    pub fn texts(&self) -> Vec<String> {
        let mut said = Vec::new();
        let mut last = Instant::now();
        let deadline = last + Duration::from_secs(20);
        while last.elapsed() < QUIET {
            pump_for(Duration::from_millis(20));
            while let Ok(text) = self.texts.try_recv() {
                assert!(
                    Instant::now() < deadline,
                    "the announcements never became quiet"
                );
                said.push(text);
                last = Instant::now();
            }
        }
        said
    }
}

impl Drop for Spoken {
    fn drop(&mut self) {
        self.stop = None;
        // Windows may call the window while it removes a handler: this thread keeps answering.
        if let Some(listener) = self.listener.take() {
            while !listener.is_finished() {
                pump_for(Duration::from_millis(20));
            }
        }
    }
}
