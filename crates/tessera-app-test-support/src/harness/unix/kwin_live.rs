// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script of this build in the live session of KDE Plasma.

use std::path::PathBuf;
use std::process::Command;

use tessera_backend::package::CompositorPackage;

/// The VM's installed KWin script predates this build; installs the shipped one and reloads it.
pub fn reload_kwin_script() {
    load_kwin_script(None);
}

/// Installs the shipped script, with the code of another release when `code` holds one, and loads it.
pub fn load_kwin_script(code: Option<&[u8]>) {
    let home = std::env::var("HOME").unwrap();
    let data = PathBuf::from(
        std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| format!("{home}/.local/share")),
    );
    tessera_backend_kwin::contracts::KwinCompositorPackage
        .install(&data)
        .unwrap();
    let gdbus = |path: &str, method: &str, args: &[&str]| {
        let out = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                path,
                "--method",
                method,
            ])
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.unloadScript",
        &["tessera-kwin-wayland"],
    );
    let main = data.join("kwin/scripts/tessera-kwin-wayland/contents/code/main.js");
    if let Some(code) = code {
        std::fs::write(&main, code).unwrap();
    }
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.loadScript",
        &[main.to_str().unwrap(), "tessera-kwin-wayland"],
    );
    // Not `Script<id>.run`: KWin numbers a new script by its script count, so after an unload the
    // id can name another loaded script's D-Bus object. `start` runs every loaded script not yet running.
    gdbus("/Scripting", "org.kde.kwin.Scripting.start", &[]);
}
