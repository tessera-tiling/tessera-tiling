// SPDX-License-Identifier: GPL-3.0-or-later
//! Loads the KWin script again when Tessera starts.
//!
//! After a crash the script keeps the session of the process that is gone until
//! [`SESSION_LIVENESS`](tessera_backend::timing::SESSION_LIVENESS) ends. A script that KWin loads
//! anew says `Hello` at once.

use std::path::Path;
use std::time::Duration;

use async_io::Timer;

use crate::integrity::installed_main_js;
use crate::origin::KWIN_NAME;
use crate::protocol::SCRIPT_PLUGIN_ID;

const PATH: &str = "/Scripting";
const INTERFACE: &str = "org.kde.kwin.Scripting";
/// KWin refuses to load a script while the old one of the same name is still being removed.
const LOAD_ATTEMPTS: u32 = 20;
const LOAD_PAUSE: Duration = Duration::from_millis(50);

/// Loads the installed script again when KWin has it loaded, and answers whether it did. A script
/// that the user has not installed or not enabled stays as it is. Blocks until KWin has answered.
pub fn reload_loaded_script(bus: &zbus::Connection, data_home: &Path) -> Result<bool, zbus::Error> {
    futures_lite::future::block_on(reload(bus, data_home))
}

async fn reload(bus: &zbus::Connection, data_home: &Path) -> Result<bool, zbus::Error> {
    let main = installed_main_js(data_home);
    let Some(path) = main.to_str().filter(|_| main.is_file()) else {
        return Ok(false);
    };
    let kwin = zbus::Proxy::new(bus, KWIN_NAME, PATH, INTERFACE).await?;
    let loaded: bool = kwin.call("isScriptLoaded", &(SCRIPT_PLUGIN_ID,)).await?;
    if !loaded {
        return Ok(false);
    }
    let _: bool = kwin.call("unloadScript", &(SCRIPT_PLUGIN_ID,)).await?;
    for _ in 0..LOAD_ATTEMPTS {
        let id: i32 = kwin.call("loadScript", &(path, SCRIPT_PLUGIN_ID)).await?;
        if id >= 0 {
            break;
        }
        Timer::after(LOAD_PAUSE).await;
    }
    // Runs the loaded script. Without one, KWin loads the scripts that the user enabled.
    let _: () = kwin.call("start", &()).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::{Arc, Mutex};

    /// KWin's scripting object: refuses `refusals` loads, as KWin does while it removes a script.
    struct FakeScripting {
        loaded: bool,
        refusals: u32,
        calls: Arc<Mutex<Vec<String>>>,
    }

    #[zbus::interface(name = "org.kde.kwin.Scripting")]
    impl FakeScripting {
        #[zbus(name = "isScriptLoaded")]
        fn is_script_loaded(&self, _name: &str) -> bool {
            self.loaded
        }

        #[zbus(name = "unloadScript")]
        fn unload_script(&mut self, name: &str) -> bool {
            self.calls.lock().unwrap().push(format!("unload {name}"));
            true
        }

        #[zbus(name = "loadScript")]
        fn load_script(&mut self, _path: &str, name: &str) -> i32 {
            if self.refusals > 0 {
                self.refusals -= 1;
                return -1;
            }
            self.calls.lock().unwrap().push(format!("load {name}"));
            0
        }

        #[zbus(name = "start")]
        fn start(&self) {
            self.calls.lock().unwrap().push("start".to_owned());
        }
    }

    /// Runs the reload against a fake KWin; the calls that change something, and the answer.
    fn reloaded(installed: bool, loaded: bool, refusals: u32) -> (Vec<String>, bool) {
        let home = tempfile::tempdir().unwrap();
        if installed {
            let main = installed_main_js(home.path());
            std::fs::create_dir_all(main.parent().unwrap()).unwrap();
            std::fs::write(main, "").unwrap();
        }
        let calls = Arc::new(Mutex::new(Vec::new()));
        let scripting = FakeScripting {
            loaded,
            refusals,
            calls: Arc::clone(&calls),
        };
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (_kwin, bus) = futures_lite::future::block_on(async {
            let kwin = zbus::connection::Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .unwrap()
                .p2p()
                .serve_at(PATH, scripting)
                .unwrap()
                .build();
            let bus = zbus::connection::Builder::unix_stream(ours).p2p().build();
            futures_lite::future::try_zip(kwin, bus).await.unwrap()
        });
        let answer = reload_loaded_script(&bus, home.path()).unwrap();
        let calls = calls.lock().unwrap().clone();
        (calls, answer)
    }

    #[test]
    fn a_loaded_script_is_loaded_again() {
        let calls = vec![
            format!("unload {SCRIPT_PLUGIN_ID}"),
            format!("load {SCRIPT_PLUGIN_ID}"),
            "start".to_owned(),
        ];
        assert_eq!(reloaded(true, true, 0), (calls.clone(), true));
        assert_eq!(
            reloaded(true, true, 3),
            (calls, true),
            "KWin was still busy"
        );
    }

    #[test]
    fn a_script_that_is_not_loaded_or_not_installed_stays_as_it_is() {
        assert_eq!(reloaded(true, false, 0), (Vec::new(), false));
        assert_eq!(reloaded(false, true, 0), (Vec::new(), false));
    }
}
