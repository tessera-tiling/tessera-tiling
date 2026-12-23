// SPDX-License-Identifier: GPL-3.0-or-later
//! Tells the running KWin script that a new Tessera has started.
//!
//! A KWin script only calls out, so nothing can call it. After a crash it keeps the session of the
//! process that is gone until
//! [`SESSION_LIVENESS`](tessera_backend::timing::SESSION_LIVENESS) ends or it has an event to
//! report: this process refuses the event, and the script then looks for a new session. The
//! shortcuts that the script registered give it such an event. No shortcut acts, because this
//! process has registered none yet.

/// The names of the shortcuts that the script registers start with this.
const SHORTCUT_PREFIX: &str = "tessera:";

/// Triggers each shortcut of the script once, and answers how many there are. Call it only before
/// the script has a session with this process. Blocks until KWin has answered.
pub fn wake_script(bus: &zbus::Connection) -> Result<usize, zbus::Error> {
    futures_lite::future::block_on(async {
        let kwin = zbus::Proxy::new(
            bus,
            "org.kde.kglobalaccel",
            "/component/kwin",
            "org.kde.kglobalaccel.Component",
        )
        .await?;
        let mut names: Vec<String> = kwin.call("shortcutNames", &()).await?;
        names.retain(|name| name.starts_with(SHORTCUT_PREFIX));
        for name in &names {
            let _: () = kwin.call("invokeShortcut", &(name,)).await?;
        }
        Ok(names.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};

    struct FakeShortcuts {
        names: Vec<String>,
        invoked: Arc<Mutex<Vec<String>>>,
    }

    #[zbus::interface(name = "org.kde.kglobalaccel.Component")]
    impl FakeShortcuts {
        #[zbus(name = "shortcutNames")]
        fn shortcut_names(&self) -> Vec<String> {
            self.names.clone()
        }

        #[zbus(name = "invokeShortcut")]
        fn invoke_shortcut(&self, name: String) {
            self.invoked.lock().unwrap().push(name);
        }
    }

    #[test]
    fn only_the_shortcuts_of_the_script_are_triggered() {
        let invoked = Arc::new(Mutex::new(Vec::new()));
        let shortcuts = FakeShortcuts {
            names: ["Window Close", "tessera:Meta+J", "tessera:Meta+K"]
                .map(str::to_owned)
                .to_vec(),
            invoked: Arc::clone(&invoked),
        };
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (_kwin, bus) = futures_lite::future::block_on(async {
            let kwin = zbus::connection::Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .unwrap()
                .p2p()
                .serve_at("/component/kwin", shortcuts)
                .unwrap()
                .build();
            let bus = zbus::connection::Builder::unix_stream(ours).p2p().build();
            futures_lite::future::try_zip(kwin, bus).await.unwrap()
        });

        assert_eq!(wake_script(&bus).unwrap(), 2);
        assert_eq!(
            *invoked.lock().unwrap(),
            ["tessera:Meta+J", "tessera:Meta+K"]
        );
    }
}
