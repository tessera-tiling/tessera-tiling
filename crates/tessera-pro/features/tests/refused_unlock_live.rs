// SPDX-License-Identifier: Elastic-2.0
//! The licence of a session over the real credential store of a disposable Linux session, driven
//! line by line. It checks nothing itself: who starts it counts the prompts that the store opens.
//!
//! The key, the lease and the issuer are the published test ones. `refused_unlock_live <folder>`
//! starts a session and reads commands: `read` reads the licence again as the retry timer does,
//! `act` activates the key as a press of the button does, and the end of the input ends it.

#[cfg(target_os = "linux")]
#[allow(dead_code)] // The fakes of the `licensing` target; this program needs a few of them.
#[path = "licensing/seat_fakes.rs"]
mod seat_fakes;

#[cfg(target_os = "linux")]
fn main() {
    let folder = std::env::args_os()
        .nth(1)
        .expect("usage: refused_unlock_live <folder>");
    linux::session(std::path::Path::new(&folder));
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("UNRUN: a Secret Service exists on Linux only");
    std::process::exit(3);
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;
    use std::sync::mpsc::{TryRecvError, channel};
    use std::time::{Duration, Instant};

    use tessera_app::{AppError, LicenseChange, LicenseHost, LicensePort, LicenseState};
    use tessera_pro::seat::Seats;
    use tessera_pro::{LicenseSource, ProLicense};
    use tessera_ui::Platform;

    use crate::seat_fakes::{Script, TEST_TRUST, VALID, rig};

    struct Host<'a> {
        license: &'a ProLicense,
        access: LicenseState,
        reads: usize,
    }

    impl LicenseHost for Host<'_> {
        fn access(&self) -> &LicenseState {
            &self.access
        }

        /// Reads and plans as the session does, and tells the answer and the pause until the next poll.
        fn reload_license(&mut self) {
            self.access = self
                .license
                .access(Some(Platform::Linux))
                .expect("the folder is given");
            self.license.plan();
            self.reads += 1;
            let report = self.license.report(&self.access).unwrap_or_default();
            println!(
                "READ {} {} {}",
                self.reads,
                report["status"].as_str().unwrap_or("-"),
                report["reason"].as_str().unwrap_or("-")
            );
        }

        fn report(&self, error: &AppError) {
            println!("ERROR {}", error.message_id());
        }

        fn text(&self, error: &AppError) -> String {
            error.message_id().to_string()
        }
    }

    pub(super) fn session(folder: &Path) {
        let key = folder.join("license.key");
        std::fs::write(&key, VALID).expect("the folder can be written");
        tessera_pro::use_platform_credential_store();
        let rig = rig();
        rig.issuer.then(Script::Grant);
        let installed = LicenseSource::of(Some(key.clone()))
            .seats
            .expect("the key file has a folder");
        let license = ProLicense::new(LicenseSource {
            path: Some(key),
            trusted: &TEST_TRUST,
            seats: Some(Seats {
                store: installed.store,
                lock: installed.lock,
                ..rig.seats
            }),
        });
        let (send, commands) = channel();
        std::thread::spawn(move || {
            for line in std::io::stdin().lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        let mut host = Host {
            license: &license,
            access: LicenseState::default(),
            reads: 0,
        };
        host.reload_license();
        let mut told = None;
        loop {
            license.follow(Instant::now(), &mut host);
            let next = license.deadline(Instant::now(), &host.access);
            // The poll of a running request is no pause worth telling.
            if told != Some(host.reads)
                && let Some(pause) = next.map(|at| at.saturating_duration_since(Instant::now()))
                && pause > Duration::from_secs(5)
            {
                told = Some(host.reads);
                println!("NEXT {}", pause.as_secs());
            }
            match commands.try_recv() {
                Ok(command) if command == "read" => host.reload_license(),
                Ok(command) if command == "act" => {
                    if let Err(error) =
                        license.change(Some(Platform::Linux), LicenseChange::Activate(""))
                    {
                        host.report(&error);
                    }
                }
                Ok(command) => println!("ERROR unknown command {command}"),
                Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(200)),
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }
}
