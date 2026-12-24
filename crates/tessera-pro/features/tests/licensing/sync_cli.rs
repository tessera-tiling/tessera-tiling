// SPDX-License-Identifier: Elastic-2.0
//! `tessera sync`: the grammar, the Pro gate before connecting, and the status it prints.

use std::path::PathBuf;

use rstest::rstest;
use tessera_app::cli::{SyncAction, SyncSide};
use tessera_app::{CliMode, parse_args};
use tessera_app_test_support::assert_eq;
use tessera_i18n::{Localizer, ids};
use tessera_pro::access::{FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::sync_cli::{SyncCli, required_feature_cli};

fn locked() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
}

#[cfg(unix)]
fn licensed() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Licensed { holder: None })
}

fn resolve(key: &str, take: SyncSide) -> SyncAction {
    SyncAction::Resolve {
        key: key.into(),
        take,
    }
}

struct Fixture {
    dir: tempfile::TempDir,
    localizer: Localizer,
}

impl Fixture {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("tempdir"),
            localizer: Localizer::with_locale("en"),
        }
    }

    fn runtime(&self) -> PathBuf {
        self.dir.path().join("runtime")
    }

    fn cli(&self, access: FeatureAccess) -> SyncCli<'_> {
        std::fs::create_dir_all(self.runtime()).expect("runtime dir");
        SyncCli {
            license: &tessera_app::NoLicense,
            access: crate::session::uniform(&access),
            runtime_dir: Some(self.runtime()),
            now: 1_000,
            localizer: &self.localizer,
        }
    }

    #[cfg(unix)]
    fn line(&self, id: tessera_i18n::Message, pairs: &[(&'static str, &str)]) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        for (name, value) in pairs {
            args.set(*name, value.to_string());
        }
        self.localizer.text_with(id.as_str(), &args)
    }
}

fn run(cli: &SyncCli<'_>, action: SyncAction) -> (Result<(), tessera_app::AppError>, String) {
    let mut out = Vec::new();
    let result = cli.run(&action, &mut out);
    (result, String::from_utf8(out).expect("utf-8 output"))
}

#[rstest]
#[case::status(&["sync", "status"], SyncAction::Status)]
#[case::set_folder(&["sync", "set-folder", "/srv/Sync"], SyncAction::SetFolder { path: "/srv/Sync".into() })]
#[case::disable(&["sync", "disable"], SyncAction::Disable)]
#[case::now(&["sync", "now"], SyncAction::Now)]
#[case::resolve_remote(&["sync", "resolve", "theme", "--take", "remote"], resolve("theme", SyncSide::Remote))]
#[case::resolve_local(&["sync", "resolve", "layouts/a.js", "--take", "local"], resolve("layouts/a.js", SyncSide::Local))]
fn the_sync_commands_parse(#[case] words: &[&str], #[case] action: SyncAction) {
    assert_eq!(
        parse_args(words.iter().copied()).expect("parses").mode,
        CliMode::Sync(action)
    );
}

#[test]
fn resolve_needs_a_side() {
    assert!(parse_args(["sync", "resolve", "theme"]).is_err());
}

#[rstest]
#[case::status(SyncAction::Status, None)]
#[case::disable(SyncAction::Disable, None)]
#[case::set_folder(SyncAction::SetFolder { path: "/srv".into() }, Some(ProFeature::ConfigSync))]
#[case::now(SyncAction::Now, Some(ProFeature::ConfigSync))]
#[case::resolve(resolve("theme", SyncSide::Local), Some(ProFeature::ConfigSync))]
fn only_the_commands_that_write_the_folder_need_pro(
    #[case] action: SyncAction,
    #[case] feature: Option<ProFeature>,
) {
    assert_eq!(required_feature_cli(&action), feature);
}

#[rstest]
#[case::set_folder(SyncAction::SetFolder { path: "/srv".into() })]
#[case::now(SyncAction::Now)]
#[case::resolve(resolve("theme", SyncSide::Remote))]
fn a_writing_command_without_a_licence_is_unavailable(#[case] action: SyncAction) {
    let fixture = Fixture::new();
    let (result, out) = run(&fixture.cli(locked()), action);
    let error = result.expect_err("locked");
    assert_eq!(error.message_id(), ids::ERROR_COMMAND_UNAVAILABLE);
    assert_eq!(error.exit_code(), 1);
    assert_eq!(out, "");
}

#[rstest]
#[case::status(SyncAction::Status)]
#[case::disable(SyncAction::Disable)]
#[case::now(SyncAction::Now)]
fn every_command_is_unavailable_where_sync_is_not_offered(#[case] action: SyncAction) {
    let fixture = Fixture::new();
    let (result, out) = run(
        &fixture.cli(FeatureAccess::unknown_platform()),
        action.clone(),
    );
    let error = result.expect_err("unsupported");
    assert_eq!(error.message_id(), ids::ERROR_COMMAND_UNAVAILABLE);
    assert_eq!(error.exit_code(), 1);
    assert_eq!(out, "");
}

#[cfg(unix)]
mod daemon {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::path::Path;
    use std::thread::JoinHandle;

    use super::*;
    use tessera_app_test_support::assert_eq;
    use tessera_pro::i18n::ids as pro_ids;

    /// Answers one control request with `reply` and hands back the request line.
    fn fake_daemon(runtime: &Path, reply: serde_json::Value) -> JoinHandle<String> {
        std::fs::create_dir_all(runtime).unwrap();
        let listener = UnixListener::bind(runtime.join("tessera-control.sock")).expect("bind");
        std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).expect("read");
            writeln!(&stream, "{reply}").expect("reply");
            line
        })
    }

    fn request(daemon: JoinHandle<String>) -> serde_json::Value {
        serde_json::from_str(&daemon.join().expect("daemon")).expect("json request")
    }

    fn off() -> serde_json::Value {
        serde_json::json!({
            "enabled": false, "folder": null, "label": "desk", "machine": "a".repeat(32),
            "seen": {}, "incomplete": {}, "waiting": [], "conflicts": [],
            "last_error": null, "last_export": null, "last_import": null,
        })
    }

    #[test]
    fn status_without_pro_reads_the_daemon_and_prints_sync_off() {
        let fixture = Fixture::new();
        let daemon = fake_daemon(
            &fixture.runtime(),
            serde_json::json!({"ok": true, "sync": off()}),
        );
        let (result, out) = run(&fixture.cli(locked()), SyncAction::Status);
        assert_eq!(request(daemon)["op"], "read_sync");
        assert_eq!(result, Ok(()));
        let machine = "a".repeat(32);
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            vec![
                fixture.line(pro_ids::CLI_SYNC_OFF, &[]),
                fixture.line(
                    pro_ids::CLI_SYNC_MACHINE,
                    &[("label", "desk"), ("machine", &machine)]
                ),
            ]
        );
    }

    /// The name and the text of a script come from the folder and go to a terminal.
    #[test]
    fn status_prints_no_control_character_of_a_script() {
        tessera_pro::i18n::register();
        let fixture = Fixture::new();
        let name = "layouts/a\u{1b}]0;title\u{7}\u{202e}\n.js";
        let mut report = off();
        report["enabled"] = true.into();
        report["last_error"] = format!("error-sync-file-unread: {name}").into();
        report["restored"] = serde_json::json!([format!("/home/ana/{name}")]);
        report["conflicts"] = serde_json::json!([{
            "key": name, "local": "one\n\ttwo", "remote": "\u{1b}[2Jthree",
            "machine": "b".repeat(32), "label": "laptop", "generation": 3,
        }]);
        let reply = serde_json::json!({"ok": true, "sync": report});
        let daemon = fake_daemon(&fixture.runtime(), reply);
        let (result, out) = run(&fixture.cli(licensed()), SyncAction::Status);
        request(daemon);
        assert_eq!(result, Ok(()));
        let hostile = |c: char| c != '\n' && c != '\t' && tessera_core::text::is_hostile(c);
        // Fluent puts its own isolation marks around an argument.
        let ours: String = out
            .chars()
            .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
            .collect();
        assert!(!ours.contains(hostile), "{ours:?}");
        assert!(ours.contains("layouts/a]0;title.js"), "{ours:?}");
        assert!(
            ours.contains("synced.\n/home/ana/layouts/a]0;title.js\n"),
            "{ours:?}"
        );
        assert!(
            ours.contains("one\n\ttwo") && ours.contains("[2Jthree"),
            "{ours:?}"
        );
        let removed = fixture.line(pro_ids::UI_SYNC_REMOVED, &[]);
        assert_eq!(ours.matches(&removed).count(), 1, "{ours:?}");
        assert!(ours.contains(&format!("[2Jthree ({removed})")), "{ours:?}");
    }

    #[test]
    fn status_prints_the_folder_times_machines_and_each_conflict_with_both_values() {
        let fixture = Fixture::new();
        let other = "b".repeat(32);
        let mut report = off();
        report["enabled"] = true.into();
        report["folder"] = "/srv/Sync".into();
        report["seen"] = serde_json::json!({ other.clone(): 3 });
        report["waiting"] = serde_json::json!([other.clone()]);
        report["last_export"] = 940.into();
        report["conflicts"] = serde_json::json!([{
            "key": "layouts/it's my; $(grid) & co.js", "answer_key": "0123456789abcdef:layouts/it's my; $(grid) & co.js", "local": "dark", "remote": null,
            "machine": other.clone(), "label": "laptop", "generation": 3,
        }]);
        let daemon = fake_daemon(
            &fixture.runtime(),
            serde_json::json!({"ok": true, "sync": report}),
        );
        let (result, out) = run(&fixture.cli(licensed()), SyncAction::Status);
        request(daemon);
        assert_eq!(result, Ok(()));
        let machine = "a".repeat(32);
        let ago = fixture.line(pro_ids::CLI_SYNC_AGO, &[("seconds", "60")]);
        let never = fixture.line(pro_ids::CLI_SYNC_NEVER, &[]);
        let absent = fixture.line(pro_ids::CLI_SYNC_ABSENT, &[]);
        let seen = format!("{other} (3)");
        assert_eq!(
            out.lines().collect::<Vec<_>>(),
            vec![
                fixture.line(pro_ids::CLI_SYNC_FOLDER, &[("folder", "/srv/Sync")]),
                fixture.line(
                    pro_ids::CLI_SYNC_MACHINE,
                    &[("label", "desk"), ("machine", &machine)]
                ),
                fixture.line(pro_ids::CLI_SYNC_LAST_EXPORT, &[("when", &ago)]),
                fixture.line(pro_ids::CLI_SYNC_LAST_IMPORT, &[("when", &never)]),
                fixture.line(pro_ids::CLI_SYNC_MACHINES, &[("machines", &seen)]),
                fixture.line(pro_ids::CLI_SYNC_WAITING, &[("machines", &other)]),
                fixture.line(
                    pro_ids::CLI_SYNC_CONFLICT,
                    &[
                        ("key", "layouts/it's my; $(grid) & co.js"),
                        ("local", "dark"),
                        ("label", "laptop"),
                        ("remote", &absent)
                    ]
                ),
                "  tessera sync resolve 0123456789abcdef --take local".to_owned(),
                "  tessera sync resolve 0123456789abcdef --take remote".to_owned(),
            ]
        );
    }

    #[test]
    fn resolve_sends_the_side_and_set_folder_the_path() {
        let fixture = Fixture::new();
        let ok = serde_json::json!({"ok": true, "sync": off()});
        let daemon = fake_daemon(&fixture.runtime(), ok.clone());
        let (result, _) = run(
            &fixture.cli(licensed()),
            resolve("layouts/a.js", SyncSide::Remote),
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            request(daemon),
            serde_json::json!({"op": "resolve_sync_conflict", "key": "layouts/a.js", "take_remote": true})
        );

        std::fs::remove_file(fixture.runtime().join("tessera-control.sock")).unwrap();
        let daemon = fake_daemon(&fixture.runtime(), ok);
        let (result, _) = run(
            &fixture.cli(licensed()),
            SyncAction::SetFolder {
                path: "/srv/Sync".into(),
            },
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            request(daemon),
            serde_json::json!({"op": "set_sync_folder", "folder": "/srv/Sync"})
        );
    }

    #[test]
    fn set_folder_succeeds_and_prints_the_error_of_the_first_sync() {
        let fixture = Fixture::new();
        let mut report = off();
        report["enabled"] = true.into();
        report["folder"] = "/srv/Sync".into();
        report["last_error"] = "the disk is full".into();
        let daemon = fake_daemon(
            &fixture.runtime(),
            serde_json::json!({"ok": true, "sync": report}),
        );
        let path = "/srv/Sync".into();
        let (result, out) = run(&fixture.cli(licensed()), SyncAction::SetFolder { path });
        request(daemon);
        assert_eq!(result, Ok(()));
        assert_eq!(
            out.lines().last(),
            Some(&*fixture.line(
                pro_ids::CLI_SYNC_LAST_ERROR,
                &[("error", "the disk is full")]
            ))
        );
    }

    #[test]
    fn a_refusal_of_the_daemon_ends_with_its_catalog_id() {
        let fixture = Fixture::new();
        let daemon = fake_daemon(
            &fixture.runtime(),
            serde_json::json!({
                "ok": false, "error": "error-sync-off", "error_id": "error-sync-off", "sync": off(),
            }),
        );
        let (result, _) = run(&fixture.cli(licensed()), SyncAction::Now);
        assert_eq!(request(daemon)["op"], "sync_now");
        assert_eq!(
            result.expect_err("refused").message_id(),
            ids::ERROR_SYNC_OFF
        );
    }

    #[test]
    fn names_and_versions_show_which_computer_to_update() {
        tessera_pro::i18n::register();
        let fixture = Fixture::new();
        let mut report = off();
        report["enabled"] = true.into();
        report["folder"] = "/srv/Sync".into();
        report["machines"] = serde_json::json!([
            {"machine":"1234567890","label":"desk","system":"Linux","format":1,"written_at_unix":1},
            {"machine":"abcdef9876","label":"tower","system":"Windows","format":3,"written_at_unix":2}
        ]);
        let daemon = fake_daemon(
            &fixture.runtime(),
            serde_json::json!({"ok":true,"sync":report}),
        );
        let (result, out) = run(&fixture.cli(licensed()), SyncAction::Status);
        request(daemon);
        result.unwrap();
        for line in [
            "desk · Linux",
            "tower · Windows",
            "Update Tessera on that computer",
            "Update Tessera on this computer",
            "12345678",
            "/srv/Sync/Tessera/machines",
        ] {
            assert!(out.contains(line), "{out}");
        }
        assert!(!out.contains("abcdef98"));
    }
}
