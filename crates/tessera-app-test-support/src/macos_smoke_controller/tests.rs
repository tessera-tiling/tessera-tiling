// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn different_bundles_with_the_same_executable_name_are_not_the_same_process() {
    let own = Path::new("/tmp/own/Tessera.app/Contents/MacOS/tessera");
    let other = Path::new("/Applications/Tessera.app/Contents/MacOS/tessera");
    assert!(matches_executable(own, own));
    assert!(!matches_executable(own, other));
}

/// The file name of a copy of this test program, by which the copy knows that it is a child.
const CHILD: &str = "smoke-cleanup-child";

/// What a [`TestChild`] runs, and no test of its own: outside such a copy it does nothing.
#[test]
#[ignore = "the program of the children of the cleanup fixture"]
fn a_child_of_the_fixture_waits() {
    if std::env::current_exe().unwrap().file_name() == Some(CHILD.as_ref()) {
        std::thread::sleep(Duration::from_secs(60));
    }
}

/// A copy of this test program that only waits, stopped and reaped however the test ends. macOS
/// can kill a copy of a system tool such as `/bin/sleep` as soon as it runs.
struct TestChild {
    role: &'static str,
    executable: PathBuf,
    process: Child,
}

impl Drop for TestChild {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl TestChild {
    fn launch(role: &'static str, folder: &Path) -> Self {
        let copy = folder.join(CHILD);
        std::fs::copy(std::env::current_exe().unwrap(), &copy)
            .unwrap_or_else(|fault| panic!("launch: no copy for the {role} child: {fault}"));
        let executable = copy.canonicalize().unwrap();
        let process = Command::new(&executable)
            .args([
                "--ignored",
                "--exact",
                "macos_smoke_controller::tests::a_child_of_the_fixture_waits",
            ])
            .stdout(Stdio::null())
            .spawn()
            .unwrap_or_else(|fault| {
                panic!(
                    "launch: the {role} child {} did not start: {fault}",
                    executable.display()
                )
            });
        Self {
            role,
            executable,
            process,
        }
    }

    fn exit(&mut self) -> Option<std::process::ExitStatus> {
        self.process.try_wait().expect("the status of a test child")
    }

    fn describe(&mut self) -> String {
        let status = self
            .exit()
            .map_or_else(|| "running".to_owned(), |status| status.to_string());
        format!(
            "{} child: PID {}, {}, {status}",
            self.role,
            self.process.id(),
            self.executable.display()
        )
    }
}

/// A child for the guard to stop and one for it to leave alone.
struct Pair {
    owned: TestChild,
    foreign: TestChild,
    /// The processes under the owned path, which are those a guard stops, as last read.
    selected: Vec<u32>,
}

impl Pair {
    fn launch(owned: &Path, foreign: &Path) -> Self {
        Self {
            owned: TestChild::launch("owned", owned),
            foreign: TestChild::launch("foreign", foreign),
            selected: Vec::new(),
        }
    }

    fn report(&mut self, phase: &str, fault: &str) -> String {
        format!(
            "{phase}: {fault}; {}; {}; under the owned path: {:?}",
            self.owned.describe(),
            self.foreign.describe(),
            self.selected
        )
    }

    fn both_run(&mut self, phase: &str) -> Result<(), String> {
        let exited: Vec<_> = [&mut self.owned, &mut self.foreign]
            .into_iter()
            .filter_map(|child| child.exit().map(|_| child.role))
            .collect();
        if exited.is_empty() {
            return Ok(());
        }
        Err(self.report(phase, &format!("{} child exited", exited.join(" and "))))
    }

    /// Finds each child under its own executable, then checks that both still run: from here on,
    /// only an exit after the panic can be the work of the guard.
    fn identify(&mut self) -> Result<(), String> {
        let phase = "identification";
        let deadline = Instant::now() + WAIT;
        loop {
            self.selected = owned_pids(&self.owned.executable)
                .map_err(|fault| self.report(phase, &fault.to_string()))?;
            let foreign = owned_pids(&self.foreign.executable)
                .map_err(|fault| self.report(phase, &fault.to_string()))?;
            self.both_run(phase)?;
            if self.selected.contains(&self.foreign.process.id()) {
                return Err(self.report(phase, "the foreign child is under the owned path"));
            }
            if self.selected.contains(&self.owned.process.id())
                && foreign.contains(&self.foreign.process.id())
            {
                return self.both_run("before the panic");
            }
            if Instant::now() >= deadline {
                return Err(self.report(phase, "a child was not found under its path"));
            }
            std::thread::sleep(POLL);
        }
    }
}

#[test]
fn a_child_that_exits_before_the_panic_fails_the_setup() {
    for role in ["owned", "foreign"] {
        let owned_root = tempfile::tempdir().unwrap();
        let foreign_root = tempfile::tempdir().unwrap();
        let mut pair = Pair::launch(owned_root.path(), foreign_root.path());
        let child = if role == "owned" {
            &mut pair.owned
        } else {
            &mut pair.foreign
        };
        let _ = child.process.kill();
        let status = child.process.wait().unwrap();
        let identity = format!(
            "{role} child: PID {}, {}, {status}",
            child.process.id(),
            child.executable.display()
        );
        let fault = pair.identify().expect_err("the setup must fail");
        assert!(fault.starts_with("identification: "), "{fault}");
        assert!(fault.contains("child exited"), "{fault}");
        assert!(fault.contains(&identity), "{fault}");
    }
}

#[test]
fn panic_stops_only_the_owned_executable() {
    let owned_root = tempfile::tempdir().unwrap();
    let foreign_root = tempfile::tempdir().unwrap();
    let mut pair = Pair::launch(owned_root.path(), foreign_root.path());
    let executable = pair.owned.executable.clone();
    pair.identify().unwrap_or_else(|fault| panic!("{fault}"));
    let result = std::panic::catch_unwind(|| {
        let _guard = OwnedProcess {
            executable,
            root: Some(owned_root),
        };
        panic!("exercise cleanup");
    });
    assert!(result.is_err());
    assert!(
        pair.owned.exit().is_some(),
        "{}",
        pair.report("after the cleanup", "owned child survived")
    );
    assert!(
        pair.foreign.exit().is_none(),
        "{}",
        pair.report("after the cleanup", "foreign child was stopped")
    );
}
