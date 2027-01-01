// SPDX-License-Identifier: Elastic-2.0
//! The sentence of a profile: whether it applies now, with what the session finds for each of its
//! conditions.

use crate::i18n::ids::*;
use tessera_core::profiles::{
    Finding, LocalTime, TimeCondition, Trigger, UnknownReason, Verdict, Weekday,
};
use tessera_i18n::Message;
use tessera_ui::toolkit::component::{Live, NodeKind, TextArg, TextRef, TreeNode};
use tessera_ui::toolkit::id::NodeId;

/// `found` is what the session finds for the conditions of the profile. Without it, as in the report
/// of the running session, the sentence names only the kind of each condition that fails.
pub(crate) fn verdict(verdict: &Verdict, manual: bool, found: &[Finding], clock: bool) -> TextRef {
    let head = TextRef::new(match verdict {
        Verdict::Active => UI_PE_NOW,
        Verdict::Waiting => UI_PE_TRUE,
        Verdict::Preceded(name) => return data(UI_PE_FIRST, "value", name.as_str()),
        Verdict::Failed(_) if manual => UI_PE_MANUAL,
        Verdict::Failed(_) => UI_PE_FALSE,
    });
    let reasons = match verdict {
        Verdict::Failed(kinds) if found.is_empty() => kinds
            .iter()
            .map(|(fact, why)| why.map_or_else(|| kind(*fact), |why| unread(*fact, why)))
            .collect(),
        _ => found
            .iter()
            .map(|finding| sentence(finding, clock))
            .collect(),
    };
    match list(reasons) {
        Some(reasons) => TextRef::new(UI_PE_BECAUSE)
            .arg("verdict", TextArg::Text(head))
            .arg("reasons", TextArg::Text(reasons)),
        None => head,
    }
}

fn data(id: Message, name: &'static str, value: &str) -> TextRef {
    TextRef::new(id).arg(name, TextArg::Data(value.to_owned()))
}

/// The items with a comma between them, and the word for "and" before the last.
fn list(items: Vec<TextRef>) -> Option<TextRef> {
    let last = items.len().saturating_sub(1);
    let joined = items
        .into_iter()
        .enumerate()
        .reduce(|(_, before), (at, next)| {
            let join = if at == last { UI_PE_AND } else { UI_PE_COMMA };
            let text = TextRef::new(join)
                .arg("first", TextArg::Text(before))
                .arg("next", TextArg::Text(next));
            (at, text)
        });
    joined.map(|(_, text)| text)
}

fn sentence(finding: &Finding, clock: bool) -> TextRef {
    let named = |id, name: &str| data(id, "name", name);
    let outputs = |id, names: &[String]| {
        let names_count = i64::try_from(names.len()).unwrap_or(i64::MAX);
        let names = list(names.iter().map(TextRef::verbatim).collect());
        TextRef::new(id)
            .arg("count", TextArg::Count(names_count))
            .arg(
                "names",
                names.map_or_else(|| TextArg::Data(String::new()), TextArg::Text),
            )
    };
    let count = |id, connected: usize, limit: u32| {
        TextRef::new(id)
            .arg("count", TextArg::Data(connected.to_string()))
            .arg("limit", TextArg::Data(limit.to_string()))
    };
    let hours = |id, now: &LocalTime, when: &TimeCondition| {
        TextRef::new(id)
            .arg("now", TextArg::Text(moment(*now)))
            .arg("range", TextArg::Text(range(when)))
    };
    match finding {
        Finding::Connected(names) => outputs(UI_PE_IS_CONNECTED, names),
        Finding::NotConnected(names) => outputs(UI_PE_NOT_CONNECTED, names),
        Finding::NoneConnected(names) => outputs(UI_PE_NONE_CONNECTED, names),
        Finding::AtLeast { connected, least } => count(UI_PE_AT_LEAST, *connected, *least),
        Finding::AtMost { connected, most } => count(UI_PE_AT_MOST, *connected, *most),
        Finding::InTime { now, when } if clock => hours(UI_PE_IN_TIME, now, when),
        Finding::OutOfTime { now, when } if clock => hours(UI_PE_OUT_OF_TIME, now, when),
        Finding::InTime { when, .. } => {
            TextRef::new(UI_PE_IN_RANGE).arg("range", TextArg::Text(range(when)))
        }
        Finding::OutOfTime { when, .. } => {
            TextRef::new(UI_PE_OUT_OF_RANGE).arg("range", TextArg::Text(range(when)))
        }
        Finding::InFocus(app) => named(UI_PE_IN_FOCUS, app),
        Finding::NotInFocus(app) => named(UI_PE_NOT_IN_FOCUS, app),
        Finding::Network(name) => named(UI_PE_ON_NETWORK, name),
        Finding::OtherNetwork(name) => named(UI_PE_OTHER_NETWORK, name),
        Finding::Interface(name) => named(UI_PE_ON_INTERFACE, name),
        Finding::OtherInterface(name) => named(UI_PE_OTHER_INTERFACE, name),
        Finding::NoNetwork => TextRef::new(UI_PE_NO_NETWORK),
        // Only macOS asks for a permission before it tells the name.
        Finding::NameUnknown(name, UnknownReason::PermissionMissing) => {
            named(UI_PE_NAME_HIDDEN, name)
        }
        Finding::NameUnknown(name, UnknownReason::Unsupported) => named(UI_PE_NAME_UNREAD, name),
        Finding::NameUnknown(_, why) => unread(Trigger::Network, *why),
        Finding::Unknown(fact, why) => unread(*fact, *why),
    }
}

fn kind(fact: Trigger) -> TextRef {
    TextRef::new(match fact {
        Trigger::Outputs => UI_PE_MONITORS,
        Trigger::Time => UI_PE_TIME,
        Trigger::Network => UI_PE_NET,
        Trigger::FocusedApp => UI_PE_APP,
    })
}

fn unread(fact: Trigger, why: UnknownReason) -> TextRef {
    let why = TextRef::new(match why {
        UnknownReason::Unsupported => UI_PE_UNSUPPORTED,
        UnknownReason::ServiceAbsent => UI_PE_SERVICE,
        UnknownReason::PermissionMissing => UI_PE_PERMISSION,
        UnknownReason::NotYetObserved => UI_PE_PENDING,
    });
    TextRef::new(UI_PE_UNREAD)
        .arg("fact", TextArg::Text(kind(fact)))
        .arg("reason", TextArg::Text(why))
}

fn day(day: Weekday) -> TextRef {
    TextRef::new(match day {
        Weekday::Mon => UI_PE_MON,
        Weekday::Tue => UI_PE_TUE,
        Weekday::Wed => UI_PE_WED,
        Weekday::Thu => UI_PE_THU,
        Weekday::Fri => UI_PE_FRI,
        Weekday::Sat => UI_PE_SAT,
        Weekday::Sun => UI_PE_SUN,
    })
}

pub(super) fn moment(now: LocalTime) -> TextRef {
    TextRef::new(UI_PE_MOMENT)
        .arg("day", TextArg::Text(day(now.day)))
        .arg("time", TextArg::Data(now.minute.to_string()))
}

fn range(when: &TimeCondition) -> TextRef {
    let days = if when.days.iter().eq(Weekday::ALL) {
        Some(TextRef::new(UI_PE_EVERY_DAY))
    } else if when.days.iter().eq(&Weekday::ALL[..5]) {
        Some(TextRef::new(UI_PE_WEEKDAYS))
    } else {
        list(when.days.iter().copied().map(day).collect())
    };
    TextRef::new(if when.to < when.from {
        UI_PE_RANGE_OVERNIGHT
    } else {
        UI_PE_RANGE
    })
    .arg("from", TextArg::Data(when.from.to_string()))
    .arg("to", TextArg::Data(when.to.to_string()))
    .arg(
        "days",
        days.map_or_else(|| TextArg::Data(String::new()), TextArg::Text),
    )
}

/// The editor announces a stable reason and leaves the current minute for reading.
pub(super) fn editor_notes(
    id: &NodeId,
    result: &Verdict,
    manual: bool,
    found: &[Finding],
) -> Vec<TreeNode> {
    let mut notes = vec![
        TreeNode::new(id.child("verdict"), NodeKind::Note)
            .with_text(verdict(result, manual, found, false))
            .with_live(Live::Polite),
    ];
    if let Some(now) = found.iter().find_map(|finding| match finding {
        Finding::InTime { now, .. } | Finding::OutOfTime { now, .. } => Some(*now),
        _ => None,
    }) {
        notes.push(TreeNode::new(id.child("observed-time"), NodeKind::Note).with_text(moment(now)));
    }
    notes
}
