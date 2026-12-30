// SPDX-License-Identifier: GPL-3.0-or-later
//! Process ownership for the isolated macOS Smoke controller.
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use objc2_app_kit::NSRunningApplication;
use tempfile::TempDir;
use tessera_backend_macos::client::{AxClient, SystemAxClient};

const WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);

fn error(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

fn owned_pids(executable: &Path) -> io::Result<Vec<u32>> {
    let output = Command::new("/bin/ps").args(["-axo", "pid="]).output()?;
    if !output.status.success() {
        return Err(error("cannot enumerate processes"));
    }
    let client = SystemAxClient::default();
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .filter(|pid| {
            client
                .executable_path(*pid)
                .is_some_and(|path| matches_executable(executable, Path::new(&path)))
        })
        .collect())
}

struct OwnedProcess {
    executable: PathBuf,
    root: Option<TempDir>,
}

impl OwnedProcess {
    fn stop(&self) -> bool {
        let Ok(pids) = owned_pids(&self.executable) else {
            return false;
        };
        for pid in &pids {
            if owned_pids(&self.executable).is_ok_and(|pids| pids.contains(pid)) {
                if let Some(app) =
                    NSRunningApplication::runningApplicationWithProcessIdentifier(*pid as i32)
                {
                    app.terminate();
                } else {
                    let _ = Command::new("/bin/kill")
                        .args(["-TERM", &pid.to_string()])
                        .status();
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match owned_pids(&self.executable) {
                Ok(pids) if pids.is_empty() => return true,
                Ok(pids) if Instant::now() >= deadline => {
                    for pid in pids {
                        if owned_pids(&self.executable).is_ok_and(|current| current.contains(&pid))
                        {
                            let _ = Command::new("/bin/kill")
                                .args(["-KILL", &pid.to_string()])
                                .status();
                        }
                    }
                    break;
                }
                Ok(_) => std::thread::sleep(POLL),
                Err(_) => return false,
            }
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match owned_pids(&self.executable) {
                Ok(pids) if pids.is_empty() => return true,
                Ok(_) if Instant::now() < deadline => std::thread::sleep(POLL),
                _ => return false,
            }
        }
    }
}

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        if !self.stop()
            && let Some(root) = self.root.take()
        {
            eprintln!(
                "could not confirm Smoke process exit; preserved {}",
                root.keep().display()
            );
        }
    }
}

/// A signed Smoke controller with private directories and exact-path process ownership.
pub struct MacSmokeController {
    owner: OwnedProcess,
    home: PathBuf,
    opener: Child,
    identified: bool,
}

fn isolated(command: &mut Command, home: &Path) {
    command
        .env("HOME", home)
        .env("CFFIXED_USER_HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("TMPDIR", home.join("tmp"))
        .env("TESSERA_LANG", "en");
}

fn open_bundle(
    bundle: &Path,
    home: &Path,
    args: &[&str],
    stdout: &Path,
    stderr: &Path,
) -> io::Result<Child> {
    let mut command = Command::new("/usr/bin/open");
    command
        .args(["-n", "-g", "-W", "--stdout"])
        .arg(stdout)
        .arg("--stderr")
        .arg(stderr);
    for (key, value) in [
        ("HOME", home.to_path_buf()),
        ("CFFIXED_USER_HOME", home.to_path_buf()),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_DATA_HOME", home.join(".local/share")),
        ("XDG_STATE_HOME", home.join(".local/state")),
        ("TMPDIR", home.join("tmp")),
    ] {
        let mut entry = std::ffi::OsString::from(format!("{key}="));
        entry.push(value);
        command.arg("--env").arg(entry);
    }
    command
        .args(["--env", "TESSERA_LANG=en"])
        .arg(bundle)
        .arg("--args")
        .args(args);
    command.spawn()
}

fn wait_child(child: &mut Child, deadline: Instant) -> io::Result<()> {
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(error(format!("open failed: {status}")))
            };
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error("open timed out"));
        }
        std::thread::sleep(POLL);
    }
}

impl MacSmokeController {
    /// Copies and launches an already signed Smoke bundle after verifying its Accessibility grant.
    pub fn start(source: &Path, config: &str) -> io::Result<Self> {
        let root = tempfile::Builder::new()
            .prefix("tessera-controller-")
            .tempdir_in("/tmp")?;
        let bundle = root.path().join("Tessera.app");
        if !Command::new("/bin/cp")
            .arg("-R")
            .arg(source)
            .arg(&bundle)
            .status()?
            .success()
        {
            return Err(error("cannot copy Smoke bundle"));
        }
        let signature = Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "--deep"])
            .arg(&bundle)
            .status()?;
        let info = Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleIdentifier", "raw"])
            .arg(bundle.join("Contents/Info.plist"))
            .output()?;
        let identity = Command::new("/usr/bin/codesign")
            .args(["-dv", "--verbose=2"])
            .arg(&bundle)
            .output()?;
        if !signature.success()
            || !info.status.success()
            || String::from_utf8_lossy(&info.stdout).trim() != "app.tesseratiling.Smoke"
            || !String::from_utf8_lossy(&identity.stderr)
                .contains("Authority=Tessera Local Signing")
        {
            return Err(error(
                "the bundle is not signed as the approved Smoke application",
            ));
        }
        let home = root.path().join("home");
        for folder in [".config/tessera", ".local/share", ".local/state", "tmp"] {
            std::fs::create_dir_all(home.join(folder))?;
        }
        std::fs::write(home.join(".config/tessera/tessera.yml"), config)?;
        let executable = bundle.join("Contents/MacOS/tessera").canonicalize()?;
        let mut owner = OwnedProcess {
            executable,
            root: Some(root),
        };
        let stdout = home.join("debug.stdout");
        let stderr = home.join("debug.stderr");
        let mut debug = open_bundle(&bundle, &home, &["--debug-info"], &stdout, &stderr)?;
        if let Err(error) = wait_child(&mut debug, Instant::now() + WAIT) {
            let _ = owner.stop();
            if let Some(root) = owner.root.take() {
                eprintln!(
                    "Smoke debug launch was not confirmed stopped; preserved {}",
                    root.keep().display()
                );
            }
            return Err(error);
        }
        if !std::fs::read_to_string(stdout)?
            .lines()
            .any(|line| line.trim() == "accessibility: trusted")
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the copied Smoke bundle has no Accessibility grant",
            ));
        }
        let opener = open_bundle(
            &bundle,
            &home,
            &["--autostart", "--tiling-enabled"],
            &home.join("controller.stdout"),
            &home.join("controller.stderr"),
        )?;
        let mut controller = Self {
            owner,
            home,
            opener,
            identified: false,
        };
        let deadline = Instant::now() + WAIT;
        loop {
            if !owned_pids(&controller.owner.executable)?.is_empty() {
                controller.identified = true;
                if controller
                    .command()
                    .args(["do", "enable-tiling"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()?
                    .success()
                {
                    return Ok(controller);
                }
            }
            if let Some(status) = controller.opener.try_wait()? {
                return Err(error(format!(
                    "Smoke controller exited before answering: {status}"
                )));
            }
            if Instant::now() >= deadline {
                return Err(error("Smoke controller did not answer"));
            }
            std::thread::sleep(POLL);
        }
    }

    /// A CLI command with the controller's executable and isolated environment.
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.owner.executable);
        isolated(&mut command, &self.home);
        command
    }
}

impl Drop for MacSmokeController {
    fn drop(&mut self) {
        if self.identified {
            let _ = self.owner.stop();
        }
        let _ = self.opener.kill();
        let _ = self.opener.wait();
        if !self.identified {
            let _ = self.owner.stop();
            if let Some(root) = self.owner.root.take() {
                eprintln!(
                    "Smoke launch was not identified; preserved {}",
                    root.keep().display()
                );
            }
        }
    }
}

fn matches_executable(expected: &Path, observed: &Path) -> bool {
    expected == observed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_bundles_with_the_same_executable_name_are_not_the_same_process() {
        let own = Path::new("/tmp/own/Tessera.app/Contents/MacOS/tessera");
        let other = Path::new("/Applications/Tessera.app/Contents/MacOS/tessera");
        assert!(matches_executable(own, own));
        assert!(!matches_executable(own, other));
    }

    #[test]
    fn panic_stops_only_the_owned_executable() {
        struct Children(Vec<Child>);
        impl Drop for Children {
            fn drop(&mut self) {
                for child in &mut self.0 {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
        let own_root = tempfile::tempdir().unwrap();
        let foreign_root = tempfile::tempdir().unwrap();
        let own = own_root.path().join("sleep");
        let foreign = foreign_root.path().join("sleep");
        std::fs::copy("/bin/sleep", &own).unwrap();
        std::fs::copy("/bin/sleep", &foreign).unwrap();
        let own = own.canonicalize().unwrap();
        let foreign = foreign.canonicalize().unwrap();
        let mut children = Children(vec![
            Command::new(&own).arg("60").spawn().unwrap(),
            Command::new(&foreign).arg("60").spawn().unwrap(),
        ]);
        let own_pid = children.0[0].id();
        let foreign_pid = children.0[1].id();
        let deadline = Instant::now() + WAIT;
        while !owned_pids(&own).unwrap().contains(&own_pid) {
            assert!(Instant::now() < deadline, "owned child was not found");
            std::thread::sleep(POLL);
        }
        assert!(!owned_pids(&own).unwrap().contains(&foreign_pid));
        let result = std::panic::catch_unwind(|| {
            let _guard = OwnedProcess {
                executable: own,
                root: Some(own_root),
            };
            panic!("exercise cleanup");
        });
        assert!(result.is_err());
        assert!(
            children.0[0].try_wait().unwrap().is_some(),
            "owned child survived"
        );
        assert!(
            children.0[1].try_wait().unwrap().is_none(),
            "foreign child was stopped"
        );
    }
}
