// SPDX-License-Identifier: Elastic-2.0
//! The skills extension: an embedded, digest-listed catalog served through
//! `skills/list`, `skills/get`, `resources/directory/read` and `resources/read`.

use std::collections::BTreeMap;

use rmcp::model::ResourceContents;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SCHEME: &str = "skill://";
const TTL_MS: u64 = 300_000;
const DEFAULT_PAGE_SIZE: usize = 50;
const MAX_FILES: usize = 512;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const DIRECTORY_MIME: &str = "inode/directory";

/// One embedded file of a skill; `path` is relative to the skill root.
pub struct SkillFile {
    pub path: &'static str,
    pub bytes: &'static [u8],
}

pub struct Skill {
    name: String,
    files: Vec<SkillFile>,
}

impl Skill {
    pub fn new(name: &str, files: Vec<SkillFile>) -> Self {
        Self {
            name: name.to_owned(),
            files,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error("skill `{name}` is invalid: {reason}")]
    Invalid { name: String, reason: String },
}

/// Every variant maps to JSON-RPC `-32602`.
#[derive(Debug, thiserror::Error)]
pub enum SkillsError {
    #[error("unknown skill resource `{0}`")]
    Unknown(String),
    #[error("invalid cursor")]
    BadCursor,
}

struct Entry {
    name: String,
    frontmatter: Value,
    files: Vec<SkillFile>,
}

pub struct Catalog {
    entries: Vec<Entry>,
    page_size: usize,
}

macro_rules! file {
    ($skill:literal, $path:literal) => {
        SkillFile {
            path: $path,
            bytes: include_bytes!(concat!("../skills/", $skill, "/", $path)),
        }
    };
}

fn bundled_skills() -> Vec<Skill> {
    vec![
        Skill::new(
            "tessera-layout-authoring",
            vec![
                file!("tessera-layout-authoring", "SKILL.md"),
                file!("tessera-layout-authoring", "references/worker-contract.md"),
            ],
        ),
        Skill::new(
            "tessera-rules-and-troubleshooting",
            vec![file!("tessera-rules-and-troubleshooting", "SKILL.md")],
        ),
        Skill::new(
            "tessera-window-management",
            vec![file!("tessera-window-management", "SKILL.md")],
        ),
    ]
}

fn invalid(name: &str, reason: impl Into<String>) -> CatalogError {
    CatalogError::Invalid {
        name: name.to_owned(),
        reason: reason.into(),
    }
}

fn frontmatter(skill: &Skill) -> Result<Value, CatalogError> {
    let name = &skill.name;
    let file = skill
        .files
        .iter()
        .find(|f| f.path == "SKILL.md")
        .ok_or_else(|| invalid(name, "no SKILL.md"))?;
    let text =
        std::str::from_utf8(file.bytes).map_err(|_| invalid(name, "SKILL.md is not UTF-8"))?;
    let (yaml, _) = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .ok_or_else(|| invalid(name, "no frontmatter"))?;
    let value: Value = serde_saphyr::from_str(yaml).map_err(|e| invalid(name, e.to_string()))?;
    if value.get("name").and_then(Value::as_str) != Some(name) {
        return Err(invalid(
            name,
            "frontmatter `name` must equal the directory name",
        ));
    }
    if !value
        .get("description")
        .and_then(Value::as_str)
        .is_some_and(|d| !d.is_empty())
    {
        return Err(invalid(name, "frontmatter `description` is missing"));
    }
    Ok(value)
}

fn mime(path: &str) -> &'static str {
    if path.ends_with(".md") {
        "text/markdown"
    } else {
        "text/plain"
    }
}

fn digest(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("sha256:{hex}")
}

fn cacheable(mut body: Value) -> Value {
    body["resultType"] = json!("complete");
    body["ttlMs"] = json!(TTL_MS);
    body["cacheScope"] = json!("public");
    body
}

impl Entry {
    fn uri(&self) -> String {
        format!("{SCHEME}{}/SKILL.md", self.name)
    }

    fn manifest(&self) -> Value {
        let resources: Vec<Value> = self
            .files
            .iter()
            .map(|f| {
                json!({
                    "uri": format!("{SCHEME}{}/{}", self.name, f.path),
                    "digest": digest(f.bytes),
                    "size": f.bytes.len(),
                })
            })
            .collect();
        json!({"uri": self.uri(), "frontmatter": self.frontmatter, "resources": resources})
    }
}

impl Catalog {
    /// The bundled catalog, built on first use and shared by every connection.
    pub fn shared_bundled() -> &'static Self {
        static BUNDLED: std::sync::LazyLock<Catalog> = std::sync::LazyLock::new(|| {
            Catalog::bundled().unwrap_or_else(|error| panic!("bundled skills are invalid: {error}"))
        });
        &BUNDLED
    }

    pub fn bundled() -> Result<Self, CatalogError> {
        Self::from_skills(bundled_skills(), DEFAULT_PAGE_SIZE)
    }

    pub fn from_skills(skills: Vec<Skill>, page_size: usize) -> Result<Self, CatalogError> {
        let mut entries = Vec::with_capacity(skills.len());
        for skill in skills {
            let total: usize = skill.files.iter().map(|f| f.bytes.len()).sum();
            if skill.files.len() > MAX_FILES || total > MAX_BYTES {
                return Err(invalid(&skill.name, "exceeds the file count or size limit"));
            }
            entries.push(Entry {
                frontmatter: frontmatter(&skill)?,
                name: skill.name,
                files: skill.files,
            });
        }
        // A stable order keeps the paging cursor meaningful.
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Self {
            entries,
            page_size: page_size.max(1),
        })
    }

    pub fn list(&self, cursor: Option<&str>) -> Result<Value, SkillsError> {
        let start = match cursor {
            None => 0,
            Some(text) => text
                .parse::<usize>()
                .ok()
                .filter(|start| *start < self.entries.len())
                .ok_or(SkillsError::BadCursor)?,
        };
        let end = (start + self.page_size).min(self.entries.len());
        let skills: Vec<Value> = self.entries[start..end]
            .iter()
            .map(Entry::manifest)
            .collect();
        let mut body = json!({"skills": skills});
        if end < self.entries.len() {
            body["nextCursor"] = json!(end.to_string());
        }
        Ok(cacheable(body))
    }

    pub fn get(&self, uri: &str) -> Result<Value, SkillsError> {
        let entry = self
            .entries
            .iter()
            .find(|e| e.uri() == uri)
            .ok_or_else(|| SkillsError::Unknown(uri.to_owned()))?;
        Ok(cacheable(json!({"skill": entry.manifest()})))
    }

    pub fn is_skill_uri(uri: &str) -> bool {
        uri.starts_with(SCHEME)
    }

    fn split<'a>(&self, uri: &'a str) -> Result<(&Entry, &'a str), SkillsError> {
        let unknown = || SkillsError::Unknown(uri.to_owned());
        let rest = uri
            .strip_prefix(SCHEME)
            .filter(|rest| !rest.ends_with('/'))
            .ok_or_else(unknown)?;
        let (name, path) = rest.split_once('/').unwrap_or((rest, ""));
        let entry = self
            .entries
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(unknown)?;
        Ok((entry, path))
    }

    pub fn read(&self, uri: &str) -> Result<ResourceContents, SkillsError> {
        let (entry, path) = self.split(uri)?;
        let file = entry
            .files
            .iter()
            .find(|f| f.path == path)
            .ok_or_else(|| SkillsError::Unknown(uri.to_owned()))?;
        Ok(
            ResourceContents::text(String::from_utf8_lossy(file.bytes), uri)
                .with_mime_type(mime(file.path)),
        )
    }

    /// Direct children of a directory: files and one level of subdirectories.
    pub fn read_directory(&self, uri: &str) -> Result<Value, SkillsError> {
        let (entry, dir) = self.split(uri)?;
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        // name -> is_directory
        let mut children: BTreeMap<&str, bool> = BTreeMap::new();
        for file in &entry.files {
            let Some(below) = file.path.strip_prefix(prefix.as_str()) else {
                continue;
            };
            match below.split_once('/') {
                Some((subdir, _)) => children.insert(subdir, true),
                None => children.insert(below, false),
            };
        }
        if children.is_empty() {
            return Err(SkillsError::Unknown(uri.to_owned()));
        }
        let resources: Vec<Value> = children
            .into_iter()
            .map(|(name, is_dir)| {
                let child = format!("{uri}/{name}");
                let mime = if is_dir { DIRECTORY_MIME } else { mime(name) };
                json!({"uri": child, "name": name, "mimeType": mime})
            })
            .collect();
        Ok(cacheable(json!({"resources": resources})))
    }
}
