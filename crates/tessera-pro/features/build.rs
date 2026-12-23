// SPDX-License-Identifier: Elastic-2.0
//! Generates the message id constants of the Pro catalogs and the table of their locales.

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=i18n");
    let source = fs::read_to_string("i18n/en/tessera-pro.ftl").expect("reference catalog");
    let resource = fluent_syntax::parser::parse(source.as_str()).expect("valid Fluent catalog");
    let mut ids = String::new();
    let mut names = Vec::new();
    for entry in resource.body {
        if let fluent_syntax::ast::Entry::Message(message) = entry {
            let id = message.id.name;
            let name = id.replace('-', "_").to_ascii_uppercase();
            ids.push_str(&format!(
                "pub const {name}: tessera_i18n::Message = tessera_i18n::Message::from_bundle({id:?});\n"
            ));
            names.push(name);
        }
    }
    ids.push_str(&format!(
        "pub const ALL: &[tessera_i18n::Message] = &[{}];\n",
        names.join(", ")
    ));
    let mut locales: Vec<String> = fs::read_dir("i18n")
        .expect("catalog directory")
        .map(|entry| {
            entry
                .expect("catalog entry")
                .file_name()
                .into_string()
                .expect("locale name")
        })
        .collect();
    locales.sort();
    let mut sources = String::from("match locale {\n");
    for locale in &locales {
        println!("cargo:rerun-if-changed=i18n/{locale}/tessera-pro.ftl");
        sources.push_str(&format!(
            "    {locale:?} => Some(include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/i18n/{locale}/tessera-pro.ftl\"))),\n"
        ));
    }
    sources.push_str("    _ => None,\n}\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    fs::write(out.join("ids.rs"), ids).expect("write catalog constants");
    fs::write(out.join("sources.rs"), sources).expect("write catalog sources");
}
