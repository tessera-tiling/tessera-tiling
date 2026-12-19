// SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=i18n");
    println!("cargo:rerun-if-changed=i18n/en/tessera.ftl");
    let source = fs::read_to_string("i18n/en/tessera.ftl").expect("reference catalog");
    let resource = fluent_syntax::parser::parse(source.as_str()).expect("valid Fluent catalog");
    let mut output = String::new();
    let mut names = Vec::new();
    for entry in resource.body {
        if let fluent_syntax::ast::Entry::Message(message) = entry {
            let id = message.id.name;
            let name = id.replace('-', "_").to_ascii_uppercase();
            output.push_str(&format!(
                "pub const {name}: crate::Message = crate::Message::from_catalog({id:?});\n"
            ));
            names.push(name);
        }
    }
    output.push_str(&format!(
        "pub const ALL: &[crate::Message] = &[{}];\n",
        names.join(", ")
    ));
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("ids.rs"),
        output,
    )
    .expect("write catalog constants");
}
