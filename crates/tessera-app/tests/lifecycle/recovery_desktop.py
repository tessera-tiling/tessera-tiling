# SPDX-License-Identifier: GPL-3.0-or-later
"""Run login and three independent recovery cases in a disposable desktop build."""

import argparse
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import time


def replace(source, anchor, code):
    text = source.read_text(encoding="utf-8")
    if text.count(anchor) != 1:
        raise RuntimeError(f"Expected one {anchor!r} in {source}")
    source.write_text(text.replace(anchor, code), encoding="utf-8")


def instrument(src):
    shutil.copyfile(Path(__file__).with_name("recovery_probe.rs"), src / "recovery_probe.rs")
    with (src / "lib.rs").open("a", encoding="utf-8") as lib:
        lib.write("\nmod recovery_probe;\n")

    # Observe presentation even when the window closes before the assertion.
    controller = src.parents[1] / "tessera-ui/src/preferences/window_controller/lifecycle.rs"
    present = "host.apply(WindowCommand::Present);"
    replace(controller, present, """
        if std::env::var("TESSERA_TEST_CASE").as_deref() == Ok("login") {
            std::fs::write(std::env::var_os("TESSERA_TEST_WINDOW").unwrap(), "shown").unwrap();
        }
        """ + present)
    replace(src / "runtime/hud_controller.rs",
            "notifier.try_notify_content(APP_NAME, &message, localizer),",
            """notifier.try_notify_content(APP_NAME, &message, localizer).inspect(|_| {
                crate::recovery_probe::delivered(&message);
            }),""")
    replace(src / "wiring/events/reconcile.rs", "let mut tick = if deadline_due {", """
        let mut tick = if crate::recovery_probe::fail_tick() {
            Err(tessera_backend::BackendError::malformed("test", "connection lost"))
        } else if deadline_due {""")

    tray = src / "wiring/tray.rs"
    create = "finish_tray_spawn(session, locale, result)"
    replace(tray, create, "if result.is_ok() { crate::recovery_probe::shown(&tree); }\n    " + create)
    update = "handle.update(icon, &tree, &drawn)"
    replace(tray, update, update + ".inspect(|_| crate::recovery_probe::shown(&tree))")
    startup = src / "wiring/startup.rs"
    load = "    let language = crate::ProcessLanguage::default();"
    replace(startup, load, """
    assert_eq!(ui.id.as_str(), std::env::var("TESSERA_TEST_UI").unwrap(), "wrong provider");
    #[cfg(target_os = "linux")]
    if ui.id == tessera_ui::UiProviderId::ADWAITA {
        tessera_backend_gnome::doubles::gnome_live::admit_once();
    }
""" + load)
    start = "    let initial_style = session"
    replace(startup, start, """
    use crate::recovery_probe::{self, Press};
    let case = std::env::var("TESSERA_TEST_CASE").unwrap();
    assert!(std::env::args().any(|arg| arg == "--autostart"));
    assert!(!open_preferences);
    assert!(session.missing_tiling_operations().is_empty(), "incomplete backend");
    if crate::platform::restarted_after_loss() {
        assert_ne!(case, "login");
        assert!(!session.stopped() && session.store.fault.is_none());
        assert_eq!(startup_feedback.len(), 1);
        recovery_probe::record("replacement");
        return Ok(());
    }
    assert!(!std::path::Path::new(&std::env::var_os("TESSERA_TEST_RESULT").unwrap()).exists(),
            "replacement lost its restart marker");
    assert_eq!(session.store.fault.is_some(), case == "login");
    if case == "login" {
        assert_eq!(startup_feedback.len(), 1);
    }
""" + start)
    configure = "    configure_preferences(\n"
    replace(startup, configure, """
    let change = Rc::new(on_change);
    let forward = change.clone();
    let on_change = move |value| forward(value);
""" + configure)
    install = "    poller::install(poller::PollContext {"
    replace(startup, install, """
    if case != "login" {
        recovery_probe::arm();
    }
    let client = session.clone();
    let tray = tray_loop.handle.clone();
    let send = tray_loop.on_tray_action.clone();
    let running = application.clone();
    let started = std::time::Instant::now();
    application.timers().every(std::time::Duration::from_millis(200), Box::new(move || {
        if started.elapsed().as_secs() < 3 || (case != "login" && !client.borrow().stopped()) {
            return true;
        }
        assert!(tray.borrow().is_some(), "no tray for {case}");
        let press = recovery_probe::check(&client.borrow(), &case);
        recovery_probe::record(&case);
        match press {
            Press::Tray(action) => send(action),
            Press::Band(input) => change(input).unwrap(),
            Press::Quit => running.lifecycle().quit(),
        }
        false
    }));
""" + install)


LINUX = {"gnome": "gtk", "xfce": "gtk", "kde": "qt"}


def require_machine(machine, env):
    flag = "TESSERA_DISPOSABLE_DESKTOP"
    if env.get(flag) != "1":
        raise SystemExit(f"UNRUN: {machine} needs {flag}=1")
    if machine in LINUX:
        display = "DISPLAY" if machine == "xfce" else "WAYLAND_DISPLAY"
        if (sys.platform.startswith("linux") and env.get(display)
                and machine in env.get("XDG_CURRENT_DESKTOP", "").lower()):
            return
    elif sys.platform == {"macos": "darwin", "windows": "win32"}[machine]:
        return
    raise SystemExit(f"UNRUN: missing {machine} session")


def verify(case, events):
    expected = [case] if case == "login" else [case, "replacement"]
    if events != expected:
        raise RuntimeError(f"{case}: expected {expected}, received {events}")


def smoke_binary(binary, work):
    template = Path(os.environ["TESSERA_SMOKE_TEMPLATE"]).resolve(strict=True)
    bundle = work / "Tessera.app"
    with (template / "Contents/Info.plist").open("rb") as info:
        metadata = plistlib.load(info)
    if metadata["CFBundleIdentifier"] != "app.tesseratiling.Smoke":
        raise SystemExit("UNRUN: expected the Smoke bundle")
    shutil.copytree(template, bundle, symlinks=True)
    executable = bundle / "Contents/MacOS/tessera"
    executable.unlink()
    shutil.copy2(binary, executable)
    subprocess.run(["codesign", "--force", "--sign", os.environ["TESSERA_CODESIGN_IDENTITY"],
                    str(bundle)], check=True)
    return executable


def exercise(binary, home, case, machine):
    home.mkdir()
    config = (home / "Library/Application Support/Tessera" if sys.platform == "darwin"
              else home / "config/tessera")
    config.mkdir(parents=True)
    text = "layouts: [tall]\n" + ("\n" * 12 + "window-max-count: ]\n" if case == "login" else "")
    path = config / "tessera.yml"
    path.write_text(text, encoding="utf-8")
    result = home / "result"
    window = home / "window"
    env = dict(os.environ, HOME=str(home), CFFIXED_USER_HOME=str(home),
               XDG_CONFIG_HOME=str(home / "config"), XDG_STATE_HOME=str(home / "state"),
               TESSERA_UI_PLUGIN_DIR=str(binary.parent), TESSERA_TEST_CASE=case,
               TESSERA_TEST_RESULT=str(result), TESSERA_TEST_WINDOW=str(window))
    env["TESSERA_TEST_UI"] = {"gnome": "adwaita", "kde": "qt", "xfce": "gtk",
                              "macos": "appkit", "windows": "winui"}[machine]
    if machine in LINUX:
        env.setdefault("XDG_DATA_HOME", str(Path.home() / ".local/share"))
    env.pop("TESSERA_RELAUNCH", None)
    try:
        subprocess.run([str(binary), "--autostart"], env=env, check=True, timeout=150)
    except subprocess.SubprocessError as error:
        events = result.read_text().splitlines() if result.exists() else []
        raise RuntimeError(f"{case}: {error}, received {events}") from error
    # Unix exec waits for the replacement. Windows and macOS spawn a new process.
    deadline = time.monotonic() + 30
    while case != "login" and result.exists() and time.monotonic() < deadline:
        if "replacement" in result.read_text().splitlines():
            break
        time.sleep(0.2)
    verify(case, result.read_text().splitlines() if result.exists() else [])
    if window.exists() or (case == "login" and path.read_text(encoding="utf-8") != text):
        raise RuntimeError("login presented a window or changed the configuration")
    print(f"PASS recovery_desktop {case}", flush=True)


def run(machine):
    require_machine(machine, os.environ)
    target = Path(os.environ["CARGO_TARGET_DIR"]).resolve(strict=True)
    if target.is_relative_to(Path.cwd()) and target.relative_to(Path.cwd()).parts[:1] != ("target",):
        raise ValueError("Use a target outside the checkout or under target/")
    if sys.platform.startswith("linux") and target.is_relative_to("/tmp"):
        raise SystemExit("UNRUN: target on temporary storage")
    slot = target / "paused-live-1"
    slot.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=slot) as folder:
        work = Path(folder)
        root = work / "src"
        shutil.copytree(Path.cwd(), root, ignore=shutil.ignore_patterns(
            ".git", ".worktrees", "target", "wiki", "node_modules"))
        app = root / "crates/tessera-app"
        instrument(app / "src")
        if machine in LINUX:
            replace(app / "Cargo.toml", "tessera-backend-gnome = { workspace = true }",
                    'tessera-backend-gnome = { workspace = true, features = ["test-doubles"] }')
        build = work / "build"
        tmp = work / "tmp"
        tmp.mkdir()
        env = dict(os.environ, CARGO_TARGET_DIR=str(build), TMPDIR=str(tmp), TEMP=str(tmp), TMP=str(tmp))
        for source in (root / "crates").rglob("*"):
            if source.is_file():
                source.touch()
        packages = ["-p", "tessera-app"]
        if machine in LINUX:
            packages.extend(["-p", "tessera-ui-plugin-" + LINUX[machine]])
        subprocess.run(["cargo", "build", "--locked", *packages], cwd=root, env=env, check=True)
        binary = build / "debug" / ("tessera-gui.exe" if machine == "windows" else "tessera")
        if machine == "macos":
            binary = smoke_binary(binary, work)
        for case in ("login", "notice", "band", "tray"):
            exercise(binary, work / case, case, machine)


if __name__ == "__main__":
    # Nextest target runner for the lifecycle test in the same Smoke identity.
    if sys.argv[1:2] == ["--smoke-runner"]:
        require_machine("macos", os.environ)
        target = Path(os.environ["CARGO_TARGET_DIR"]).resolve(strict=True)
        with tempfile.TemporaryDirectory(dir=target) as folder:
            test = smoke_binary(Path(sys.argv[2]).resolve(strict=True), Path(folder))
            raise SystemExit(subprocess.call([str(test), *sys.argv[3:]]))
    parser = argparse.ArgumentParser()
    parser.add_argument("machine", choices=[*LINUX, "macos", "windows"])
    try:
        run(parser.parse_args().machine)
    except KeyError as error:
        raise SystemExit(f"UNRUN: missing desktop setting {error}") from error
