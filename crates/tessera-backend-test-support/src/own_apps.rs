// SPDX-License-Identifier: GPL-3.0-or-later
//! Applications a live test starts for itself on the desktop of a person: it runs only while
//! nobody else uses them, and it stops only the processes it started.

use std::ffi::OsStr;
use std::process::{Child, Command};

/// Why a live test must not start: one of `names` already runs, so its windows and documents
/// belong to somebody else. An answer that cannot be read refuses too.
#[must_use]
pub fn refusal(names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        let found = Command::new("pgrep").args(["-x", name]).output();
        match found.map(|out| out.status.code()) {
            Ok(Some(1)) => None,
            Ok(Some(0)) => Some(format!("{name} is running and this test did not start it")),
            other => Some(format!("cannot tell whether {name} is running: {other:?}")),
        }
    })
}

/// The processes a test started. Dropping it stops them and no other process.
#[derive(Default)]
pub struct OwnApps(Vec<Child>);

impl OwnApps {
    /// Starts `program` as a child, never through a launcher: the process id is then this
    /// test's own, also when the same application starts for another reason meanwhile.
    pub fn start(&mut self, program: impl AsRef<OsStr>, args: &[&OsStr]) -> u32 {
        let child = Command::new(program)
            .args(args)
            .spawn()
            .expect("the application of the test starts");
        let pid = child.id();
        self.0.push(child);
        pid
    }

    /// Whether process `pid` is one this test started.
    #[must_use]
    pub fn owns(&self, pid: Option<u32>) -> bool {
        self.0.iter().any(|child| Some(child.id()) == pid)
    }
}

impl Drop for OwnApps {
    fn drop(&mut self) {
        for child in &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(all(test, unix))]
mod live_test_window {
    use super::*;

    /// `sleep` under a name no other process has, as an application of the user.
    fn application(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::os::unix::fs::symlink("/bin/sleep", &path).expect("link");
        path
    }

    #[test]
    fn a_running_application_of_the_user_refuses_the_test_and_survives_its_clean_up() {
        let dir = std::env::temp_dir().join(format!("tessera-own-apps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        // The kernel keeps 15 characters of a process name on Linux.
        let name = format!("tsr{}", std::process::id());
        let program = application(&dir, &name);
        assert_eq!(refusal(&[&name]), None, "nothing runs yet");

        let mut user = Command::new(&program).arg("60").spawn().expect("user");
        let mut own = OwnApps::default();
        let mine = own.start(&program, &[OsStr::new("60")]);
        assert!(own.owns(Some(mine)));
        assert!(!own.owns(Some(user.id())));
        assert!(!own.owns(None));
        let refused = refusal(&["tessera-no-such-app", &name]);
        drop(own);

        let survived = user.try_wait().expect("status").is_none();
        let _ = user.kill();
        let _ = user.wait();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(refused.is_some_and(|reason| reason.contains(&name)));
        assert!(survived, "the clean-up stopped a process of the user");
    }
}
