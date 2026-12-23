// SPDX-License-Identifier: Elastic-2.0
//! A single window owns the original snapshot and the mutable form separately.
use super::profiles_pane::{ProfilesPaneModel, network_offer};
use crate::i18n::ids::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tessera_config::{ProfileEdit, UnknownField, profile_yaml, take_unknown};
use tessera_core::{IdentityField, layout::LayoutId, profiles::*};
use tessera_i18n::Message;
use tessera_ui::toolkit::component::{
    ChoiceOption, Level, Live, NodeKind, NodeState, TextArg, TextRef, TreeNode,
};
use tessera_ui::{Platform, preferences::edit::Edit, toolkit::id::NodeId};

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
const SIDES: [&str; 4] = [
    "screen-padding-top",
    "screen-padding-right",
    "screen-padding-bottom",
    "screen-padding-left",
];
const GAP: &str = "window-margin-size";
const LAYOUTS: &str = "output-layouts";

struct Monitor {
    connected: bool,
    required: bool,
    layout_on: bool,
    layout: String,
    choices: Vec<String>,
    label: String,
}

pub(super) struct Draft {
    pub base: ProfilesPaneModel,
    pub index: Option<usize>,
    pub confirming: bool,
    pub name: String,
    monitors: BTreeMap<String, Monitor>,
    net: Option<Value>,
    net_on: bool,
    apps: Vec<Value>,
    app: usize,
    app_on: bool,
    time: bool,
    from: String,
    to: String,
    days: [bool; 7],
    gap_on: bool,
    gap: String,
    pad_on: bool,
    pad: String,
    uneven: bool,
    show_file: bool,
    kept: Value,
    /// The fields that no profile has; the save turns them into comments.
    unknown: Vec<UnknownField>,
    platform: Platform,
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut separator = false;
    for c in name.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ã' | 'ä' | 'â' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            '\u{300}'..='\u{36f}' => continue,
            x if x.is_ascii_alphanumeric() => x,
            _ => {
                separator = !out.is_empty();
                continue;
            }
        };
        if separator {
            out.push('-');
            separator = false;
        }
        out.push(c);
    }
    out
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}
fn remove(v: &mut Value, key: &str) {
    if let Some(m) = v.as_object_mut() {
        m.remove(key);
    }
}
fn has_other_fields(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|m| m.keys().any(|k| !keys.contains(&k.as_str())))
}
fn empty(v: &Value) -> bool {
    v.is_null() || v.as_object().is_some_and(|m| m.is_empty())
}

impl Draft {
    pub fn open(base: ProfilesPaneModel, index: Option<usize>) -> Self {
        let platform = Platform::from_os(std::env::consts::OS).unwrap_or(Platform::Linux);
        let facts = base.facts.as_ref();
        let new = index.is_none();
        let old = index
            .and_then(|i| base.entries.get(i))
            .cloned()
            .unwrap_or(Value::Null);
        let when = &old["when"];
        let set = &old["set"];
        let required = strings(&when["outputs"]["connected-all"]);
        let mut monitors = BTreeMap::new();
        let mut choices: Vec<_> = LayoutId::ALL
            .into_iter()
            .map(|l| l.key().to_owned())
            .collect();
        let connected = |name: &String| {
            facts.and_then(|f| match &f.context.outputs {
                Fact::Known(outputs) => outputs.iter().find(|o| o.names.contains(name)),
                _ => None,
            })
        };
        let used: Vec<_> = required
            .iter()
            .chain(set[LAYOUTS].as_object().into_iter().flat_map(|m| m.keys()))
            .collect();
        // A monitor that the profile has under another of its names gets no second row.
        let keys = facts
            .into_iter()
            .flat_map(|f| f.layouts.keys())
            .filter(|key| !connected(key).is_some_and(|o| used.iter().any(|u| o.names.contains(u))))
            .chain(used.iter().copied());
        for key in keys {
            let output = connected(key);
            let current = facts.and_then(|f| {
                let names = output.into_iter().flat_map(|o| &o.names);
                names.chain([key]).find_map(|name| f.layouts.get(name))
            });
            let configured = set[LAYOUTS][key].as_str();
            let layout = configured
                .or(current.map(String::as_str))
                .unwrap_or("tall")
                .to_owned();
            if !choices.contains(&layout) {
                choices.push(layout.clone());
            }
            let label = output
                .and_then(|o| o.connector.as_ref())
                .filter(|c| *c != key)
                .map_or_else(|| key.clone(), |c| format!("{c} · {key}"));
            monitors.insert(
                key.clone(),
                Monitor {
                    connected: current.is_some() || output.is_some(),
                    required: new || required.contains(key),
                    layout_on: new || configured.is_some(),
                    layout,
                    choices: choices.clone(),
                    label,
                },
            );
        }
        let mut kept = old.clone();
        for k in ["name", "priority"] {
            remove(&mut kept, k);
        }
        let mut hidden_when = when.clone();
        let mut hidden_set = set.clone();
        if let Some(outputs) = hidden_when.get_mut("outputs") {
            remove(outputs, "connected-all");
            if empty(outputs) {
                remove(&mut hidden_when, "outputs");
            }
        }
        let old_net = &when["network"];
        let net = if platform == Platform::Windows
            || has_other_fields(old_net, &["ssid", "interface"])
            || (platform == Platform::MacOs && !old_net["ssid"].is_null())
        {
            None
        } else if !old_net.is_null() {
            Some(old_net.clone())
        } else {
            facts
                .and_then(|f| network_offer(platform, &f.context.network))
                .map(|(k, v)| json!({(k):v}))
        };
        if net.is_some() {
            remove(&mut hidden_when, "network");
        }
        let selector = &when["focused-app"];
        let editable = selector.is_null()
            || matches!(
                selector["field"].as_str(),
                Some(
                    "app-id"
                        | "app_id"
                        | "wm-class"
                        | "wm_class"
                        | "bundle-id"
                        | "bundle_id"
                        | "process-name"
                        | "process_name"
                        | "app-user-model-id"
                        | "app_user_model_id"
                )
            );
        let mut apps = Vec::new();
        if editable && !has_other_fields(selector, &["field", "pattern"]) {
            remove(&mut hidden_when, "focused-app");
            if !selector.is_null() {
                apps.push(selector.clone());
            }
            for a in facts.into_iter().flat_map(|f| &f.applications) {
                if let Some((field, value)) = [
                    IdentityField::BundleId,
                    IdentityField::AppId,
                    IdentityField::WmClass,
                    IdentityField::AppUserModelId,
                    IdentityField::ProcessName,
                ]
                .into_iter()
                .find_map(|field| Some((field.as_str(), a.get_field(field)?)))
                {
                    let item = json!({"field":field,"pattern":value});
                    if !apps.contains(&item) {
                        apps.push(item);
                    }
                }
            }
        }
        let time = &when["time"];
        let custom_time = has_other_fields(time, &["from", "to", "days"]);
        if !custom_time {
            remove(&mut hidden_when, "time");
        }
        let local = facts.and_then(|f| {
            if let Fact::Known(t) = f.context.local_time {
                Some(t)
            } else {
                None
            }
        });
        let hour = local.map_or(0, |t| t.minute.minute_of_day() / 60);
        let weekend = local.is_some_and(|t| matches!(t.day, Weekday::Sat | Weekday::Sun));
        let days = std::array::from_fn(|i| {
            if time.is_null() {
                (i >= 5) == weekend
            } else {
                time["days"].is_null() || strings(&time["days"]).iter().any(|s| s == DAYS[i])
            }
        });
        let equal = SIDES.iter().all(|k| set[*k] == set[SIDES[0]]);
        let uneven = !equal && SIDES.iter().any(|k| !set[*k].is_null());
        if !uneven {
            for k in SIDES {
                remove(&mut hidden_set, k);
            }
        }
        for k in [GAP, LAYOUTS] {
            remove(&mut hidden_set, k);
        }
        if !old.is_null() && old.is_object() {
            for (k, v) in [("when", hidden_when), ("set", hidden_set)] {
                if empty(&v) {
                    remove(&mut kept, k);
                } else {
                    kept[k] = v;
                }
            }
        }
        let unknown = take_unknown(&mut kept);
        Self {
            index,
            confirming: false,
            name: old["name"].as_str().unwrap_or_default().into(),
            monitors,
            net_on: !old_net.is_null(),
            net,
            app: 0,
            app_on: !selector.is_null(),
            apps,
            time: !custom_time && !time.is_null(),
            days,
            from: time["from"]
                .as_str()
                .map_or_else(|| format!("{hour:02}:00"), str::to_owned),
            to: time["to"]
                .as_str()
                .map_or_else(|| format!("{:02}:00", (hour + 4) % 24), str::to_owned),
            gap_on: new || !set[GAP].is_null(),
            gap: set[GAP]
                .as_u64()
                .unwrap_or_else(|| facts.map_or(0, |f| u64::from(f.gap)))
                .to_string(),
            pad_on: equal && !set[SIDES[0]].is_null(),
            pad: set[SIDES[0]]
                .as_u64()
                .unwrap_or_else(|| facts.map_or(0, |f| u64::from(f.padding)))
                .to_string(),
            uneven,
            show_file: false,
            kept,
            unknown,
            platform,
            base,
        }
    }

    pub fn input(&mut self, node: &NodeId, input: Edit) {
        match (node.name(), input) {
            (Some("name"), Edit::Text(s)) => self.name = s,
            (Some("monitor"), Edit::Toggle(on)) => {
                if let Some(m) = node.key("monitor").and_then(|k| self.monitors.get_mut(k)) {
                    m.required = on;
                }
            }
            (Some("layout-on"), Edit::Toggle(on)) => {
                if let Some(m) = node.key("layout-on").and_then(|k| self.monitors.get_mut(k)) {
                    m.layout_on = on;
                }
            }
            (Some("layout"), Edit::Choice(i)) => {
                if let Some(m) = node.key("layout").and_then(|k| self.monitors.get_mut(k))
                    && let Some(l) = m.choices.get(i)
                {
                    m.layout.clone_from(l);
                }
            }
            (Some("network"), Edit::Toggle(on)) => self.net_on = on,
            (Some("app-on"), Edit::Toggle(on)) => self.app_on = on,
            (Some("app"), Edit::Choice(i)) if i < self.apps.len() => self.app = i,
            (Some("time"), Edit::Toggle(on)) => self.time = on,
            (Some("from"), Edit::Text(s)) => self.from = s,
            (Some("to"), Edit::Text(s)) => self.to = s,
            (Some("day"), Edit::Toggle(on)) => {
                if let Some(i) = DAYS.iter().position(|d| Some(*d) == node.key("day")) {
                    self.days[i] = on;
                }
            }
            (Some("gap-on"), Edit::Toggle(on)) => self.gap_on = on,
            (Some("gap"), Edit::Text(s)) => self.gap = s,
            (Some("pad-on"), Edit::Toggle(on)) => self.pad_on = on,
            (Some("pad"), Edit::Text(s)) => self.pad = s,
            (Some("preview"), Edit::Press) => self.show_file = !self.show_file,
            (Some("delete"), Edit::Press) => self.confirming = true,
            _ => {}
        }
    }

    /// Whether another profile of the file has the name `name`.
    fn taken(&self, name: &str) -> bool {
        self.base
            .entries
            .iter()
            .enumerate()
            .any(|(i, entry)| Some(i) != self.index && entry["name"] == name)
    }

    /// The name the file gets for the typed one. Letters the file cannot hold, as in "Дом",
    /// give a free name with a number; no letter at all gives none.
    fn file_name(&self) -> String {
        let kept = self
            .index
            .is_some_and(|i| self.base.entries[i]["name"] == self.name);
        if kept && ProfileName::parse(&self.name).is_ok() {
            return self.name.clone();
        }
        let name = slug(&self.name);
        // A name whose letters all got lost ("Дом 2") must not keep only its digits.
        let has_letter = |name: &str| name.chars().any(char::is_alphabetic);
        if has_letter(&name) || !has_letter(&self.name) {
            return name;
        }
        (1..=self.base.entries.len() + 1)
            .map(|number| format!("profile-{number}"))
            .find(|name| !self.taken(name))
            .unwrap_or_default()
    }

    fn fields(&self) -> Result<Value, Message> {
        let name = self.file_name();
        if name.is_empty() {
            return Err(UI_PE_NEED_NAME);
        }
        if name.len() > 64 {
            return Err(UI_PE_LONG);
        }
        if self.taken(&name) {
            return Err(UI_PE_DUPLICATE);
        }
        let mut fields = json!({"name":name,"when":{},"set":{}});
        let when = &mut fields["when"];
        let monitors: Vec<_> = self
            .monitors
            .iter()
            .filter(|(_, m)| m.required)
            .map(|(key, _)| key)
            .collect();
        when["outputs"] = json!({"connected-all":(!monitors.is_empty()).then_some(monitors)});
        if let Some(net) = &self.net {
            when["network"] = json!(self.net_on.then_some(net));
        }
        if !self.apps.is_empty() {
            when["focused-app"] = json!(self.app_on.then(|| &self.apps[self.app]));
        }
        if self.time {
            let minute = |s: &str| {
                let (h, m) = s.split_once(':')?;
                LocalMinute::from_hm(h.parse().ok()?, m.parse().ok()?)
            };
            if minute(&self.from).is_none()
                || minute(&self.to).is_none()
                || minute(&self.from) == minute(&self.to)
            {
                return Err(UI_PE_BAD_TIME);
            }
            let days: Vec<_> = DAYS
                .iter()
                .zip(self.days)
                .filter_map(|(d, on)| on.then_some(d))
                .collect();
            if days.is_empty() {
                return Err(UI_PE_NEED_DAY);
            }
            let mut time = self
                .index
                .map(|i| self.base.entries[i]["when"]["time"].clone())
                .filter(Value::is_object)
                .unwrap_or_else(|| json!({}));
            time["days"] = json!(days);
            time["from"] = json!(self.from);
            time["to"] = json!(self.to);
            when["time"] = time;
        } else if self.kept["when"]["time"].is_null() {
            when["time"] = Value::Null;
        }
        if empty(&self.kept["when"])
            && when["outputs"]["connected-all"].is_null()
            && when["focused-app"].is_null()
            && when["network"].is_null()
            && !self.time
        {
            return Err(UI_PE_NEED_WHEN);
        }
        let set = &mut fields["set"];
        let layouts: BTreeMap<_, _> = self
            .monitors
            .iter()
            .filter(|(_, m)| m.layout_on)
            .map(|(k, m)| (k, &m.layout))
            .collect();
        set[LAYOUTS] = json!((!layouts.is_empty()).then_some(layouts));
        let px = |on: bool, s: &str| {
            if on {
                s.parse::<u32>()
                    .ok()
                    .filter(|v| *v <= 100)
                    .map(Value::from)
                    .ok_or(UI_PE_BAD_PX)
            } else {
                Ok(Value::Null)
            }
        };
        set[GAP] = px(self.gap_on, &self.gap)?;
        if !self.uneven {
            for k in SIDES {
                set[k] = px(self.pad_on, &self.pad)?;
            }
        }
        if empty(&self.kept["set"]) && set[LAYOUTS].is_null() && !self.gap_on && !self.pad_on {
            return Err(UI_PE_NEED_SET);
        }
        Ok(fields)
    }

    pub fn preview(&self) -> Result<(ProfileEdit, tessera_config::AppConfig, usize), Message> {
        let edit = ProfileEdit::Save {
            index: self.index,
            fields: self.fields()?,
        };
        let mut config = self.base.config();
        let index = config
            .set_profiles(&edit)
            .ok()
            .flatten()
            .ok_or(UI_PE_INVALID)?;
        Ok((edit, config, index))
    }
}

fn label(id: Message, value: &str) -> TextRef {
    TextRef::new(id).arg("value", TextArg::Data(value.into()))
}
pub(crate) fn verdict(v: &Verdict, manual: bool) -> TextRef {
    match v {
        Verdict::Active => TextRef::new(UI_PE_NOW),
        Verdict::Waiting => TextRef::new(UI_PE_TRUE),
        Verdict::Preceded(name) => label(UI_PE_FIRST, name.as_str()),
        Verdict::Failed(reasons) => TextRef::lines(
            std::iter::once(TextRef::new(if manual {
                UI_PE_MANUAL
            } else {
                UI_PE_FALSE
            }))
            .chain(reasons.iter().map(|(trigger, why)| {
                let fact = TextRef::new(match trigger {
                    Trigger::Outputs => UI_PE_MONITORS,
                    Trigger::Time => UI_PE_TIME,
                    Trigger::Network => UI_PE_NET,
                    Trigger::FocusedApp => UI_PE_APP,
                });
                if let Some(why) = why {
                    TextRef::lines([
                        fact,
                        TextRef::new(match why {
                            UnknownReason::Unsupported => UI_PE_UNSUPPORTED,
                            UnknownReason::ServiceAbsent => UI_PE_SERVICE,
                            UnknownReason::PermissionMissing => UI_PE_PERMISSION,
                            UnknownReason::NotYetObserved => UI_PE_PENDING,
                        }),
                    ])
                } else {
                    fact
                }
            })),
        ),
    }
}

fn field(id: NodeId, title: Message, value: &str, on: bool) -> TreeNode {
    TreeNode::new(id, NodeKind::TextField)
        .with_text(TextRef::new(title))
        .with_accessible_name(TextRef::new(title))
        .with_state(NodeState::Text(value.into()))
        .with_enabled(on)
}
fn toggle(id: NodeId, title: TextRef, on: bool) -> TreeNode {
    TreeNode::new(id, NodeKind::Switch)
        .with_accessible_name(title.clone())
        .with_text(title)
        .with_state(NodeState::Checked(on))
}
fn button(id: NodeId, title: Message) -> TreeNode {
    TreeNode::new(id, NodeKind::Button)
        .with_text(TextRef::new(title))
        .with_accessible_name(TextRef::new(title))
}
fn choice(
    id: NodeId,
    label: TextRef,
    keys: impl Iterator<Item = String>,
    selected: usize,
    on: bool,
) -> TreeNode {
    TreeNode::new(id, NodeKind::Choice)
        .with_accessible_name(label.clone())
        .with_text(label)
        .with_enabled(on)
        .with_options(
            keys.map(|key| ChoiceOption {
                key: key.clone(),
                text: TextRef::verbatim(key),
                accessible_name: None,
            }),
            Some(selected),
        )
}
fn note(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::Note).with_text(text)
}

impl Draft {
    fn conditions(&self, id: &NodeId) -> Vec<TreeNode> {
        let mut nodes = vec![note(id.child("when"), TextRef::new(UI_PE_WHEN))];
        for (key, m) in &self.monitors {
            nodes.push(toggle(
                id.keyed("monitor", key),
                label(
                    if m.connected {
                        UI_PE_CONNECTED
                    } else {
                        UI_PE_MISSING
                    },
                    &m.label,
                ),
                m.required,
            ));
        }
        if let Some(value) = &self.net {
            let text = value
                .as_object()
                .into_iter()
                .flat_map(|m| m.values())
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            nodes.push(toggle(
                id.child("network"),
                label(UI_PE_NETWORK, &text),
                self.net_on,
            ));
        }
        if self.platform != Platform::Linux || self.net.is_none() {
            nodes.push(note(
                id.child("source"),
                TextRef::new(match self.platform {
                    Platform::MacOs => UI_PE_MAC,
                    Platform::Windows => UI_PE_WINDOWS,
                    _ if self.base.facts.as_ref().is_some_and(|f| {
                        matches!(
                            f.context.network,
                            Fact::Unknown(UnknownReason::ServiceAbsent)
                        )
                    }) =>
                    {
                        UI_PE_SERVICE
                    }
                    _ => UI_PE_OFFLINE,
                }),
            ));
        }
        if self.net.is_none() && self.platform == Platform::MacOs {
            nodes.push(note(id.child("offline"), TextRef::new(UI_PE_OFFLINE)));
        }
        nodes.push(
            toggle(id.child("app-on"), TextRef::new(UI_PE_APP), self.app_on)
                .with_enabled(!self.apps.is_empty()),
        );
        if !self.apps.is_empty() {
            nodes.push(choice(
                id.child("app"),
                TextRef::new(UI_PE_APP),
                self.apps
                    .iter()
                    .map(|a| a["pattern"].as_str().unwrap_or_default().into()),
                self.app,
                self.app_on,
            ));
        }
        nodes.push(
            toggle(id.child("time"), TextRef::new(UI_PE_TIME), self.time)
                .with_enabled(self.kept["when"]["time"].is_null()),
        );
        nodes.push(field(id.child("from"), UI_PE_FROM, &self.from, self.time));
        nodes.push(field(id.child("to"), UI_PE_TO, &self.to, self.time));
        if self.time {
            let labels = [
                UI_PE_MON, UI_PE_TUE, UI_PE_WED, UI_PE_THU, UI_PE_FRI, UI_PE_SAT, UI_PE_SUN,
            ];
            for (i, day) in DAYS.iter().enumerate() {
                nodes.push(toggle(
                    id.keyed("day", *day),
                    TextRef::new(labels[i]),
                    self.days[i],
                ));
            }
        }
        nodes
    }
    fn changes(&self, id: &NodeId) -> Vec<TreeNode> {
        let mut nodes = vec![note(id.child("changes"), TextRef::new(UI_PE_CHANGES))];
        for (key, m) in &self.monitors {
            let title = label(UI_PE_LAYOUT, &m.label);
            nodes.push(toggle(
                id.keyed("layout-on", key),
                title.clone(),
                m.layout_on,
            ));
            if let Some(layout) = LayoutId::from_key(&m.layout) {
                nodes.push(
                    TreeNode::new(id.keyed("picture", key), NodeKind::Preview)
                        .with_miniature(tessera_ui::preview::tiles::thumbnail_miniature(layout, 3))
                        .with_accessible_name(title.clone()),
                );
            }
            nodes.push(choice(
                id.keyed("layout", key),
                title,
                m.choices.iter().cloned(),
                m.choices.iter().position(|l| l == &m.layout).unwrap_or(0),
                m.layout_on,
            ));
        }
        nodes.push(toggle(
            id.child("gap-on"),
            TextRef::new(UI_PE_GAP),
            self.gap_on,
        ));
        nodes.push(field(id.child("gap"), UI_PE_GAP, &self.gap, self.gap_on));
        if !self.uneven {
            nodes.push(toggle(
                id.child("pad-on"),
                TextRef::new(UI_PE_PAD),
                self.pad_on,
            ));
            nodes.push(field(id.child("pad"), UI_PE_PAD, &self.pad, self.pad_on));
        }
        if !empty(&self.kept) {
            nodes.push(note(
                id.child("kept"),
                TextRef::lines([
                    TextRef::new(UI_PE_KEPT),
                    TextRef::verbatim(profile_yaml(&self.kept)),
                ]),
            ));
        }
        if !self.unknown.is_empty() {
            let fields = self
                .unknown
                .iter()
                .map(|field| TextRef::verbatim(field.yaml().trim_end().to_owned()));
            nodes.push(
                note(
                    id.child("unknown"),
                    TextRef::lines(std::iter::once(TextRef::new(UI_PE_UNKNOWN)).chain(fields)),
                )
                .with_level(Level::Warning),
            );
        }
        nodes
    }
    pub fn sheet(
        &self,
        page: &NodeId,
        model: &ProfilesPaneModel,
        available: bool,
        failure: Option<&String>,
    ) -> TreeNode {
        let id = page.keyed("sheet", if self.confirming { "delete" } else { "edit" });
        let cancel = button(id.child("cancel"), tessera_i18n::ids::UI_RULE_EDITOR_CANCEL);
        let old = self.index.and_then(|i| self.base.entries.get(i));
        if self.confirming {
            let name = old.and_then(|v| v["name"].as_str()).unwrap_or_default();
            return tessera_ui::preferences::pages::dialogs::sheet(
                page,
                "delete",
                label(UI_PE_CONFIRM, name),
                [
                    note(id.child("warning"), TextRef::new(UI_PE_WARNING)),
                    cancel,
                    button(id.child("confirm"), UI_PE_DELETE).with_enabled(available),
                ],
            );
        }
        let mut nodes = vec![
            field(id.child("name"), UI_PE_NAME, &self.name, true),
            note(id.child("slug"), label(UI_PE_SLUG, &self.file_name())),
        ];
        if let Some(i) = self.index
            && let Some(rank) = self.base.indices.iter().position(|j| *j == i)
            && let Some(e) = &self.base.rows[rank].error
        {
            nodes.push(
                note(id.child("error"), TextRef::verbatim(e.clone())).with_level(Level::Warning),
            );
        }
        nodes.extend(self.conditions(&id));
        nodes.extend(self.changes(&id));
        let preview = self.preview();
        if let Ok((_, config, index)) = &preview {
            let profiles = config.profiles().0;
            let rules: Vec<_> = profiles
                .iter()
                .map(|p| ProfileRule {
                    name: &p.name,
                    priority: p.priority,
                    when: &p.when,
                })
                .collect();
            if let Some(facts) = &model.facts {
                let active = model
                    .active
                    .as_deref()
                    .and_then(|s| ProfileName::parse(s).ok());
                let results = verdicts(&rules, &facts.context, active.as_ref());
                if let Some(i) = profiles
                    .iter()
                    .position(|p| p.name.as_str() == self.file_name())
                {
                    nodes.push(
                        note(
                            id.child("verdict"),
                            verdict(
                                &results[i],
                                model.manual
                                    && model.active.as_deref()
                                        == old.and_then(|v| v["name"].as_str()),
                            ),
                        )
                        .with_live(Live::Polite),
                    );
                }
            }
            nodes.push(
                TreeNode::new(id.child("preview"), NodeKind::Fold)
                    .with_text(TextRef::new(UI_PE_PREVIEW))
                    .with_state(NodeState::Checked(self.show_file))
                    .with_child(note(
                        id.child("preview").child("yaml"),
                        TextRef::verbatim(profile_yaml(&config.profile_entries()[*index])),
                    )),
            );
        }
        if old.is_some() {
            nodes.push(button(id.child("delete"), UI_PE_DELETE));
        }
        if let Some(error) = failure {
            nodes.push(failed(&id, error));
        }
        let reason = if !available {
            Some(tessera_i18n::ids::UI_FEATURE_GATE_PROFILES_REQUIRES_PRO)
        } else {
            preview.err()
        };
        if let Some(msg) = reason {
            nodes.push(note(id.child("reason"), TextRef::new(msg)).with_live(Live::Polite));
        }
        if !available {
            for node in &mut nodes {
                node.enabled = false;
            }
        }
        nodes.push(cancel);
        nodes.push(
            button(id.child("save"), UI_PE_SAVE)
                .with_enabled(reason.is_none())
                .with_disabled_reason(reason.map(TextRef::new)),
        );
        tessera_ui::preferences::pages::dialogs::sheet(
            page,
            "edit",
            TextRef::new(if old.is_some() { UI_PE_EDIT } else { UI_PE_NEW }),
            nodes,
        )
    }
}
pub(super) fn failed(id: &NodeId, error: &str) -> TreeNode {
    note(id.child("failure"), label(UI_PE_FAILED, error))
        .with_level(Level::Failure)
        .with_live(Live::Polite)
}
