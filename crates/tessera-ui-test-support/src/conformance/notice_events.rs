// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the platform event stream from a separate accessibility client.
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

/// A listener scoped to the process that opened the test window.
pub struct NoticeEvents {
    child: Child,
    events: Receiver<String>,
}
impl Drop for NoticeEvents {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl NoticeEvents {
    /// Wait for the OS to register the client before making an edit.
    pub fn listen() -> Self {
        #[cfg(target_os = "linux")]
        let mut command = {
            let mut command = Command::new("python3");
            command.args([
                "-u",
                "-c",
                r#"import gi, os
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
Atspi.init()
def heard(event, *args):
    if event.source.get_process_id() == int(os.environ["NOTICE_PID"]):
        print(str(event.any_data).replace("\n", " "))
listener = Atspi.EventListener.new(heard, None)
assert listener.register("object:announcement")
print("ready")
Atspi.event_main()
"#,
            ]);
            command
        };
        #[cfg(windows)]
        let command = powershell(WINDOWS_LISTENER);
        Self::start(command, Duration::from_secs(15))
    }

    fn start(mut command: Command, timeout: Duration) -> Self {
        let mut child = command
            .env("NOTICE_PID", std::process::id().to_string())
            .stdout(Stdio::piped())
            .spawn()
            .expect("native accessibility client");
        let stdout = child.stdout.take().expect("event pipe");
        let (tx, events) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let client = Self { child, events };
        assert_eq!(
            client
                .events
                .recv_timeout(timeout)
                .expect("accessibility listener ready"),
            "ready"
        );
        client
    }
}

#[cfg(windows)]
const WINDOWS_LISTENER: &str = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -ReferencedAssemblies UIAutomationClient,UIAutomationTypes,WindowsBase -TypeDefinition @'
using System;
using System.Windows.Automation;
public static class NoticeListener {
    static int pid = int.Parse(Environment.GetEnvironmentVariable("NOTICE_PID"));
    public static void Listen() {
        Automation.AddAutomationEventHandler(AutomationElementIdentifiers.LiveRegionChangedEvent,
            AutomationElement.RootElement, TreeScope.Subtree, Heard);
    }
    static void Heard(object sender, AutomationEventArgs args) {
        try {
            var current = ((AutomationElement)sender).Current;
            // An event without a name says nothing: the region lost its words.
            if (current.ProcessId == pid && current.Name != "") Console.WriteLine(current.Name.Replace("\n", " ").Replace("\r", " "));
        } catch (ElementNotAvailableException) {}
    }
}
'@
[NoticeListener]::Listen()
[Console]::WriteLine('ready')
Start-Sleep -Seconds 120
"#;

#[cfg(windows)]
fn powershell(script: &str) -> Command {
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    command
}

impl NoticeEvents {
    /// For adapters that deliver events on a background thread, wait for the event
    /// and reject a second announcement or any announcement on an unchanged repaint.
    pub fn wait_for_announcement(&mut self, reason: Option<&str>) {
        if let Some(reason) = reason {
            let heard = self
                .events
                .recv_timeout(Duration::from_secs(5))
                .expect("missing failure announcement");
            assert_eq!(heard.matches(reason).count(), 1, "{heard:?}");
        }
        assert_eq!(
            self.events.recv_timeout(Duration::from_millis(700)),
            Err(mpsc::RecvTimeoutError::Timeout),
            "unexpected announcement or disconnected listener"
        );
    }

    /// Drops what is still being said, until nothing comes any more.
    pub fn wait_for_quiet(&mut self) {
        while self.events.recv_timeout(Duration::from_millis(700)).is_ok() {}
    }

    /// Call after the native loop has drained each update.
    pub fn check(&mut self, reason: Option<&str>) {
        assert!(self.child.try_wait().expect("listener status").is_none());
        let heard: Vec<_> = self.events.try_iter().collect();
        if let Some(reason) = reason {
            assert_eq!(heard.len(), 1, "{heard:?}");
            assert_eq!(heard[0].matches(reason).count(), 1, "{heard:?}");
        } else {
            assert!(heard.is_empty(), "{heard:?}");
        }
    }
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn listener_registers_even_when_runtime_compilation_cannot_finish() {
        let compiler_barrier = r#"
function Add-Type {
    param($AssemblyName, $ReferencedAssemblies, $TypeDefinition, $Path)
    if ($TypeDefinition) {
        [Console]::Error.WriteLine('runtime compiler entered the blocked stage')
        [System.Threading.Thread]::Sleep([System.Threading.Timeout]::Infinite)
    }
    Microsoft.PowerShell.Utility\Add-Type @PSBoundParameters
}
"#;
        let script = format!("{compiler_barrier}{WINDOWS_LISTENER}");
        let _client = NoticeEvents::start(powershell(&script), Duration::from_secs(3));
    }
}
