// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: a worker reads the window list, so the tick that reports a change of the displays has no
//! inventory yet. That is not the absence of a monitor.
use super::*;
use tessera_app_test_support::harness::{Decorated, ManualClock};
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendSlug, Probe, SessionDriver,
};

type Client = &'static MacOsAxFactory<MockAxClient>;

/// The tick that reports the displays never carries the inventory; the next one does.
struct Late(Client);
impl BackendFactory for Late {
    fn id(&self) -> BackendSlug {
        self.0.id()
    }
    fn probe(&self) -> Probe {
        self.0.probe()
    }
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let late = std::sync::Mutex::new(None);
        let driver = Decorated::new(self.0.open(probe)?).on_tick(move |inner| {
            let mut tick = inner.tick()?;
            let mut late = late.lock().unwrap();
            if tick.events.contains(&BackendEvent::OutputsChanged) {
                *late = tick.snapshot.take();
            } else if tick.snapshot.is_none() {
                tick.snapshot = late.take();
            }
            Ok(tick)
        });
        Ok(Box::new(driver))
    }
}

struct Mac {
    app: App,
    client: Client,
    clock: ManualClock,
    _dir: tempfile::TempDir,
}

impl Mac {
    /// Window 1 on the laptop screen, window 2 on the external monitor.
    fn docked() -> Self {
        let client: Client = Box::leak(Box::new(MacOsAxFactory::new(Arc::new(
            MockAxClient::observable(),
        ))));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "floating: ['*']\n").unwrap();
        client.client().set_displays(displays(true));
        for (id, x) in [(1, 100), (2, 2100)] {
            client.client().add_window(at(id, x));
        }
        let registry = BackendRegistry::new().register(Box::leak(Box::new(Late(client))));
        let (mut app, _) = App::load_with_registry(path, "en", &registry).unwrap();
        let clock = ManualClock::new();
        app.set_clock(Box::new(clock.clone()));
        let mut mac = Self {
            app,
            client,
            clock,
            _dir: dir,
        };
        mac.dock(true);
        mac
    }
    /// Ticks until the worker has nothing more to report.
    fn quiet(&mut self) {
        use rustix::event::{PollFd, PollFlags, Timespec, poll};
        let timeout = Timespec::try_from(Duration::from_millis(40)).unwrap();
        for _ in 0..50 {
            self.app.handle(Input::Tick).result.unwrap();
            let fd = self.app.wake_fd().expect("a wake descriptor");
            if poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&timeout)).unwrap() == 0 {
                break;
            }
        }
        self.app.handle(Input::Tick).result.unwrap();
    }
    fn settle(&mut self) {
        for _ in 0..6 {
            self.clock.advance(Duration::from_secs(1));
            self.client
                .client()
                .emit(AxNotification::ApplicationsChanged);
            self.quiet();
        }
    }
    fn reconfigure(&mut self, displays: Vec<AxDisplaySnapshot>) {
        self.client.client().set_displays(displays);
        self.client
            .client()
            .emit(AxNotification::DisplaysReconfigured);
        self.quiet();
    }
    fn dock(&mut self, docked: bool) {
        if !docked {
            self.client.client().add_window(at(2, 300));
        }
        self.reconfigure(displays(docked));
        self.settle();
    }
    /// The user moves window 1.
    fn place(&mut self, x: i32) {
        let window = at(1, x);
        let frame = window.frame;
        self.client.client().add_window(window);
        self.client
            .client()
            .emit(AxNotification::WindowMoved(WindowId::new(1), frame));
        self.quiet();
    }
    fn x(&self, id: u64) -> i32 {
        let window = self.client.client().window(WindowId::new(id)).unwrap();
        window.frame.x()
    }
}

fn displays(docked: bool) -> Vec<AxDisplaySnapshot> {
    let mut all = vec![display("lap", 0, 1920, 1080)];
    all.extend(docked.then(|| display("ext", 1920, 1920, 1080)));
    all
}

fn at(id: u64, x: i32) -> AxWindowSnapshot {
    AxWindowSnapshot {
        frame: Rect::new(x, 100, 800, 700).unwrap(),
        ..window(id)
    }
}

#[test]
fn an_undock_leaves_the_windows_of_the_laptop_screen_alone() {
    let mut mac = Mac::docked();
    mac.dock(false);
    assert_eq!(mac.x(1), 100);
    mac.dock(true);
    assert_eq!(mac.x(2), 2100, "the window of the monitor returns");
    mac.place(500);
    mac.settle();
    mac.settle();
    mac.dock(false);
    assert_eq!(mac.x(1), 500, "the laptop screen never went away");
}

/// Only the Dock changed its size. No monitor went away, so nothing waits and nothing returns.
#[test]
fn a_new_work_area_does_not_send_a_window_back() {
    let mut mac = Mac::docked();
    mac.place(500);
    mac.clock.advance(Duration::from_secs(1));
    mac.reconfigure(displays(true));
    mac.settle();
    assert_eq!(mac.x(1), 500);
}

/// No display at all is an inventory that does not exist, not one that is late.
#[test]
fn a_sleep_of_every_display_is_a_return() {
    let mut mac = Mac::docked();
    mac.settle();
    mac.reconfigure(Vec::new());
    mac.client.client().add_window(at(2, 300));
    mac.reconfigure(displays(true));
    mac.settle();
    assert_eq!(mac.x(2), 2100);
}
