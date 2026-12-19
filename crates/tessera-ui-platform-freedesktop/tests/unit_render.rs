// SPDX-License-Identifier: GPL-3.0-or-later
//! The systemd unit that is rendered for an executable, and `service install`/`uninstall`
//! over a fake service manager: nothing here contacts systemd or touches the user's files.
#![cfg(target_os = "linux")]

use std::path::Path;

use tessera_ui_platform_freedesktop::autostart::{ServiceVerb, execute, render_unit};

#[path = "support/autostart_fixture.rs"]
mod autostart_fixture;

use autostart_fixture::{FakeServiceManager, NO_DATA_DIR, SHIPPED, paths};

fn get_unit_directive(content: &str, section: &str, key: &str) -> Option<String> {
    let mut in_target_section = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_target_section = &trimmed[1..trimmed.len() - 1] == section;
            continue;
        }
        if !in_target_section {
            continue;
        }
        match trimmed.split_once('=') {
            Some((k, v)) if k.trim() == key => return Some(v.trim().to_string()),
            _ => {}
        }
    }
    None
}

/// The unit [`SHIPPED`] describes, rendered for `executable`.
fn rendered(executable: &Path) -> String {
    render_unit(&SHIPPED, Path::new(NO_DATA_DIR), executable).unwrap()
}

#[test]
fn render_unit_preserves_metadata_and_sandbox_while_rewriting_execstart() {
    let custom_exe = Path::new("/opt/custom path/tessera");
    let rendered = rendered(custom_exe);

    // ExecStart is properly escaped and quoted
    assert!(rendered.contains(r#"ExecStart="/opt/custom path/tessera" --autostart"#));

    // Other directives and sections are completely preserved
    for (section, key, value) in [
        ("Service", "Type", "notify"),
        ("Unit", "PartOf", "graphical-session.target"),
        ("Unit", "ConditionEnvironment", "DISPLAY"),
        ("Install", "WantedBy", "graphical-session.target"),
        ("Service", "NoNewPrivileges", "yes"),
    ] {
        assert_eq!(
            get_unit_directive(&rendered, section, key).as_deref(),
            Some(value),
            "{section}.{key}"
        );
    }
}

#[test]
fn render_unit_refuses_an_executable_that_could_inject_a_directive() {
    assert!(
        render_unit(
            &SHIPPED,
            Path::new(NO_DATA_DIR),
            Path::new("/bin/tessera\nExecStart=/bin/other")
        )
        .is_err()
    );
}

#[test]
fn uninstall_removes_unit_written_for_a_previous_executable() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
    std::fs::write(&unit, rendered(Path::new("/usr/local/bin/tessera"))).unwrap();
    let manager = FakeServiceManager::default();

    execute(
        ServiceVerb::Uninstall,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(!unit.exists());
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["daemon-reload".to_string()]]
    );
}

#[test]
fn uninstall_disables_an_enabled_unit_before_removing_it() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
    std::fs::write(&unit, rendered(Path::new("/usr/bin/tessera"))).unwrap();
    let manager = FakeServiceManager::with_enabled(true);

    execute(
        ServiceVerb::Uninstall,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(!unit.exists());
    assert_eq!(
        *manager.executed.borrow(),
        vec![
            vec!["disable".to_string(), "tessera.service".to_string()],
            vec!["daemon-reload".to_string()]
        ]
    );
}

#[test]
fn uninstall_failure_to_disable_keeps_the_unit_file() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
    std::fs::write(&unit, rendered(Path::new("/usr/bin/tessera"))).unwrap();
    let manager = FakeServiceManager::with_enabled(true).failing_on("disable");

    assert!(
        execute(
            ServiceVerb::Uninstall,
            &paths(&unit, Path::new("/usr/bin/tessera")),
            &SHIPPED,
            &manager
        )
        .is_err()
    );
    assert!(unit.exists(), "unit must be kept if disable fails");
}

#[test]
fn uninstall_refuses_a_unit_it_does_not_own() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
    std::fs::write(&unit, "# Custom user unit").unwrap();
    let manager = FakeServiceManager::default();

    assert!(
        execute(
            ServiceVerb::Uninstall,
            &paths(&unit, Path::new("/usr/bin/tessera")),
            &SHIPPED,
            &manager
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(&unit).unwrap(),
        "# Custom user unit"
    );
    assert!(manager.executed.borrow().is_empty());
}

#[test]
fn explicit_install_never_enables_or_starts_and_replaces_its_own_unit() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::new();
    let exe = Path::new("/opt/Tessera app/tessera");
    execute(ServiceVerb::Install, &paths(&path, exe), &SHIPPED, &manager).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), rendered(exe));
    // An older Tessera-written unit (other ExecStart) is replaced, not refused.
    let moved = Path::new("/usr/bin/tessera");
    execute(
        ServiceVerb::Install,
        &paths(&path, moved),
        &SHIPPED,
        &manager,
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), rendered(moved));
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["daemon-reload".to_string()]; 2]
    );
    execute(
        ServiceVerb::Uninstall,
        &paths(&path, moved),
        &SHIPPED,
        &manager,
    )
    .unwrap();
    assert!(!path.exists());
}

#[test]
fn install_refuses_a_unit_it_does_not_own() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit.parent().unwrap()).unwrap();
    std::fs::write(&unit, "# Custom user unit").unwrap();
    let manager = FakeServiceManager::default();

    assert!(
        execute(
            ServiceVerb::Install,
            &paths(&unit, Path::new("/usr/bin/tessera")),
            &SHIPPED,
            &manager
        )
        .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(&unit).unwrap(),
        "# Custom user unit"
    );
    assert!(manager.executed.borrow().is_empty());
}

#[test]
fn render_unit_replaces_a_relocated_managed_exec_start() {
    let dir = tempfile::tempdir().unwrap();
    let data_dir = dir.path().join("data");
    std::fs::create_dir(&data_dir).unwrap();
    std::fs::write(
        data_dir.join(tessera_ui_platform_freedesktop::autostart::UNIT),
        "[Unit]\nDescription=Tessera\n\n[Service]\nExecStart=\"/opt/old/tessera\" --autostart\n",
    )
    .unwrap();

    let rendered = render_unit(&SHIPPED, &data_dir, Path::new("/opt/new/tessera")).unwrap();

    assert!(rendered.contains("ExecStart=\"/opt/new/tessera\" --autostart"));
    assert!(!rendered.contains("/opt/old/tessera"));
}
