// SPDX-License-Identifier: Elastic-2.0
//! `tessera license`: the grammar, the file it writes and the status it prints.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use rstest::rstest;
use tessera_app_test_support::assert_eq;
use tessera_i18n::{FluentArgs, Localizer};
use tessera_license::{IdPolicy, TrustedKey};
use tessera_pro::LicenseSource;
use tessera_pro::i18n::ids;
use tessera_pro::license_cli::LicenseAction;
use tessera_pro::license_cli::LicenseCli;
use tessera_pro::seat::Seats;
use tessera_ui::Platform;

use crate::seat_fakes::{Script, granting, rig};

/// The published test key (seed `[7; 32]`, kid `test1`); never in a production trust list.
static TEST_TRUST: [TrustedKey; 1] = [TrustedKey {
    kid: "test1",
    public: [
        234, 74, 108, 99, 226, 156, 82, 10, 190, 245, 80, 123, 19, 46, 197, 249, 149, 71, 118, 174,
        190, 190, 123, 146, 66, 30, 234, 105, 20, 70, 210, 44,
    ],
    ids: IdPolicy::Any,
}];

/// A licence signed with the test key for the holder "Vector Name".
const VALID: &str = "tessera.eyJ2IjoyLCJraWQiOiJ0ZXN0MSIsImlkIjoibGljLXRlc3QiLCJuYW1lIjoiVmVjdG9yIE5hbWUiLCJpYXQiOjE3OTkwMDAwMDAsImVudCI6WyJwcm8iXSwic3JjIjoic3RyaXBlIn0.xB9XMvWXKDbGPXLM0FJIX4pyxAo6FRFetDa9Q7f0cBFno4Kng02SCmr-yH-W3OapktPBtHPaXoRc5OcK197wCA";

struct Fixture {
    dir: tempfile::TempDir,
    localizer: Localizer,
    seats: Seats,
}

impl Fixture {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("tempdir"),
            localizer: Localizer::with_locale("en"),
            seats: granting(),
        }
    }

    fn key(&self) -> PathBuf {
        self.dir.path().join("state").join("license.key")
    }

    fn runtime(&self) -> PathBuf {
        self.dir.path().join("runtime")
    }

    fn cli(&self, platform: Platform) -> LicenseCli<'_> {
        std::fs::create_dir_all(self.runtime()).expect("runtime dir");
        LicenseCli {
            platform: Some(platform),
            source: LicenseSource {
                path: Some(self.key()),
                trusted: &TEST_TRUST,
                seats: Some(self.seats.clone()),
            },
            runtime_dir: Some(self.runtime()),
            localizer: &self.localizer,
        }
    }

    /// The line naming when the lease of a fresh activation ends.
    fn lease_line(&self) -> String {
        let mut args = FluentArgs::new();
        args.set("time", "2027-02-02 18:13 UTC");
        self.localizer
            .text_with(ids::CLI_LICENSE_LEASE.as_str(), &args)
    }

    fn status_line(&self, status: &str, path: &Path) -> String {
        let mut args = FluentArgs::new();
        args.set("status", status);
        args.set("path", path.display().to_string());
        self.localizer
            .text_with(ids::CLI_LICENSE_STATUS.as_str(), &args)
    }
}

fn run(
    cli: &LicenseCli<'_>,
    action: LicenseAction,
    mut input: impl Read,
) -> (Result<(), tessera_app::AppError>, String) {
    let mut out = Vec::new();
    let result = cli.run(&action, &mut input, &mut out);
    (result, String::from_utf8(out).expect("utf-8 output"))
}

fn activate(file: &str) -> LicenseAction {
    LicenseAction::Activate { file: file.into() }
}

#[rstest]
#[case::activate_file(&["license", "activate", "key.txt"], activate("key.txt"))]
#[case::activate_stdin(&["license", "activate", "-"], activate("-"))]
#[case::status(&["license", "status"], LicenseAction::Status)]
#[case::deactivate(&["license", "deactivate"], LicenseAction::Deactivate)]
#[case::remove(&["license", "remove"], LicenseAction::Remove)]
fn the_license_commands_parse(#[case] words: &[&str], #[case] action: LicenseAction) {
    let words: Vec<String> = words[1..].iter().map(|word| (*word).to_owned()).collect();
    assert_eq!(LicenseAction::parse(&words).expect("parses"), action);
}

#[rstest]
#[case::linux(Platform::Linux)]
#[case::windows(Platform::Windows)]
fn a_key_on_standard_input_is_stored_and_reported(#[case] platform: Platform) {
    let fixture = Fixture::new();
    let (result, out) = run(
        &fixture.cli(platform),
        activate("-"),
        format!("{VALID}\n").as_bytes(),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(
        std::fs::read_to_string(fixture.key()).expect("stored"),
        VALID
    );
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        vec![
            fixture.status_line("licensed", &fixture.key()),
            fixture.lease_line(),
        ]
    );
}

#[test]
fn the_activate_command_waits_for_the_unlock_prompt() {
    let rig = rig();
    rig.issuer.then(Script::Grant);
    rig.store.waiting.store(2, Ordering::SeqCst);
    let fixture = Fixture {
        seats: rig.seats,
        ..Fixture::new()
    };
    let (result, _) = run(
        &fixture.cli(Platform::Linux),
        activate("-"),
        VALID.as_bytes(),
    );
    assert_eq!(result, Ok(()));
    assert!(fixture.key().exists());
}

#[test]
fn a_key_split_over_lines_in_a_file_is_stored() {
    let fixture = Fixture::new();
    let file = fixture.dir.path().join("mail.txt");
    let (head, tail) = VALID.split_at(40);
    std::fs::write(&file, format!("{head}\n  {tail}\n")).expect("write key file");
    let (result, _) = run(
        &fixture.cli(Platform::MacOs),
        activate(file.to_str().unwrap()),
        std::io::empty(),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(
        std::fs::read_to_string(fixture.key()).expect("stored"),
        format!("{head}\n  {tail}")
    );
}

#[test]
fn more_than_4096_bytes_of_input_are_refused_before_verifying() {
    let fixture = Fixture::new();
    let input = format!("{VALID}{}", " ".repeat(4097 - VALID.len()));
    let (result, out) = run(
        &fixture.cli(Platform::Linux),
        activate("-"),
        input.as_bytes(),
    );
    assert_eq!(
        result.expect_err("refused").message_id(),
        ids::ERROR_LICENSE_TOO_LARGE
    );
    assert_eq!(out, "");
    assert!(!fixture.key().exists());
}

#[test]
fn a_key_that_does_not_verify_is_refused_and_nothing_is_written() {
    let fixture = Fixture::new();
    let (result, _) = run(
        &fixture.cli(Platform::Linux),
        activate("-"),
        "tessera.garbage".as_bytes(),
    );
    assert_eq!(
        result.expect_err("refused").message_id(),
        ids::ERROR_LICENSE_MALFORMED
    );
    assert!(!fixture.key().exists());
}

#[test]
fn removal_deletes_the_key_and_reports_free() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.key().parent().unwrap()).unwrap();
    std::fs::write(fixture.key(), VALID).unwrap();
    let (result, out) = run(
        &fixture.cli(Platform::Linux),
        LicenseAction::Remove,
        std::io::empty(),
    );
    assert_eq!(result, Ok(()));
    assert!(!fixture.key().exists());
    assert_eq!(out.trim(), fixture.status_line("free", &fixture.key()));
}

#[test]
fn deactivation_releases_the_seat_keeps_the_key_and_reports_why_it_is_free() {
    let mut fixture = Fixture::new();
    std::fs::create_dir_all(fixture.key().parent().unwrap()).unwrap();
    std::fs::write(fixture.key(), VALID).unwrap();
    let rig = rig().activated();
    rig.issuer
        .then(Script::Answer(serde_json::json!({ "outcome": "ok" })));
    fixture.seats = rig.seats.clone();
    let (result, out) = run(
        &fixture.cli(Platform::Linux),
        LicenseAction::Deactivate,
        std::io::empty(),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(rig.issuer.routes(), ["activate", "deactivate"]);
    assert_eq!(std::fs::read_to_string(fixture.key()).expect("kept"), VALID);
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        vec![
            fixture.status_line("free", &fixture.key()),
            fixture.localizer.text(ids::ERROR_LEASE_PENDING.as_str()),
        ]
    );
}

#[test]
fn status_names_why_a_key_is_refused() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.key().parent().unwrap()).unwrap();
    std::fs::write(fixture.key(), "tessera.garbage").unwrap();
    let (result, out) = run(
        &fixture.cli(Platform::Linux),
        LicenseAction::Status,
        std::io::empty(),
    );
    assert_eq!(result, Ok(()));
    assert_eq!(
        out.lines().collect::<Vec<_>>(),
        vec![
            fixture.status_line("free", &fixture.key()),
            fixture
                .localizer
                .text(ids::ERROR_LICENSE_MALFORMED.as_str()),
        ]
    );
}

#[cfg(unix)]
mod daemon {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::thread::JoinHandle;

    use super::*;
    use crate::seat_fakes::{IAT, LIFETIME};
    use tessera_app_test_support::assert_eq;

    /// Answers one control request with `report` and hands back the request line.
    fn fake_daemon(runtime: &Path, report: serde_json::Value) -> JoinHandle<String> {
        std::fs::create_dir_all(runtime).unwrap();
        let listener = UnixListener::bind(runtime.join("tessera-control.sock")).expect("bind");
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).expect("read");
            let reply = serde_json::json!({"ok": true, "license": report});
            writeln!(&stream, "{reply}").expect("reply");
            line
        })
    }

    /// The request line the daemon got; a CLI that never connected leaves an
    /// empty line instead of a hung test.
    fn request(runtime: &Path, daemon: JoinHandle<String>) -> String {
        if !daemon.is_finished() {
            let _ = std::os::unix::net::UnixStream::connect(runtime.join("tessera-control.sock"));
        }
        daemon.join().unwrap_or_default()
    }

    fn report(status: &str, path: &Path) -> serde_json::Value {
        serde_json::json!({
            "status": status,
            "features": {
                "custom_layouts": "available",
                "mcp": "available",
                "layout_presets": "available",
                "context_profiles": "available",
            "config_sync": "available",
            "window_sessions": "available",
            },
            "path": path.display().to_string(),
        })
    }

    #[test]
    fn activation_asks_the_daemon_to_reload_and_prints_its_answer() {
        let fixture = Fixture::new();
        let cli = fixture.cli(Platform::Linux);
        let mut answer = report("licensed", &fixture.key());
        answer["lease_expires"] = (IAT + LIFETIME).into();
        let daemon = fake_daemon(&fixture.runtime(), answer);
        let (result, out) = run(&cli, activate("-"), VALID.as_bytes());
        assert_eq!(result, Ok(()));
        let request: serde_json::Value =
            serde_json::from_str(&request(&fixture.runtime(), daemon)).expect("json request");
        assert_eq!(request["op"], "license_reload");
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            vec![
                fixture.status_line("licensed", &fixture.key()),
                fixture.lease_line(),
            ]
        );
    }

    #[test]
    fn status_warns_when_the_daemon_reads_another_file() {
        let fixture = Fixture::new();
        let cli = fixture.cli(Platform::Linux);
        let elsewhere = fixture.dir.path().join("other").join("license.key");
        let daemon = fake_daemon(&fixture.runtime(), report("licensed", &elsewhere));
        let (result, out) = run(&cli, LicenseAction::Status, std::io::empty());
        assert!(!request(&fixture.runtime(), daemon).is_empty());
        assert_eq!(result, Ok(()));
        let mut args = FluentArgs::new();
        args.set("status", "free");
        args.set("path", fixture.key().display().to_string());
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            vec![
                fixture.status_line("licensed", &elsewhere),
                fixture
                    .localizer
                    .text_with(ids::CLI_LICENSE_MISMATCH.as_str(), &args),
            ]
        );
    }
}

#[test]
fn only_a_yes_replaces_a_damaged_record() {
    tessera_pro::i18n::register();
    let rig = rig();
    let mut fixture = Fixture::new();
    fixture.seats = rig.seats.clone();
    let file = fixture.dir.path().join("input");
    std::fs::write(&file, VALID).unwrap();
    let cli = fixture.cli(Platform::Linux);
    let action = activate(file.to_str().unwrap());
    *rig.store.bytes.lock().unwrap() = Some(vec![0xff]);
    let (result, out) = run(&cli, action.clone(), &b"no\n"[..]);
    assert!(result.is_err());
    assert!(out.contains(&fixture.localizer.text(ids::ERROR_SEAT_CONFIRM)));
    assert_eq!(*rig.store.bytes.lock().unwrap(), Some(vec![0xff]));
    assert!(rig.issuer.routes().is_empty());
    rig.issuer.then(Script::Grant);
    run(&cli, action, &b"yes\n"[..]).0.unwrap();
    assert_eq!(rig.issuer.routes(), ["activate"]);
    assert!(rig.lease().unwrap().is_some());
}
