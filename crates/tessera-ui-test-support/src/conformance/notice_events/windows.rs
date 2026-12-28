// SPDX-License-Identifier: GPL-3.0-or-later
use super::NoticeEvents;
use ::windows::Win32::Foundation::HANDLE;
use ::windows::Win32::System::Pipes::PeekNamedPipe;
#[cfg(any(notice_listener_assembly, test))]
use std::io::PipeWriter;
use std::io::{self, BufRead, BufReader, PipeReader, Read};
use std::os::windows::io::AsRawHandle;
#[cfg(any(notice_listener_assembly, test))]
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};
#[cfg(any(notice_listener_assembly, test))]
use tempfile::TempDir;

const POLL: Duration = Duration::from_millis(10);

#[cfg(not(notice_listener_assembly))]
pub(super) fn listen() -> NoticeEvents {
    panic!(
        "NoticeListener.dll is missing: this Windows test binary was cross-built; rebuild it on Windows"
    );
}

#[cfg(notice_listener_assembly)]
pub(super) fn listen() -> NoticeEvents {
    let mut listener = spawn_prepared(WINDOWS_LISTENER);
    let start = Instant::now();
    listener
        .wait_ready(start, Duration::from_secs(15))
        .unwrap_or_else(|error| panic!("accessibility listener ready: {error}"));
    eprintln!(
        "Windows announcement listener ready after {:?}",
        start.elapsed()
    );
    listener
}

#[cfg(notice_listener_assembly)]
const WINDOWS_LISTENER: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$startup = [System.Diagnostics.Stopwatch]::StartNew()
[Console]::Error.WriteLine('Windows announcement listener started')
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
[Console]::Error.WriteLine('Windows announcement listener loaded UI Automation after ' + $startup.ElapsedMilliseconds + ' ms')
Add-Type -LiteralPath $env:NOTICE_LISTENER_DLL
[Console]::Error.WriteLine('Windows announcement listener loaded assemblies after ' + $startup.ElapsedMilliseconds + ' ms')
[NoticeListener]::Listen()
[Console]::Error.WriteLine('Windows announcement listener registered after ' + $startup.ElapsedMilliseconds + ' ms')
[Console]::WriteLine('ready')
Start-Sleep -Seconds 120
"#;

#[cfg(notice_listener_assembly)]
fn spawn_prepared(script: &str) -> NoticeEvents {
    let assembly = tempfile::tempdir().expect("listener assembly directory");
    let dll = assembly.path().join("NoticeListener.dll");
    std::fs::write(
        &dll,
        include_bytes!(concat!(env!("OUT_DIR"), "/NoticeListener.dll")),
    )
    .expect("write embedded NoticeListener.dll");
    let mut command = powershell(script);
    command.env("NOTICE_LISTENER_DLL", dll);
    spawn(command, io::pipe().expect("event pipe"), Some(assembly))
}

#[cfg(any(notice_listener_assembly, test))]
fn powershell(script: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    command
}

#[cfg(any(notice_listener_assembly, test))]
fn spawn(
    mut command: Command,
    (reader, writer): (PipeReader, PipeWriter),
    assembly: Option<TempDir>,
) -> NoticeEvents {
    let child = command
        .env("NOTICE_PID", std::process::id().to_string())
        .stdout(Stdio::from(writer))
        .spawn()
        .expect("native accessibility client");
    NoticeEvents {
        child,
        events: EventPipe {
            reader: BufReader::new(AvailablePipe(reader)),
            line: Vec::new(),
        },
        _assembly: assembly,
    }
}

#[cfg(any(notice_listener_assembly, test))]
#[derive(Debug)]
enum ReadyError {
    Exited(ExitStatus),
    Timeout,
    Disconnected,
    Unexpected(String),
}

#[cfg(any(notice_listener_assembly, test))]
impl std::fmt::Display for ReadyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Exited(status) => write!(f, "listener exited before ready ({status})"),
            Self::Timeout => f.write_str("listener timed out before ready"),
            Self::Disconnected => f.write_str("listener event pipe closed before ready"),
            Self::Unexpected(line) => write!(f, "expected ready, received {line:?}"),
        }
    }
}

#[cfg(any(notice_listener_assembly, test))]
impl NoticeEvents {
    fn wait_ready(&mut self, start: Instant, timeout: Duration) -> Result<(), ReadyError> {
        loop {
            if let Some(status) = self.child.try_wait().expect("listener status") {
                return Err(ReadyError::Exited(status));
            }
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Err(ReadyError::Timeout);
            }
            match self.events.try_recv() {
                Ok(Some(line)) if line == "ready" => return Ok(()),
                Ok(Some(line)) => return Err(ReadyError::Unexpected(line)),
                Ok(None) => std::thread::sleep(remaining.min(POLL)),
                Err(_) => {
                    return Err(self
                        .child
                        .try_wait()
                        .expect("listener status")
                        .map_or(ReadyError::Disconnected, ReadyError::Exited));
                }
            }
        }
    }
}

pub(super) struct EventPipe {
    reader: BufReader<AvailablePipe>,
    line: Vec<u8>,
}

impl EventPipe {
    pub(super) fn try_recv(&mut self) -> Result<Option<String>, RecvTimeoutError> {
        match self.reader.read_until(b'\n', &mut self.line) {
            Ok(_) if self.line.last() == Some(&b'\n') => {
                self.line.pop();
                if self.line.last() == Some(&b'\r') {
                    self.line.pop();
                }
                String::from_utf8(std::mem::take(&mut self.line))
                    .map(Some)
                    .map_err(|_| RecvTimeoutError::Disconnected)
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
            _ => Err(RecvTimeoutError::Disconnected),
        }
    }

    pub(super) fn recv_timeout(&mut self, timeout: Duration) -> Result<String, RecvTimeoutError> {
        let start = Instant::now();
        loop {
            if let Some(line) = self.try_recv()? {
                return Ok(line);
            }
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Err(RecvTimeoutError::Timeout);
            }
            std::thread::sleep(remaining.min(POLL));
        }
    }
}

struct AvailablePipe(PipeReader);

impl Read for AvailablePipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut available = 0;
        // SAFETY: the reader owns the live handle and is the sole reader. Peek only writes `available`.
        match unsafe {
            PeekNamedPipe(
                HANDLE(self.0.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut available),
                None,
            )
        } {
            Ok(()) if available == 0 => Err(io::ErrorKind::WouldBlock.into()),
            Ok(()) => {
                let count = buf.len().min(available as usize);
                self.0.read(&mut buf[..count])
            }
            Err(error) => Err(io::Error::other(error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assert_eq;
    use ::windows::Win32::Foundation::WAIT_OBJECT_0;
    use ::windows::Win32::System::Threading::WaitForSingleObject;
    use std::io::Write;
    use std::os::windows::io::AsHandle;

    #[cfg(notice_listener_assembly)]
    #[test]
    fn listener_registers_even_when_runtime_compilation_cannot_finish() {
        let compiler_barrier = r#"
function Add-Type {
    param($AssemblyName, $ReferencedAssemblies, $TypeDefinition, $Path, $LiteralPath)
    if ($TypeDefinition) {
        [Console]::Error.WriteLine('runtime compiler entered the blocked stage')
        [System.Threading.Thread]::Sleep([System.Threading.Timeout]::Infinite)
    }
    Microsoft.PowerShell.Utility\Add-Type @PSBoundParameters
}
"#;
        let script = format!("{compiler_barrier}{WINDOWS_LISTENER}");
        let mut listener = spawn_prepared(&script);
        listener
            .wait_ready(Instant::now(), Duration::from_secs(6))
            .unwrap();
    }

    #[cfg(not(notice_listener_assembly))]
    #[test]
    #[should_panic(expected = "NoticeListener.dll is missing")]
    fn cross_built_listener_fails_before_startup() {
        let _ = NoticeEvents::listen();
    }

    #[test]
    fn exits_before_the_deadline_even_if_the_writer_is_held() {
        let pipe = io::pipe().unwrap();
        let mut writer = pipe.1.try_clone().unwrap();
        let mut listener = spawn(powershell("exit 7"), pipe, None);
        let result = listener.wait_ready(Instant::now(), Duration::from_secs(3));
        assert!(
            matches!(result, Err(ReadyError::Exited(status)) if status.code() == Some(7)),
            "{result:?}"
        );
        drop(listener);
        assert_eq!(
            writer.write_all(b"ready\n").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn rejects_ready_emitted_after_the_deadline() {
        let (ack_reader, ack_writer) = io::pipe().unwrap();
        let mut ack = EventPipe {
            reader: BufReader::new(AvailablePipe(ack_reader)),
            line: Vec::new(),
        };
        let mut command = powershell(
            "[void][Console]::ReadLine(); [Console]::WriteLine('ready'); \
             [Console]::Error.WriteLine('emitted'); [void][Console]::ReadLine()",
        );
        command
            .stdin(Stdio::piped())
            .stderr(Stdio::from(ack_writer));
        let mut listener = spawn(command, io::pipe().unwrap(), None);
        let mut release = listener.child.stdin.take().unwrap();
        let start = Instant::now();
        let timeout = Duration::from_millis(50);
        let before = listener.wait_ready(start, timeout);
        assert!(matches!(before, Err(ReadyError::Timeout)), "{before:?}");

        release.write_all(b"\n").unwrap();
        assert_eq!(ack.recv_timeout(Duration::from_secs(6)).unwrap(), "emitted");
        let after = listener.wait_ready(start, timeout);
        assert!(matches!(after, Err(ReadyError::Timeout)), "{after:?}");
    }

    #[test]
    fn times_out_without_ready_and_cleans_up_on_unwind() {
        let pipe = io::pipe().unwrap();
        let mut writer = pipe.1.try_clone().unwrap();
        writer.write_all(b"rea").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_owned();
        std::fs::write(path.join("NoticeListener.dll"), b"fixture").unwrap();
        let mut listener = spawn(
            powershell("[System.Threading.Thread]::Sleep([System.Threading.Timeout]::Infinite)"),
            pipe,
            Some(dir),
        );
        let process = listener.child.as_handle().try_clone_to_owned().unwrap();
        let catch = std::panic::catch_unwind(move || {
            match listener.wait_ready(Instant::now(), Duration::from_millis(100)) {
                Err(ReadyError::Timeout) => std::panic::panic_any(ReadyError::Timeout),
                result => panic!("expected readiness timeout, got {result:?}"),
            }
        });
        assert!(matches!(
            catch.unwrap_err().downcast_ref(),
            Some(ReadyError::Timeout)
        ));
        assert!(!path.exists());
        // SAFETY: `process` owns a live handle to the child, even after the listener drops.
        let status = unsafe { WaitForSingleObject(HANDLE(process.as_raw_handle()), 0) };
        assert_eq!(status, WAIT_OBJECT_0);
        assert_eq!(
            writer.write_all(b"dy\n").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }
}
