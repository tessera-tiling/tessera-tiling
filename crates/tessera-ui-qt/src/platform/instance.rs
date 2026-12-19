// SPDX-License-Identifier: GPL-3.0-or-later
//! One running Tessera per user session: the Qt provider owns `app.tesseratiling.Tessera` on the
//! session bus and serves `org.freedesktop.Application` there, as `GApplication` does for the
//! GTK providers. A second launch finds the name taken, asks the first to activate (or to run
//! an action) and exits.
//!
//! The service answers on zbus's own thread; what it is asked travels through a queue and
//! a self-pipe to the Qt thread, where the runtime runs it (`Inbox`, `Instance::watch`).

use std::collections::{HashMap, VecDeque};
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex, PoisonError};

use tessera_ui::application::{
    InstanceClaim, SingleInstanceError, SingleInstanceGuard, SingleInstancePort,
};
use zbus::OwnedVariant;

use crate::platform::wake::{self, Drain, Waker};

/// The bus name and object path of the application (`tessera_ui::APPLICATION_ID`).
const OBJECT_PATH: &str = "/app/tesseratiling/Tessera";
const INTERFACE: &str = "org.freedesktop.Application";

/// What the other process asked for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Request {
    /// Bring the window up (a second launch).
    Activate,
    /// Run the named action (`preferences`, a tray command).
    Action(String),
}

/// The requests the bus thread took, and the pipe that wakes the Qt thread.
struct Inbox {
    queue: Mutex<VecDeque<Request>>,
    wake: Waker,
}

impl Inbox {
    fn push(&self, request: Request) {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(request);
        self.wake.wake();
    }

    fn take(&self) -> Vec<Request> {
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect()
    }
}

/// `org.freedesktop.Application`: every call is queued for the Qt thread.
struct Service(Arc<Inbox>);

#[zbus::interface(name = "org.freedesktop.Application")]
impl Service {
    fn activate(&self, _platform_data: HashMap<String, OwnedVariant>) {
        self.0.push(Request::Activate);
    }

    fn open(&self, _uris: Vec<String>, _platform_data: HashMap<String, OwnedVariant>) {
        self.0.push(Request::Activate);
    }

    fn activate_action(
        &self,
        name: String,
        _parameter: Vec<OwnedVariant>,
        _platform_data: HashMap<String, OwnedVariant>,
    ) {
        self.0.push(Request::Action(name));
    }
}

/// The first process: it owns the name and serves it until dropped.
pub struct Instance {
    _connection: zbus::Connection,
    inbox: Arc<Inbox>,
    reader: Option<OwnedFd>,
}

impl SingleInstanceGuard for Instance {
    fn is_primary(&self) -> bool {
        true
    }
}

/// [`SingleInstancePort`] claiming `org.freedesktop.Application` on the session bus.
#[derive(Clone, Copy, Debug)]
pub struct QtSingleInstancePort {
    bus_name: &'static str,
}

impl QtSingleInstancePort {
    /// Creates a port claiming `bus_name` on the session bus.
    #[must_use]
    pub const fn new(bus_name: &'static str) -> Self {
        Self { bus_name }
    }
}

impl Default for QtSingleInstancePort {
    fn default() -> Self {
        Self::new(tessera_ui::APPLICATION_ID)
    }
}

impl SingleInstancePort for QtSingleInstancePort {
    fn acquire(&self) -> Result<InstanceClaim, SingleInstanceError> {
        match claim(self.bus_name) {
            Ok(Claim::Primary(instance)) => Ok(InstanceClaim::Primary(Box::new(instance))),
            Ok(Claim::Remote) => Ok(InstanceClaim::AlreadyRunning),
            Err(InstanceError::Socket(error)) => Err(SingleInstanceError::Io(error)),
            Err(InstanceError::Bus(error)) => {
                Err(SingleInstanceError::Io(std::io::Error::other(error)))
            }
        }
    }
}

/// What claiming the name found.
pub enum Claim {
    /// This process is the application.
    Primary(Instance),
    /// Another process already is.
    Remote,
}

/// Why claiming or reaching the application name failed.
#[derive(Debug, thiserror::Error)]
pub enum InstanceError {
    /// The wake socket pair could not be created or configured.
    #[error("{0}")]
    Socket(#[source] std::io::Error),
    /// The session bus refused or failed the call.
    #[error("{0}")]
    Bus(#[source] zbus::Error),
}

/// Claims `name` on the session bus and serves the application interface there.
pub fn claim(name: &'static str) -> Result<Claim, InstanceError> {
    let (writer, reader) = wake::pipe().map_err(InstanceError::Socket)?;
    let inbox = Arc::new(Inbox {
        queue: Mutex::new(VecDeque::new()),
        wake: writer,
    });
    let service = Service(Arc::clone(&inbox));
    // Neither flag of zbus's defaults: a peer owning the name is never replaced, nor can it be
    // replaced by one that starts later.
    let built = zbus::block_on(async move {
        zbus::connection::Builder::session()
            .allow_name_replacements(false)
            .replace_existing_names(false)
            .name(name)
            .serve_at(OBJECT_PATH, service)
            .build()
            .await
    });
    match built {
        Ok(connection) => Ok(Claim::Primary(Instance {
            _connection: connection,
            inbox,
            reader: Some(reader),
        })),
        Err(zbus::Error::NameTaken) => Ok(Claim::Remote),
        Err(error) => Err(InstanceError::Bus(error)),
    }
}

impl Instance {
    /// The descriptor the Qt loop watches and the function that drains it: the requests taken
    /// since the last call. `None` after the first call.
    pub fn wake(&mut self) -> Option<(OwnedFd, impl FnMut() -> Vec<Request> + use<>)> {
        let reader = self.reader.take()?;
        let mut drain = Drain::of(&reader).ok()?;
        let inbox = Arc::clone(&self.inbox);
        let take = move || {
            drain.drain();
            inbox.take()
        };
        Some((reader, take))
    }
}

/// Asks the process that owns `name` to activate.
pub fn activate_remote(name: &str) -> Result<(), InstanceError> {
    let name = name.to_owned();
    zbus::block_on(async move {
        let platform_data = HashMap::<&str, zbus::Variant<'_>>::new();
        zbus::Connection::session()
            .await?
            .call_method(
                Some(name),
                OBJECT_PATH,
                Some(INTERFACE),
                "Activate",
                &(platform_data,),
            )
            .await
            .map(|_| ())
    })
    .map_err(InstanceError::Bus)
}

/// Asks the process that owns `name` to run the action `action`.
pub fn activate_action_remote(name: &str, action: &str) -> Result<(), InstanceError> {
    let (name, action) = (name.to_owned(), action.to_owned());
    zbus::block_on(async move {
        let parameter = Vec::<zbus::Variant<'_>>::new();
        let platform_data = HashMap::<&str, zbus::Variant<'_>>::new();
        zbus::Connection::session()
            .await?
            .call_method(
                Some(name),
                OBJECT_PATH,
                Some(INTERFACE),
                "ActivateAction",
                &(action, parameter, platform_data),
            )
            .await
            .map(|_| ())
    })
    .map_err(InstanceError::Bus)
}
