// SPDX-License-Identifier: Elastic-2.0
//! The policy value the server holds and the shared state around the core's
//! pure rules (`tessera_core::mcp`). No table lives here.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use tessera_core::mcp::{Mode, Tick, TokenBucket, ToolClass, allows, permits};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::tools::ToolSpec;

/// One name the allow-list may hold.
#[derive(Clone, Copy, Debug)]
pub struct Grant {
    pub name: &'static str,
    pub class: ToolClass,
    pub subject: &'static str,
    pub needs_workspaces: bool,
    pub name_text_id: &'static str,
    /// The catalog id of the text a preferences page describes the grant with.
    pub page_text_id: &'static str,
}

/// Every name the allow-list may hold: each tool, then each resource that no tool covers, by
/// its URI. The one rule the server and the preferences share; any other name grants nothing.
pub fn grants() -> impl Iterator<Item = Grant> {
    let tools = crate::tools::registry().iter().map(|tool| Grant {
        name: tool.name,
        class: tool.class,
        subject: tool.subject,
        needs_workspaces: tool.needs_workspaces,
        name_text_id: tool.name_text_id,
        page_text_id: tool.page_text_id,
    });
    let resources = crate::resources::RESOURCES
        .iter()
        .filter(|spec| spec.grant == spec.uri)
        .map(|spec| Grant {
            name: spec.uri,
            class: ToolClass::Read,
            subject: spec.subject,
            needs_workspaces: spec.needs_workspaces,
            name_text_id: spec.name_text_id,
            page_text_id: spec.page_text_id,
        });
    tools.chain(resources)
}

#[derive(Clone, Debug)]
pub struct Policy {
    pub mode: Mode,
    /// Exact names: a tool's, or a resource's own URI where no tool covers its
    /// content. `None` means every resource and every tool the mode allows. It
    /// can only narrow the mode, never widen it.
    pub allow: Option<BTreeSet<String>>,
}

impl Policy {
    pub fn read_only() -> Self {
        Self {
            mode: Mode::ReadOnly,
            allow: None,
        }
    }

    pub fn control() -> Self {
        Self {
            mode: Mode::Control,
            allow: None,
        }
    }

    pub fn permits(&self, tool: &ToolSpec) -> bool {
        permits(self.mode, self.allow.as_ref(), tool.class, tool.name)
    }

    /// [`Policy::permits`] for the tool named `name`; an unknown name is refused.
    pub fn permits_name(&self, name: &str) -> bool {
        crate::tools::tool(name).is_some_and(|tool| self.permits(tool))
    }

    /// Whether a resource may be read. Reads are allowed in every mode, so this
    /// is the allow-list alone: an entry that guards the whole content, either
    /// the tool that returns it or the resource's own URI.
    pub fn permits_resource(&self, resource: &str) -> bool {
        allows(self.allow.as_ref(), crate::resources::grant(resource))
    }

    /// Allow-list names that grant nothing. Such a name permits no tool and no
    /// resource (the list stays closed), so a typo would otherwise disable
    /// every read without a word.
    pub fn unknown_names(&self) -> Vec<&str> {
        self.allow
            .iter()
            .flatten()
            .map(String::as_str)
            .filter(|name| !grants().any(|grant| grant.name == *name))
            .collect()
    }
}

/// The policy the daemon replaces on a configuration reload; every connection
/// reads the current value on each call, so a reload never drops one.
#[derive(Clone, Debug)]
pub struct SharedPolicy(Arc<watch::Sender<Policy>>);

impl SharedPolicy {
    pub fn new(policy: Policy) -> Self {
        Self(Arc::new(watch::Sender::new(policy)))
    }

    pub fn get(&self) -> Policy {
        self.0.borrow().clone()
    }

    pub fn set(&self, policy: Policy) {
        self.0.send_replace(policy);
    }

    /// The tools the policy offers, from now on.
    pub fn offered_tools(&self) -> OfferedTools {
        let mut policy = self.0.subscribe();
        let names = tool_names(&policy.borrow_and_update());
        OfferedTools { policy, names }
    }
}

/// Tells one connection when the list of tools it would read is another one.
pub struct OfferedTools {
    policy: watch::Receiver<Policy>,
    names: Vec<&'static str>,
}

impl OfferedTools {
    /// Waits for a policy that offers other tools; one that offers the same does not count.
    /// It never resolves once the policy is gone.
    pub async fn changed(&mut self) {
        while self.policy.changed().await.is_ok() {
            let names = tool_names(&self.policy.borrow_and_update());
            if names != self.names {
                self.names = names;
                return;
            }
        }
        std::future::pending().await
    }
}

fn tool_names(policy: &Policy) -> Vec<&'static str> {
    let tools = crate::tools::registry().iter();
    tools
        .filter(|tool| policy.permits(tool))
        .map(|tool| tool.name)
        .collect()
}

/// The core's [`Tick`] of an injected instant: milliseconds since `origin`,
/// which one listener fixes once so its connections share a scale.
pub fn tick(origin: Instant, at: Instant) -> Tick {
    Tick(u64::try_from(at.saturating_duration_since(origin).as_millis()).unwrap_or(u64::MAX))
}

/// The listener-wide ceiling, shared by every connection on top of each
/// connection's own budget. It outlives a connection, so reconnecting resets a
/// connection's own budget but never the ceiling.
#[derive(Clone)]
pub struct SharedLimiter(Arc<Mutex<TokenBucket>>);

impl SharedLimiter {
    pub fn new(bucket: TokenBucket) -> Self {
        Self(Arc::new(Mutex::new(bucket)))
    }

    pub fn take(&self, now: Tick, class: ToolClass) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take(now, class)
    }
}

#[test]
fn grant_permission_names() {
    let all = grants().collect::<Vec<_>>();
    assert_eq!(all.len(), 42);
    for locale in [
        "en", "pt-BR", "de", "fr", "es", "it", "ja", "ko", "ru", "zh-CN",
    ] {
        let catalog = std::fs::read_to_string(format!(
            "{}/../features/i18n/{locale}/tessera-pro.ftl",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        for grant in &all {
            assert!(
                ["windows", "layouts", "places", "settings", "batch"].contains(&grant.subject),
                "{}",
                grant.name
            );
            assert!(
                catalog
                    .lines()
                    .any(|line| line.split_once(" = ").is_some_and(|(key, value)| key
                        == grant.name_text_id
                        && !value.trim().is_empty())),
                "{locale}: {}",
                grant.name
            );
        }
    }
}
