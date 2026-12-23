// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// The skills extension: the catalog directly, then through the transport.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{FakePort, start};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tessera_mcp::policy::Policy;
use tessera_mcp::server::TesseraServer;
use tessera_mcp::skills::{Catalog, CatalogError, Skill, SkillFile, SkillsError};

fn skills_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("skills")
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn listed(catalog: &Catalog) -> Vec<Value> {
    catalog.list(None).unwrap()["skills"]
        .as_array()
        .unwrap()
        .clone()
}

fn files_on_disk(dir: &Path, prefix: &str, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().into_string().unwrap();
        let path = format!("{prefix}/{name}");
        if entry.file_type().unwrap().is_dir() {
            files_on_disk(&entry.path(), &path, out);
        } else {
            out.insert(path);
        }
    }
}

#[test]
fn list_returns_the_three_bundled_skills_with_frontmatter_verbatim() {
    let catalog = Catalog::bundled().unwrap();
    let skills = listed(&catalog);
    let names: Vec<_> = skills
        .iter()
        .map(|s| s["frontmatter"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "tessera-layout-authoring",
            "tessera-rules-and-troubleshooting",
            "tessera-window-management"
        ]
    );
    for skill in &skills {
        let name = skill["frontmatter"]["name"].as_str().unwrap();
        let text = fs::read_to_string(skills_root().join(name).join("SKILL.md")).unwrap();
        let yaml = text
            .strip_prefix("---\n")
            .unwrap()
            .split_once("\n---\n")
            .unwrap()
            .0;
        let expected: Value = serde_saphyr::from_str(yaml).unwrap();
        assert_eq!(skill["frontmatter"], expected, "{name}");
        assert_eq!(skill["frontmatter"]["license"], "LicenseRef-Tessera-EULA");
    }
}

#[test]
fn digests_match_the_bytes_and_the_manifest_is_complete() {
    for skill in listed(&Catalog::bundled().unwrap()) {
        let name = skill["frontmatter"]["name"].as_str().unwrap();
        let mut on_disk = BTreeSet::new();
        files_on_disk(&skills_root().join(name), "", &mut on_disk);
        let mut seen = BTreeSet::new();
        for resource in skill["resources"].as_array().unwrap() {
            let uri = resource["uri"].as_str().unwrap();
            let relative = uri.strip_prefix(&format!("skill://{name}")).unwrap();
            let bytes = fs::read(
                skills_root()
                    .join(name)
                    .join(relative.trim_start_matches('/')),
            )
            .unwrap();
            assert_eq!(
                resource["digest"],
                format!("sha256:{}", hex(&bytes)),
                "{uri}"
            );
            assert_eq!(resource["size"], bytes.len(), "{uri}");
            assert!(seen.insert(relative.to_owned()), "{uri} listed twice");
        }
        assert_eq!(
            seen, on_disk,
            "{name}: manifest must list every file exactly once"
        );
    }
}

fn assert_cacheable(result: &Value) {
    assert_eq!(result["resultType"], "complete", "{result}");
    assert_eq!(result["ttlMs"], 300_000, "{result}");
    assert_eq!(result["cacheScope"], "public", "{result}");
}

#[test]
fn list_get_and_directory_results_carry_result_type_ttl_and_cache_scope() {
    let catalog = Catalog::bundled().unwrap();
    assert_cacheable(&catalog.list(None).unwrap());
    let uri = "skill://tessera-window-management/SKILL.md";
    let got = catalog.get(uri).unwrap();
    assert_cacheable(&got);
    assert_eq!(got["skill"]["uri"], uri);
    assert_cacheable(
        &catalog
            .read_directory("skill://tessera-window-management")
            .unwrap(),
    );
}

#[test]
fn unknown_and_malformed_uris_are_invalid_params() {
    let catalog = Catalog::bundled().unwrap();
    assert!(matches!(
        catalog.get("skill://nope/SKILL.md"),
        Err(SkillsError::Unknown(_))
    ));
    assert!(matches!(
        catalog.get("skill://tessera-window-management/other.md"),
        Err(SkillsError::Unknown(_))
    ));
    assert!(catalog.read("skill://nope/SKILL.md").is_err());
    assert!(
        catalog
            .read("skill://tessera-window-management/../x")
            .is_err()
    );
    assert!(
        catalog
            .read_directory("skill://tessera-window-management/SKILL.md")
            .is_err()
    );
    assert!(
        catalog
            .read_directory("skill://tessera-window-management/")
            .is_err()
    );
    assert!(catalog.read_directory("skill://nope").is_err());
}

#[test]
fn read_directory_returns_inode_directory_mime_without_trailing_slash() {
    let catalog = Catalog::bundled().unwrap();
    let root = catalog
        .read_directory("skill://tessera-layout-authoring")
        .unwrap();
    let children: Vec<(String, String, String)> = root["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["uri"].as_str().unwrap().to_owned(),
                r["name"].as_str().unwrap().to_owned(),
                r["mimeType"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        children,
        [
            (
                "skill://tessera-layout-authoring/SKILL.md".to_owned(),
                "SKILL.md".to_owned(),
                "text/markdown".to_owned()
            ),
            (
                "skill://tessera-layout-authoring/references".to_owned(),
                "references".to_owned(),
                "inode/directory".to_owned()
            ),
        ]
    );
    let sub = catalog
        .read_directory("skill://tessera-layout-authoring/references")
        .unwrap();
    assert_eq!(sub["resources"][0]["name"], "worker-contract.md");
}

#[test]
fn pagination_cursor_round_trips() {
    let skills = ["a", "b", "c"].map(|name| {
        let text: &'static str =
            Box::leak(format!("---\nname: {name}\ndescription: d\n---\n").into_boxed_str());
        Skill::new(name, vec![skill_file("SKILL.md", text)])
    });
    let catalog = Catalog::from_skills(skills.into(), 1).unwrap();
    let first = catalog.list(None).unwrap();
    assert_eq!(first["skills"].as_array().unwrap().len(), 1);
    let mut cursor = first["nextCursor"].as_str().map(str::to_owned);
    let mut names = vec![
        first["skills"][0]["frontmatter"]["name"]
            .as_str()
            .unwrap()
            .to_owned(),
    ];
    while let Some(next) = cursor {
        let page = catalog.list(Some(&next)).unwrap();
        names.push(
            page["skills"][0]["frontmatter"]["name"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
        cursor = page["nextCursor"].as_str().map(str::to_owned);
    }
    assert_eq!(names.len(), 3);
    assert!(matches!(
        catalog.list(Some("not-a-cursor")),
        Err(SkillsError::BadCursor)
    ));
    assert!(matches!(
        catalog.list(Some("99")),
        Err(SkillsError::BadCursor)
    ));
}

fn skill_file(path: &'static str, text: &'static str) -> SkillFile {
    SkillFile {
        path,
        bytes: text.as_bytes(),
    }
}

#[test]
fn frontmatter_without_name_or_description_is_a_catalog_error() {
    let build = |text: &'static str| {
        Catalog::from_skills(
            vec![Skill::new("bad", vec![skill_file("SKILL.md", text)])],
            50,
        )
    };
    for text in [
        "no frontmatter",
        "---\ndescription: x\n---\n",
        "---\nname: bad\n---\n",
        "---\nname: other\ndescription: x\n---\n",
    ] {
        assert!(
            matches!(build(text), Err(CatalogError::Invalid { .. })),
            "{text:?}"
        );
    }
    assert!(build("---\nname: bad\ndescription: ok\n---\nbody").is_ok());
}

#[tokio::test]
async fn skills_methods_work_over_the_transport() {
    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::read_only());
    let mut wire = start(server);
    wire.handshake().await;

    let list = wire.call(1, "skills/list", json!({})).await;
    // rmcp omits `resultType: "complete"` for a peer on a pre-2026-07-28 protocol.
    assert!(list["result"].get("resultType").is_none(), "{list}");
    // Same for the cache hints: they exist only from 2026-07-28, which has no `initialize`.
    assert!(list["result"].get("ttlMs").is_none(), "{list}");
    assert!(list["result"].get("cacheScope").is_none(), "{list}");
    assert_eq!(
        list["result"]["skills"].as_array().unwrap().len(),
        3,
        "{list}"
    );

    let uri = "skill://tessera-window-management/SKILL.md";
    let got = wire.call(2, "skills/get", json!({"uri": uri})).await;
    assert_eq!(got["result"]["skill"]["uri"], uri, "{got}");

    let missing = wire
        .call(3, "skills/get", json!({"uri": "skill://nope/SKILL.md"}))
        .await;
    assert_eq!(missing["error"]["code"], -32602, "{missing}");

    let dir = wire
        .call(
            4,
            "resources/directory/read",
            json!({"uri": "skill://tessera-window-management"}),
        )
        .await;
    assert_eq!(
        dir["result"]["resources"][0]["mimeType"], "text/markdown",
        "{dir}"
    );

    let read = wire.call(5, "resources/read", json!({"uri": uri})).await;
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("---\nname: tessera-window-management"),
        "{read}"
    );

    let bad = wire
        .call(6, "resources/read", json!({"uri": "skill://nope/SKILL.md"}))
        .await;
    assert_eq!(bad["error"]["code"], -32602, "{bad}");
}

/// Parsing and hashing the skills is paid once, not by every connection the
/// accept thread serves.
#[test]
fn the_bundled_catalog_is_built_once_and_shared() {
    assert!(std::ptr::eq(
        Catalog::shared_bundled(),
        Catalog::shared_bundled()
    ));
}

#[tokio::test]
async fn malformed_skills_params_are_invalid_params_not_method_not_found() {
    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::read_only());
    let mut wire = start(server);
    wire.handshake().await;
    for (id, method, params) in [
        (1, "skills/get", json!({})),
        (2, "skills/get", json!({"uri": 7})),
        (3, "resources/directory/read", json!({})),
    ] {
        let reply = wire.call(id, method, params).await;
        assert_eq!(reply["error"]["code"], -32602, "{method}: {reply}");
    }
}

#[tokio::test]
async fn an_unknown_method_is_not_found_and_spends_the_read_budget() {
    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::read_only());
    let mut wire = start(server);
    wire.handshake().await;
    let first = wire.call(1, "skills/nope", json!({})).await;
    assert_eq!(first["error"]["code"], -32601, "{first}");
    let mut limited = false;
    for id in 2..(3 * tessera_core::mcp::RateLimits::STANDARD.read_burst as u64) {
        let reply = wire.call(id, "skills/nope", json!({})).await;
        limited |= reply["error"]["data"]["code"] == "rate_limited";
    }
    assert!(limited, "unknown-method probes were never rate limited");
}
