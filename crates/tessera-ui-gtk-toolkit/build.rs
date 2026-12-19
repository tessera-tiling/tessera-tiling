// SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, path::PathBuf, process::Command};

/// The shipped icons stay with the neutral crate, which the tray and the
/// packages read too; the resource bundle takes the window mark from there.
const ICON_SOURCE_DIR: &str = "../tessera-ui";

fn main() {
    // The crate is empty off Linux; its resource bundle is only included there.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }
    println!("cargo:rerun-if-changed=icons.gresource.xml");
    let deps = Command::new("glib-compile-resources")
        .args(["icons.gresource.xml", "--sourcedir", ICON_SOURCE_DIR])
        .arg("--generate-dependencies")
        .output()
        .expect("glib-compile-resources must be installed");
    assert!(deps.status.success(), "could not compile icon resources");
    for line in String::from_utf8_lossy(&deps.stdout)
        .lines()
        .filter(|l| !l.is_empty())
    {
        println!("cargo:rerun-if-changed={line}");
    }
    let output =
        PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("tessera-icons.gresource");
    let status = Command::new("glib-compile-resources")
        .args([
            "icons.gresource.xml",
            "--sourcedir",
            ICON_SOURCE_DIR,
            "--target",
        ])
        .arg(output)
        .status()
        .expect("glib-compile-resources must be installed");
    assert!(status.success(), "could not compile icon resources");
}
