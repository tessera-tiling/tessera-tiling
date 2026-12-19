// SPDX-License-Identifier: GPL-3.0-or-later
//! Global shortcuts: executes the shipped `extension.js` under `node` against fake Shell objects
//! (`tests/js/hotkeys.mjs`): accelerators are grabbed through `Meta.Display.grab_accelerator`,
//! every refusal is a named collision, a press reaches only its connection, and a grab ends with
//! its connection. Node is required to run these tests.

#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::process::Command;

fn core_hotkey_vectors() -> Vec<(String, bool)> {
    use std::collections::HashSet;
    use tessera_backend::facets::{KeyChord, Modifiers};
    use tessera_backend_gnome::hotkeys::{accelerator, is_unmodified_text_key};

    let mut keys: Vec<String> = tessera_core::actions::keys::named_key_spellings()
        .map(String::from)
        .collect();
    keys.extend([",", ".", "-", "=", "[", "]", ";", "'", "/", "\\", "`"].map(String::from));
    keys.extend(('a'..='z').chain('0'..='9').map(String::from));
    keys.extend((1..=tessera_core::actions::keys::MAX_FUNCTION_KEY).map(|n| format!("f{n}")));

    let mut seen = HashSet::new();
    keys.into_iter()
        .filter_map(|key| {
            let chord = KeyChord {
                key,
                modifiers: Modifiers::default(),
            };
            let acc = accelerator(&chord)?;
            seen.insert(acc.clone())
                .then(|| (acc, is_unmodified_text_key(&chord)))
        })
        .collect()
}

#[test]
fn accelerators_are_grabbed_through_the_shell_and_every_refusal_is_named() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new("node")
        .arg(manifest.join("tests/js/hotkeys.mjs"))
        .arg(manifest.join("extension/extension.js"))
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .env(
            "TESSERA_HOTKEY_VECTORS",
            serde_json::to_string(&core_hotkey_vectors()).unwrap(),
        )
        .output()
        .expect("node is required for the GNOME shortcut contract tests");
    assert!(
        output.status.success(),
        "hotkeys.mjs failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Every key the daemon can name, bare: the extension's own classification of its accelerator
/// must equal the daemon's `is_unmodified_text_key`, or a grab one side refuses the other lets in.
#[test]
fn extension_refuses_exactly_the_bare_keys_the_daemon_refuses() {
    use tessera_backend_gnome::hotkeys::keysym_name;

    let vectors = core_hotkey_vectors();
    for key in tessera_core::actions::keys::named_key_spellings() {
        assert!(
            keysym_name(key).is_some(),
            "{key}: a core key has no keysym name"
        );
    }
    for foreign in ["", "nonsense-key", "f0", "f36", "fx", "ab"] {
        assert_eq!(keysym_name(foreign), None, "{foreign}");
    }
    assert!(vectors.iter().any(|(_, text)| *text) && vectors.iter().any(|(_, text)| !*text));
    let policy = tessera_backend_gnome::protocol::extension_policy();

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let script = r#"
        const { loadModule } = await import(`file://${process.env.FAKE_GI}`);
        globalThis.__gi = new Proxy({}, { get: () => ({ _promisify() {}, InputStream: { prototype: {} }, OutputStream: { prototype: {} }, WindowType: {} }) });
        const { normalizeAccelerator: normalize, isUnmodifiedTextKey: isText } = await loadModule(process.env.EXTENSION, 'hotkeys.js');
        const wrong = JSON.parse(process.env.VECTORS).filter(([acc, text]) => isText(normalize(acc)) !== text);
        if (wrong.length) { console.log(JSON.stringify(wrong)); process.exit(1); }
        const keyNames = JSON.parse(process.env.KEY_NAMES);
        const modifierNames = JSON.parse(process.env.MODIFIER_NAMES);
        const wrongKeys = Object.entries(keyNames).filter(([name, canonical]) =>
            normalize(`<Control>${name.toUpperCase()}`) !== `${modifierNames.control}|${canonical}`);
        const wrongModifiers = Object.entries(modifierNames).filter(([alias, canonical]) =>
            normalize(`<${alias.toUpperCase()}>a`) !== `${canonical}|a`);
        if (wrongKeys.length || wrongModifiers.length) {
            console.log(JSON.stringify({ wrongKeys, wrongModifiers }));
            process.exit(1);
        }
    "#;
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .env("FAKE_GI", manifest.join("tests/js/fake_gi.mjs"))
        .env("EXTENSION", manifest.join("extension/extension.js"))
        .env("VECTORS", serde_json::to_string(&vectors).unwrap())
        .env(
            "KEY_NAMES",
            serde_json::to_string(&policy["hotkeys"]["key_names"]).unwrap(),
        )
        .env(
            "MODIFIER_NAMES",
            serde_json::to_string(&policy["hotkeys"]["modifier_names"]).unwrap(),
        )
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .output()
        .expect("node is required for the GNOME shortcut contract tests");
    assert!(
        output.status.success(),
        "extension and daemon disagree on (accelerator, bare text key): {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
