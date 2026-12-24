// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows: Win32 backend and UI, and registry `Run` autostart.

use std::io::Write;
use std::sync::{Arc, LazyLock};

use tessera_backend::operation::SystemClock;
use tessera_backend::{BackendRegistry, SessionFacts};
use tessera_backend_windows::{SystemWin32Client, WindowsUser32Factory};
use tessera_ui::autostart::{AutostartError, AutostartProvider};
use tessera_ui::{Platform, UiRegistry};

use super::NativePlatform;
use crate::{AppError, ServiceCommand};

/// The Windows session adapters.
pub(super) struct Native;

impl NativePlatform for Native {
    fn compiled_backends() -> BackendRegistry {
        // The probe opens the client (hooks, COM, DPI), so the factory is built on first use.
        static FACTORY: LazyLock<WindowsUser32Factory<SystemWin32Client>> =
            LazyLock::new(|| WindowsUser32Factory::system(Arc::new(SystemClock)));
        BackendRegistry::new().register(&*FACTORY)
    }

    fn serve_integrations_for(
        _facts: SessionFacts<'_>,
        _language: &crate::ProcessLanguage,
    ) -> Result<(), AppError> {
        Ok(())
    }

    fn connect_integrations_for(_facts: SessionFacts<'_>) -> Result<(), AppError> {
        Ok(())
    }

    /// Windows has no opt-in integration to install: the preferences show no row.
    fn integration(
        _facts: SessionFacts<'_>,
    ) -> Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>> {
        None
    }

    fn register_ui(registry: UiRegistry) -> UiRegistry {
        let registry = registry.register(&tessera_ui_windows::WinUiProviderFactory::SYSTEM);
        #[cfg(feature = "ui-iced")]
        let registry = registry.register(&tessera_ui_iced::IcedProvider::SYSTEM);
        // Without `ui-iced`, iced is still named and refused with a typed reason, not absent.
        #[cfg(not(feature = "ui-iced"))]
        static ICED_STAND_IN: tessera_ui::plugin::UnloadedPlugin =
            tessera_ui::plugin::UnloadedPlugin::new(
                tessera_ui::UiProviderId::ICED,
                tessera_ui::UiUnavailableReason::NotCompiled,
            );
        #[cfg(not(feature = "ui-iced"))]
        let registry = registry.register(&ICED_STAND_IN);
        registry
    }

    /// The `Local\` named mutex: the Win32 UI has no `GApplication` bus name.
    fn claim_single_instance() -> Result<bool, AppError> {
        // Local already uses this session. Keep the mutex name stable across upgrades.
        session_scope().map_err(|error| {
            AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string())
        })?;
        claim_controller(
            crate::APPLICATION_ID,
            std::env::current_exe().ok().as_deref(),
        )
    }

    fn autostart(
        platform: Option<Platform>,
        _locale: &'static str,
    ) -> Option<Result<Box<dyn AutostartProvider>, AppError>> {
        fn live() -> Result<Box<dyn AutostartProvider>, AppError> {
            // The `Run` value starts the GUI executable, so a login opens no console window.
            std::env::current_exe()
                .map(|exe| {
                    Box::new(
                        tessera_ui_platform_windows::WindowsRegistryRunAutostartProvider::with_backend(
                            super::relaunch_target(exe),
                            std::sync::Arc::new(
                                tessera_ui_platform_windows::NativeWindowsRegistryBackend,
                            ),
                        ),
                    ) as Box<dyn AutostartProvider>
                })
                .map_err(|error| AutostartError::IoFailure(error.to_string()).into())
        }
        matches!(platform, Some(Platform::Windows)).then(live)
    }

    /// Windows has no unit manager; only `restart` exists: stop the other GUI process, start a new one.
    fn service(
        command: ServiceCommand,
        _json: bool,
        _out: &mut dyn Write,
    ) -> Option<Result<(), AppError>> {
        matches!(command, ServiceCommand::Restart).then(restart_gui)
    }
}

fn claim_controller(name: &str, image: Option<&std::path::Path>) -> Result<bool, AppError> {
    use windows::Win32::System::Recovery::{
        RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart,
    };
    use windows::core::w;

    let claimed = tessera_ui_platform_windows::claim_single_instance(name)
        .map_err(|error| AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string()))?;
    // Restart Manager always launches this same image. Never register a console or a duplicate.
    if claimed && image.is_some_and(|path| super::relaunch_target(path.to_owned()) == path) {
        let flags = RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT;
        // SAFETY: the argument is a static NUL-terminated wide string without the executable.
        #[allow(unsafe_code)]
        if let Err(error) = unsafe { RegisterApplicationRestart(w!("--autostart"), flags) } {
            tracing::warn!(%error, "could not register for restart after an update");
        }
    }
    Ok(claimed)
}

/// Polls of [`RESTART_POLL`] a relaunching instance gets to exit before it is terminated.
const RESTART_POLLS: u32 = 50;
const RESTART_POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// Asks the running instance to relaunch itself (the `relaunch-controller` action it already
/// honours: graceful, new process, old one exits). If that exact process outlives the wait
/// it is terminated, and only when it belongs to this session; with none running, one starts.
fn restart_gui() -> Result<(), AppError> {
    let asked = super::send_control_request(tessera_control::Request::Local(
        tessera_control::LocalRequest::RunAction(
            tessera_core::actions::ids::RELAUNCH_CONTROLLER.to_owned(),
        ),
    ))
    .ok()
    .map(|reply| (reply.ok, reply.pid));
    finish_restart(
        asked,
        process_alive,
        || std::thread::sleep(RESTART_POLL),
        terminate_in_session,
        start_gui,
    )
}

fn finish_restart(
    asked: Option<(bool, Option<u32>)>,
    alive: impl Fn(u32) -> bool,
    pause: impl FnMut(),
    terminate: impl FnOnce(u32) -> bool,
    start: impl FnOnce() -> Result<(), AppError>,
) -> Result<(), AppError> {
    use super::relaunch::{RestartPlan, await_exit_or_terminate, restart_plan};
    let mut stays = false;
    let forced = match restart_plan(asked) {
        RestartPlan::AwaitExit(pid) => await_exit_or_terminate(
            RESTART_POLLS,
            || alive(pid),
            pause,
            || {
                stays = !terminate(pid) && alive(pid);
            },
        ),
        RestartPlan::StartFresh => true,
    };
    if !forced {
        return Ok(());
    }
    if stays {
        return Err(AppError::with_detail(
            crate::message_ids::SERVICE_COMMAND_ERROR,
            "the running Tessera does not end".to_owned(),
        ));
    }
    start()
}

fn start_gui() -> Result<(), AppError> {
    let failed = |error: std::io::Error| {
        AppError::with_detail(crate::message_ids::SERVICE_COMMAND_ERROR, error.to_string())
    };
    let target = super::relaunch_target(std::env::current_exe().map_err(failed)?);
    std::process::Command::new(target)
        .env(super::relaunch::RELAUNCH_ENV, "1")
        .spawn()
        .map(|_| ())
        .map_err(failed)
}

#[allow(unsafe_code)]
fn process_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    // SAFETY: the handle is opened, waited on once with a zero timeout and closed here.
    unsafe {
        match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(handle) => {
                let alive = WaitForSingleObject(handle, 0) != WAIT_OBJECT_0;
                let _ = CloseHandle(handle);
                alive
            }
            // Access denied is not evidence of exit.
            Err(error) => error.code() != ERROR_INVALID_PARAMETER.to_hresult(),
        }
    }
}

pub(super) fn session_scope() -> std::io::Result<u32> {
    process_session(std::process::id())
}

#[allow(unsafe_code)]
fn process_session(pid: u32) -> std::io::Result<u32> {
    let mut id = 0;
    // SAFETY: id is writable for the duration of the call.
    unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(pid, &mut id) }
        .map_err(std::io::Error::other)?;
    Ok(id)
}

/// Ends `pid` only when it is a Tessera of this installation in this process's session (never
/// another user's, never another program).
#[allow(unsafe_code)]
fn terminate_in_session(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    };
    use windows::core::PWSTR;

    let Ok(current) = std::env::current_exe().and_then(std::fs::canonicalize) else {
        return false;
    };
    // SAFETY: the opened handle is asked for its image, used for at most one TerminateProcess
    // and closed; `image` is valid for the `length` units that the call may write.
    unsafe {
        if !matches!((process_session(pid), session_scope()), (Ok(target), Ok(current)) if target == current)
        {
            return false;
        }
        let rights = PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        let Ok(handle) = OpenProcess(rights, false, pid) else {
            return false;
        };
        let mut image = [0u16; 1024];
        let mut length = image.len() as u32;
        let named = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &mut length,
        );
        let ended = named.is_ok()
            && std::fs::canonicalize(String::from_utf16_lossy(&image[..length as usize]))
                .is_ok_and(|image| super::relaunch::is_tessera(&image, &current))
            && TerminateProcess(handle, 1).is_ok()
            // Termination is asynchronous. Wait on the same process handle.
            && WaitForSingleObject(handle, 500) == WAIT_OBJECT_0;
        let _ = CloseHandle(handle);
        ended
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;

    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::WaitForSingleObject;

    #[test]
    fn the_gui_controller_registers_only_for_updates() {
        use windows::Win32::System::Recovery::GetApplicationRestartSettings;
        use windows::Win32::System::Threading::GetCurrentProcess;
        use windows::core::PWSTR;

        let name = format!("tessera-update-test-{}", std::process::id());
        let image = std::path::Path::new("tessera-gui.exe");
        assert!(super::claim_controller(&name, Some(image)).unwrap());
        let mut command = [0u16; 256];
        let mut size = 256;
        let mut flags = 0;
        // SAFETY: the pseudo-handle names this process and the buffer holds size UTF-16 units.
        #[allow(unsafe_code)]
        unsafe {
            GetApplicationRestartSettings(
                GetCurrentProcess(),
                Some(PWSTR(command.as_mut_ptr())),
                &raw mut size,
                Some(&raw mut flags),
            )
        }
        .expect("the running controller registered for updates");
        let end = command.iter().position(|unit| *unit == 0).unwrap();
        assert_eq!(String::from_utf16_lossy(&command[..end]), "--autostart");
        assert_eq!(flags, 1 | 2 | 8);
    }

    #[test]
    fn restart_refuses_to_start_while_another_installation_still_runs() {
        let mut started = false;
        let mut attempts = 0;
        let result = super::finish_restart(
            Some((true, Some(42))),
            |pid| pid == 42,
            || {},
            |pid| {
                assert_eq!(pid, 42);
                attempts += 1;
                false
            },
            || {
                started = true;
                Ok(())
            },
        );

        assert_eq!(attempts, 1);
        assert!(!started);
        assert!(result.is_err());
    }

    /// The process id comes from an answer on the control port: a restart ends only Tessera.
    #[rstest::rstest]
    #[case::tessera(std::env::current_exe().expect("this program"), true)]
    #[case::another_program("cmd.exe".into(), false)]
    fn a_restart_ends_only_tessera(#[case] program: std::path::PathBuf, #[case] ended: bool) {
        const CREATE_SUSPENDED: u32 = 0x4;
        let mut child = std::process::Command::new(program)
            .creation_flags(CREATE_SUSPENDED)
            .spawn()
            .expect("a process that waits");

        let reported = super::terminate_in_session(child.id());

        // SAFETY: `child` keeps its handle open for the whole wait.
        #[allow(unsafe_code)]
        let gone = unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), 500) };
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(reported, ended);
        assert_eq!(gone == WAIT_OBJECT_0, ended);
    }
}
