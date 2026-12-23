// SPDX-License-Identifier: Elastic-2.0
//! Mechanisms behind the `tessera_core::saved_session::Launcher` port: installed desktop
//! entries on Linux, bundle ids on macOS. A launch is never run through a shell.

#[cfg(target_os = "macos")]
pub use bundle::{BundleLauncher, ProcessRunner, SystemRunner};
#[cfg(target_os = "linux")]
pub use desktop_entry::DesktopEntryLauncher;

/// The launcher a restore starts missing applications with: installed desktop entries in the
/// XDG data folders with `PATH` on Linux, bundle ids on macOS, none elsewhere.
#[must_use]
pub fn session_launcher() -> std::rc::Rc<dyn tessera_core::saved_session::Launcher> {
    #[cfg(target_os = "linux")]
    {
        let program_path = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        std::rc::Rc::new(DesktopEntryLauncher::new(
            freedesktop_desktop_entry::default_paths().collect(),
            program_path,
        ))
    }
    #[cfg(target_os = "macos")]
    {
        std::rc::Rc::new(BundleLauncher::new(SystemRunner))
    }
    #[cfg(windows)]
    {
        std::rc::Rc::new(windows::WindowsLauncher(windows::System))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        std::rc::Rc::new(tessera_core::saved_session::UnsupportedLauncher)
    }
}

#[cfg(windows)]
pub mod windows;

/// Installed desktop entries in the XDG data folders.
#[cfg(target_os = "linux")]
mod desktop_entry {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use freedesktop_desktop_entry::unicase::Ascii;
    use freedesktop_desktop_entry::{DesktopEntry, Iter};
    use tessera_core::model::IdentityField;
    use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};

    /// The field codes an `Exec` line may carry: the file and URL lists a restore leaves empty,
    /// the icon, name and entry location the parser fills, and a literal `%`.
    const KNOWN_FIELD_CODES: &str = "fFuUick%";

    /// Resolves an application id or window class to an installed desktop entry.
    pub struct DesktopEntryLauncher {
        /// The `applications` folders in XDG precedence order, the user's first.
        applications: Vec<PathBuf>,
        /// Where a `TryExec` name without a slash is looked up.
        program_path: Vec<PathBuf>,
    }

    impl DesktopEntryLauncher {
        #[must_use]
        pub fn new(applications: Vec<PathBuf>, program_path: Vec<PathBuf>) -> Self {
            Self {
                applications,
                program_path,
            }
        }

        /// The visible entries, one per desktop file id, the first by precedence.
        fn entries(&self) -> Vec<DesktopEntry> {
            let mut seen = BTreeSet::new();
            Iter::new(self.applications.iter().cloned())
                .filter_map(|path| DesktopEntry::from_path(path, None::<&[&str]>).ok())
                .filter(|entry| seen.insert(entry.id().to_ascii_lowercase()))
                .filter(|entry| !entry.hidden() && !entry.no_display())
                .collect()
        }

        fn installed(&self, entry: &DesktopEntry) -> bool {
            let Some(program) = entry.try_exec() else {
                return true;
            };
            let executable = |path: PathBuf| {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(path)
                    .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            };
            if program.contains('/') {
                executable(PathBuf::from(program))
            } else {
                self.program_path
                    .iter()
                    .any(|dir| executable(dir.join(program)))
            }
        }
    }

    fn handle(entry: &DesktopEntry) -> Option<LaunchHandle> {
        if entry.dbus_activatable() {
            return Some(LaunchHandle::Activate(entry.id().to_owned()));
        }
        let exec = entry.exec()?;
        let literal_free = exec.replace("%%", "");
        if literal_free
            .split('%')
            .skip(1)
            .any(|rest| !rest.starts_with(|code| KNOWN_FIELD_CODES.contains(code)))
        {
            return None;
        }
        entry.parse_exec().ok().map(LaunchHandle::Command)
    }

    impl Launcher for DesktopEntryLauncher {
        fn resolve(&self, app: &AppKey) -> Resolution {
            if !matches!(app.field, IdentityField::AppId | IdentityField::WmClass)
                || app.value.eq_ignore_ascii_case(tessera_app::APPLICATION_ID)
            {
                return Resolution::NotFound;
            }
            let wanted = Ascii::new(app.value.as_str());
            let entries = self.entries();
            entries
                .iter()
                .find(|entry| entry.matches_wm_class(wanted))
                .or_else(|| entries.iter().find(|entry| entry.matches_id(wanted)))
                .filter(|entry| !entry.id().eq_ignore_ascii_case(tessera_app::APPLICATION_ID))
                .filter(|entry| self.installed(entry))
                .and_then(handle)
                .map_or(Resolution::NotFound, Resolution::Launchable)
        }

        fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
            match handle {
                LaunchHandle::Command(args) => spawn(args),
                LaunchHandle::Activate(id) => activate(id),
            }
        }
    }

    fn spawn(args: &[String]) -> Result<(), LaunchError> {
        let (program, args) = args.split_first().ok_or(LaunchError::NotFound)?;
        let mut child = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .spawn()
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => LaunchError::NotFound,
                kind => LaunchError::Failed(kind),
            })?;
        // Reaps the child whenever it exits, so a long-running daemon leaves no zombie.
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// `org.freedesktop.Application.Activate` on the entry's well-known name, as the
    /// Desktop Entry Specification describes for `DBusActivatable` entries.
    fn activate(id: &str) -> Result<(), LaunchError> {
        let path = format!("/{}", id.replace('.', "/").replace('-', "_"));
        let platform_data = std::collections::HashMap::<&str, zbus::Variant<'_>>::new();
        let reply = zbus::block_on(async {
            let bus = zbus::Connection::session().await?;
            bus.call_method(
                Some(id),
                path.as_str(),
                Some("org.freedesktop.Application"),
                "Activate",
                &(platform_data,),
            )
            .await
        });
        match reply {
            Ok(_) => Ok(()),
            Err(zbus::Error::MethodError(name, _, _))
                if name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown" =>
            {
                Err(LaunchError::NotFound)
            }
            Err(_) => Err(LaunchError::Failed(std::io::ErrorKind::Other)),
        }
    }
}

/// Starts a macOS application by bundle id through LaunchServices.
#[cfg(target_os = "macos")]
mod bundle {
    use tessera_core::model::IdentityField;
    use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};

    /// Runs a program and answers its exit code (`None` when a signal ended it).
    pub trait ProcessRunner {
        /// # Errors
        /// The error of starting the program.
        fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Option<i32>>;
    }

    /// Runs the real program.
    pub struct SystemRunner;

    impl ProcessRunner for SystemRunner {
        fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Option<i32>> {
            std::process::Command::new(program)
                .args(args)
                .status()
                .map(|status| status.code())
        }
    }

    /// Resolves a bundle id and opens it with `open -b`; LaunchServices tells a missing
    /// bundle apart only when it is opened, through the exit status.
    pub struct BundleLauncher<R = SystemRunner> {
        runner: R,
    }

    impl<R: ProcessRunner> BundleLauncher<R> {
        #[must_use]
        pub fn new(runner: R) -> Self {
            Self { runner }
        }
    }

    impl<R: ProcessRunner> Launcher for BundleLauncher<R> {
        fn resolve(&self, app: &AppKey) -> Resolution {
            if app.field != IdentityField::BundleId
                || app.value.eq_ignore_ascii_case(tessera_app::APPLICATION_ID)
            {
                return Resolution::NotFound;
            }
            Resolution::Launchable(LaunchHandle::Activate(app.value.clone()))
        }

        fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
            let LaunchHandle::Activate(bundle_id) = handle else {
                return Err(LaunchError::Unsupported);
            };
            match self.runner.run("/usr/bin/open", &["-b", bundle_id]) {
                Ok(Some(0)) => Ok(()),
                Ok(_) => Err(LaunchError::NotFound),
                Err(error) => Err(LaunchError::Failed(error.kind())),
            }
        }
    }
}
