// SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, fs, io, path::PathBuf, process::Command};

const SOURCE: &str = "src/conformance/notice_events/NoticeListener.cs";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(notice_listener_assembly)");
    if !cfg!(windows) || env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed={SOURCE}");
    let assembly =
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR")).join("NoticeListener.dll");
    match fs::remove_file(&assembly) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => panic!("remove stale NoticeListener.dll: {error}"),
    }
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$ErrorActionPreference = 'Stop'; \
             $source = Get-Content -Raw -LiteralPath $env:NOTICE_LISTENER_SOURCE; \
             Add-Type -ReferencedAssemblies UIAutomationClient,UIAutomationTypes,WindowsBase \
             -TypeDefinition $source -OutputAssembly $env:NOTICE_LISTENER_OUTPUT -OutputType Library",
        ])
        .env("NOTICE_LISTENER_SOURCE", SOURCE)
        .env("NOTICE_LISTENER_OUTPUT", &assembly)
        .output()
        .expect("start compiler for NoticeListener.dll");
    assert!(
        output.status.success() && assembly.is_file(),
        "compile NoticeListener.dll ({}):\n{}{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    println!("cargo:rustc-cfg=notice_listener_assembly");
}
