// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn private_accessibility(directory: &std::path::Path) -> Accessibility {
    std::fs::write(directory.join("enabled"), "false").unwrap();
    Accessibility::enable(
        fake_setting_command(directory, "print('b ' + setting.read_text())"),
        fake_setting_command(directory, "setting.write_text(sys.argv[2])"),
        fake_setting_command(directory, "assert not pathlib.Path('/proc/' + (directory / 'writer').read_text()).exists()\nsetting.write_text(sys.argv[2])\n(directory / 'restored').write_text('writer reaped')"),
    ).unwrap()
}

fn interrupted_setup(child: &mut Child, deadline: Instant) -> io::Result<Option<ExitStatus>> {
    if child.stderr.take().is_some() {
        panic!("postspawn setup failure");
    }
    Reader::wait_until(child, deadline)
}

#[test]
fn a_postspawn_panic_keeps_the_writer_owned_until_drop_restores() {
    let directory = tempfile::tempdir().unwrap();
    let mut setting = private_accessibility(directory.path());
    setting.command.wait = interrupted_setup;
    let mut writer = fake_setting_command(directory.path(), "while True: time.sleep(1)");
    writer.stderr(Stdio::piped());
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        setting.command.run(&mut writer)
    }))
    .expect_err("postspawn setup must unwind");
    let pid = setting
        .command
        .child
        .as_ref()
        .expect("the writer stays owned")
        .id();
    std::fs::write(directory.path().join("writer"), pid.to_string()).unwrap();
    assert!(!directory.path().join("restored").exists());
    drop(setting);
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    assert_eq!(
        std::fs::read_to_string(directory.path().join("enabled")).unwrap(),
        "false"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("restored")).unwrap(),
        "writer reaped"
    );
}

#[rstest::rstest]
#[case::not_reaped(|_: &mut Child, _: Instant| Ok(None))]
#[case::reap_error(|_: &mut Child, _: Instant| Err(io::Error::other("reap unavailable")))]
fn an_unconfirmed_writer_blocks_restore_and_keeps_ownership(
    #[case] wait: for<'a> fn(&'a mut Child, Instant) -> io::Result<Option<ExitStatus>>,
) {
    let directory = tempfile::tempdir().unwrap();
    let mut setting = private_accessibility(directory.path());
    setting.command.wait = wait;
    let started = Instant::now();
    assert!(
        setting
            .command
            .run(&mut fake_setting_command(
                directory.path(),
                "while True: time.sleep(1)"
            ))
            .is_err()
    );
    let pid = setting
        .command
        .child
        .as_ref()
        .expect("unconfirmed writer remains owned")
        .id();
    std::fs::write(directory.path().join("writer"), pid.to_string()).unwrap();
    let failed = setting
        .restore()
        .expect_err("no restore without confirmed reap");
    assert_eq!(failed.kind(), io::ErrorKind::TimedOut);
    assert!(setting.command.child.is_some());
    assert!(std::path::Path::new(&format!("/proc/{pid}")).exists());
    assert!(!directory.path().join("restored").exists());
    assert_eq!(
        std::fs::read_to_string(directory.path().join("enabled")).unwrap(),
        "true"
    );
    setting.command.wait = Reader::wait_until;
    setting
        .restore()
        .expect("restore only after a confirmed reap");
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    assert_eq!(
        std::fs::read_to_string(directory.path().join("enabled")).unwrap(),
        "false"
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("restored")).unwrap(),
        "writer reaped"
    );
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[test]
fn a_partial_reader_line_hits_the_deadline_and_reaps_its_child() {
    let started = Instant::now();
    let pid = std::cell::Cell::new(None);
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let reader = Reader::spawn(
            "import time; print('ready', 'partial', sep=chr(10), end='', flush=True); time.sleep(30)",
        ).expect("the private reader starts");
        pid.set(Some(reader.child.id()));
        assert_eq!(reader.line(ANSWER_WAIT), "ready");
        reader.line(Duration::from_millis(50))
    }));
    let error = failed.expect_err("an incomplete line must reach its deadline");
    let reason = error
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| error.downcast_ref::<&str>().copied())
        .expect("the deadline has a reason");
    assert!(reason.contains("response deadline: Timeout"), "{reason}");
    assert!(started.elapsed() < Duration::from_secs(8));
    let pid = pid.get().expect("the case started its own child");
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "the reader left its child alive or unreaped"
    );
}

fn fake_setting_command(directory: &std::path::Path, script: &str) -> Command {
    let mut command = Command::new("/usr/bin/python3");
    command
        .args(["-I", "-c"])
        .arg(format!(
            "import os, pathlib, sys, time\ndirectory = pathlib.Path(sys.argv[1])\nsetting = directory / 'enabled'\n{script}"
        ))
        .arg(directory);
    command
}

#[rstest::rstest]
#[case::disabled("false")]
#[case::enabled("true")]
fn a_forced_reader_shutdown_restores_the_original_accessibility_value(#[case] original: &str) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, original).expect("the original setting");
    let accessibility = Accessibility::enable(
        fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
        fake_setting_command(directory.path(), "setting.write_text(sys.argv[2])"),
        fake_setting_command(directory.path(), "assert not pathlib.Path('/proc/' + (directory / 'reader').read_text()).exists()\nsetting.write_text(sys.argv[2])"),
    ).expect("the parent enables the private setting");
    let started = Instant::now();
    let mut reader = Reader::spawn("import time; print('ready', flush=True); time.sleep(30)")
        .expect("the private reader starts");
    let pid = reader.child.id();
    std::fs::write(directory.path().join("reader"), pid.to_string()).unwrap();
    reader.accessibility = Some(accessibility);
    assert_eq!(reader.line(ANSWER_WAIT), "ready");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), "true");
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(reader)))
        .expect_err("forced shutdown must remain a failure");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert!(started.elapsed() < Duration::from_secs(8));
    assert!(
        !std::path::Path::new(&format!("/proc/{pid}")).exists(),
        "forced shutdown left the reader alive or unreaped"
    );
}

#[rstest::rstest]
#[case::disabled_delayed(
    "false",
    "while not (directory / 'late-write').exists(): time.sleep(0.01)\nsetting.write_text('late')"
)]
#[case::enabled_delayed(
    "true",
    "while not (directory / 'late-write').exists(): time.sleep(0.01)\nsetting.write_text('late')"
)]
#[case::disabled_hung("false", "while True: time.sleep(1)")]
#[case::enabled_hung("true", "while True: time.sleep(1)")]
fn a_setting_writer_is_reaped_before_restoration(#[case] original: &str, #[case] hang: &str) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, original).unwrap();
    let started = Instant::now();
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Accessibility::enable(
            fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
            fake_setting_command(directory.path(), &format!(
                "(directory / 'writer').write_text(str(os.getpid()))\nsetting.write_text('true')\n{hang}"
            )),
            fake_setting_command(directory.path(), "assert not pathlib.Path('/proc/' + (directory / 'writer').read_text()).exists()\nsetting.write_text(sys.argv[2])\n(directory / 'restored').write_text('writer reaped')"),
        ).expect("read the private original");
    })).expect_err("a writer deadline remains a failure");
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(directory.path().join("restored")).unwrap(),
        "writer reaped"
    );
    let pid = std::fs::read_to_string(directory.path().join("writer")).unwrap();
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    std::fs::write(
        directory.path().join("late-write"),
        "released after restore",
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&setting).unwrap(), original);
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[rstest::rstest]
#[case::restored(3, "setting.write_text(sys.argv[2])", true)]
#[case::wrong_status(1, "setting.write_text(sys.argv[2])", false)]
#[case::restore_failed(3, "sys.exit(1)", false)]
#[case::restore_hung(3, "time.sleep(30)", false)]
fn unavailable_requires_a_reaped_status_three_and_successful_restore(
    #[case] status: i32,
    #[case] restore: &str,
    #[case] unavailable: bool,
) {
    let directory = tempfile::tempdir().expect("private setting");
    let setting = directory.path().join("enabled");
    std::fs::write(&setting, "false").unwrap();
    let accessibility = Accessibility::enable(
        fake_setting_command(directory.path(), "print('b ' + setting.read_text())"),
        fake_setting_command(directory.path(), "setting.write_text(sys.argv[2])"),
        fake_setting_command(directory.path(), &format!(
            "assert not pathlib.Path('/proc/' + (directory / 'reader').read_text()).exists()\n(directory / 'restore').write_text(str(os.getpid()))\n{restore}"
        )),
    ).unwrap();
    let mut reader = Reader::spawn(&format!(
        "import sys; print('UNRUN: missing prerequisite', flush=True); sys.exit({status})"
    ))
    .unwrap();
    let pid = reader.child.id();
    std::fs::write(directory.path().join("reader"), pid.to_string()).unwrap();
    reader.accessibility = Some(accessibility);
    assert_eq!(reader.line(ANSWER_WAIT), "UNRUN: missing prerequisite");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        reader.restore_unavailable()
    }));
    assert_eq!(result.is_ok(), unavailable);
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    if unavailable {
        assert_eq!(std::fs::read_to_string(&setting).unwrap(), "false");
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(reader)))
        .expect_err("a nonzero reader exit cannot pass ordinary shutdown");
    let restore_pid = std::fs::read_to_string(directory.path().join("restore")).unwrap();
    assert!(!std::path::Path::new(&format!("/proc/{restore_pid}")).exists());
}
