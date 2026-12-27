// SPDX-License-Identifier: GPL-3.0-or-later
//! Tells the running KWin script that a new Tessera has started.
//!
//! A KWin script only calls out, so nothing can call it. After a crash it keeps the session of the
//! process that is gone until
//! [`SESSION_LIVENESS`](tessera_backend::timing::SESSION_LIVENESS) ends or it has an event to
//! report: this process refuses the event, and the script then looks for a new session. A shortcut
//! that the script registered gives it such an event.

use tessera_backend::facets::{KeyChord, ProtocolKeymap as _};

use crate::client::KWinIpcClient;
use crate::hotkeys::KwinKeymap;

impl KWinIpcClient {
    /// Triggers the shortcut of `chord` once, when the script has registered it and has no session
    /// with this process; answers whether it did. Blocks until KWin has answered.
    pub fn wake_script(
        &self,
        bus: &zbus::Connection,
        chord: &KeyChord,
    ) -> Result<bool, zbus::Error> {
        let keymap = KwinKeymap(self.layout());
        let Ok(sequence) = keymap.resolve(&keymap.form().chord(chord)) else {
            return Ok(false);
        };
        let name = format!("tessera:{sequence}");
        futures_lite::future::block_on(async {
            let kwin = zbus::Proxy::new(
                bus,
                "org.kde.kglobalaccel",
                "/component/kwin",
                "org.kde.kglobalaccel.Component",
            )
            .await?;
            let names: Vec<String> = kwin.call("shortcutNames", &()).await?;
            if !names.contains(&name) {
                return Ok(false);
            }
            {
                let mut state = self.shared.state();
                let has_session = state.session.is_some();
                let leaving = state.leaving;
                if !state.woken.begin_wake(has_session, leaving, sequence) {
                    return Ok(false);
                }
            }
            let _: () = kwin.call("invokeShortcut", &(name,)).await?;
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};
    use tessera_backend::facets::Modifiers;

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

    /// The shortcuts triggered by one wake with Alt+Shift+I while KWin lists `names`.
    fn triggered(names: &[&str]) -> Vec<String> {
        let invoked = Arc::new(Mutex::new(Vec::new()));
        let shortcuts = FakeShortcuts {
            names: names.iter().map(|name| (*name).to_owned()).collect(),
            invoked: Arc::clone(&invoked),
        };
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (_kwin, bus) = futures_lite::future::block_on(async {
            let kwin = zbus::connection::Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .p2p()
                .serve_at("/component/kwin", shortcuts)
                .build();
            let bus = zbus::connection::Builder::unix_stream(ours).p2p().build();
            futures_lite::future::try_zip(kwin, bus).await.unwrap()
        });
        let chord = KeyChord {
            key: "i".to_owned(),
            modifiers: Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::NONE
            },
        };
        let woken = KWinIpcClient::new().wake_script(&bus, &chord).unwrap();
        let invoked = invoked.lock().unwrap().clone();
        assert_eq!(woken, !invoked.is_empty());
        invoked
    }

    #[test]
    fn only_the_exact_shortcut_of_the_script_is_triggered_and_only_once() {
        assert_eq!(
            triggered(&[
                "Window Close",
                "Alt+Shift+I",
                "tessera:Alt+Shift+T",
                "tessera:Alt+Shift+I",
                "tessera:Alt+Shift+Ins",
            ]),
            ["tessera:Alt+Shift+I"]
        );
    }

    #[test]
    fn nothing_is_triggered_when_the_script_has_not_registered_the_shortcut() {
        assert!(triggered(&["Window Close", "tessera:Alt+Shift+T"]).is_empty());
    }

    #[test]
    fn leaving_suppresses_waking_even_when_kwin_lists_the_shortcut() {
        let invoked = Arc::new(Mutex::new(Vec::new()));
        let shortcuts = FakeShortcuts {
            names: vec!["tessera:Alt+Shift+I".to_owned()],
            invoked: Arc::clone(&invoked),
        };
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (_kwin, bus) = futures_lite::future::block_on(async {
            let kwin = zbus::connection::Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .p2p()
                .serve_at("/component/kwin", shortcuts)
                .build();
            let bus = zbus::connection::Builder::unix_stream(ours).p2p().build();
            futures_lite::future::try_zip(kwin, bus).await.unwrap()
        });
        let client = KWinIpcClient::new();
        client.shared.state().leaving = true;
        let chord = KeyChord {
            key: "i".to_owned(),
            modifiers: Modifiers {
                alt: true,
                shift: true,
                ..Modifiers::NONE
            },
        };
        assert!(!client.wake_script(&bus, &chord).unwrap());
        assert!(invoked.lock().unwrap().is_empty());
    }
}
