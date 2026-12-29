// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification card: its texts, its buttons and the tree a notifier posts.

use super::layout_name;
use crate::hud::HudMessage;
use crate::preferences::navigation::SectionId;
use crate::preferences::overflow_policy_option_id;
use crate::toolkit::component::{Level, NodeKind, Symbol, TextArg, TextRef, Tree, TreeNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::tray::TrayAction;
use tessera_i18n::Localizer;

/// The catalog text of `message` with its arguments, the ids the HUD announces with.
pub(crate) fn message_text(message: HudMessage<'_>) -> TextRef {
    let text = TextRef::new(message.message());
    match message {
        HudMessage::LayoutChanged(layout) => text.arg("name", layout_name(layout)),
        HudMessage::LayoutChangedIn { layout, detail } => text
            .arg("name", layout_name(layout))
            .arg("detail", TextArg::Data(detail.to_owned())),
        HudMessage::CardDetail { place, windows } => text
            .arg("place", TextArg::Data(place.to_owned()))
            .arg("windows", TextArg::Data(windows.to_owned())),
        HudMessage::ScopeChanged(name) | HudMessage::ArrangementChanged(name) => {
            text.arg("name", TextArg::Data(name.to_owned()))
        }
        HudMessage::GeometryAdjusted {
            requested,
            effective,
        } => text
            .arg("requested", TextArg::Data(requested.to_owned()))
            .arg("effective", TextArg::Data(effective.to_owned())),
        HudMessage::GeometryRejected { layout } => text.arg("layout", layout_name(layout)),
        HudMessage::WindowCount(count)
        | HudMessage::Reorganized(count)
        | HudMessage::McpAgentsChanged(count)
        | HudMessage::WindowMaximumChanged(count) => text.arg(
            "count",
            TextArg::Count(i64::try_from(count).unwrap_or(i64::MAX)),
        ),
        HudMessage::WindowNotPlaced { app }
        | HudMessage::RuleSaved { app }
        | HudMessage::ScratchpadAssigned { app } => text.arg("app", TextArg::Data(app.to_owned())),
        HudMessage::NewVersion { version, running } => TextRef::lines([
            crate::preferences::updates::version_text(
                tessera_i18n::ids::UI_NEW_VERSION_AVAILABLE,
                version,
            ),
            text.arg("version", TextArg::Data(running.into())),
        ]),
        HudMessage::LayoutSuggestion { output, .. } => {
            text.arg("output", TextArg::Data(output.to_owned()))
        }
        HudMessage::FirstArrangement { key } if !key.is_empty() => TextRef::lines([
            text,
            TextRef::new(tessera_i18n::ids::UI_WELCOME_ALL),
            TextRef::verbatim(key),
        ]),
        HudMessage::TilingLeftOff | HudMessage::FirstArrangement { .. } => text,
        HudMessage::ShortcutNeedsAccessibility { path } => {
            text.arg("path", TextArg::Data(path.to_owned()))
        }
        HudMessage::OverflowApplied { policy, window } => text
            .arg(
                "policy",
                TextArg::Text(TextRef::new(overflow_policy_option_id(policy))),
            )
            .arg("window", TextArg::Data(window.to_owned())),
        HudMessage::SizeLimitFloated { window } | HudMessage::ResizeClamped { window } => {
            text.arg("window", TextArg::Data(window.to_owned()))
        }
        HudMessage::ReorganizedReturned { windows }
        | HudMessage::ReorganizedWaiting { windows } => {
            text.arg("windows", TextArg::Data(windows.to_owned()))
        }
        HudMessage::WindowsDoNotFit { output } | HudMessage::MinimumSizeDoesNotFit { output } => {
            text.arg("output", TextArg::Data(output.to_owned()))
        }
        HudMessage::ReorganizedBlocked { output, reason } => text
            .arg("output", TextArg::Data(output.to_owned()))
            .arg("reason", TextArg::Data(reason.to_owned())),
        HudMessage::ProfileSwitched(Some(profile)) => {
            text.arg("profile", TextArg::Data(profile.to_owned()))
        }
        HudMessage::ArrangeTray => text.arg(
            "entry",
            TextArg::Text(TextRef::new(tessera_i18n::ids::UI_TRAY_ORGANIZE)),
        ),
        HudMessage::RefusedShortcuts(number)
        | HudMessage::IgnoredSettings(number)
        | HudMessage::StartupProblems(number)
        | HudMessage::PresentationProblems(number)
        | HudMessage::Problems(number) => text.arg(
            "count",
            TextArg::Count(i64::try_from(number).unwrap_or(i64::MAX)),
        ),
        HudMessage::SizesUnsaved
        | HudMessage::WriteRefused
        | HudMessage::ShortcutKeysHeld
        | HudMessage::FirstArrangementFailed
        | HudMessage::SeeDiagnostics
        | HudMessage::CardLayout
        | HudMessage::ReorganizedNothing
        | HudMessage::WindowsUnavailable
        | HudMessage::WindowsEmpty
        | HudMessage::WindowsAlready
        | HudMessage::WindowsRestored
        | HudMessage::ProfileSwitched(None)
        | HudMessage::PermissionRevoked
        | HudMessage::PermissionGranted
        | HudMessage::FocusFollowsMouseChanged(_)
        | HudMessage::TilingSwitched(_)
        | HudMessage::NewWindowsToMainChanged(_)
        | HudMessage::PresentationModeChanged(_)
        | HudMessage::RuleNotSaved
        | HudMessage::MonitorOutsideScope
        | HudMessage::ScratchpadEmpty
        | HudMessage::ZoomToggled(_) => text,
    }
}

/// The tree of the desktop notification that announces `message`: the application names the
/// card, the message is its body.
pub fn notification(message: HudMessage<'_>) -> Tree {
    card(
        TextRef::new(tessera_i18n::ids::UI_NAV_BRAND),
        message_text(message),
        None,
        true,
        false,
        None,
    )
}

/// The tree of a desktop notification whose `title` and `body` are already worded: what a
/// notifier hands a host that posts it.
pub fn notification_of(title: &str, notice: impl Into<crate::hud::HudNotice>) -> Tree {
    let notice = notice.into();
    let picture = crate::notification::picture::picture_for_notice(&notice);
    // The system draws this card without the sign, so the first word says that it is an error.
    let body = match notice.level {
        Level::Failure => TextRef::new(tessera_i18n::Message::from_bundle("hud-notified-error"))
            .arg("text", TextArg::Data(notice.text)),
        _ => TextRef::verbatim(notice.text),
    };
    card(
        TextRef::verbatim(title),
        body,
        notice.actions,
        notice.body_action,
        notice.hold_longer,
        picture,
    )
}

/// Button labels and commands in display order, independently of the body target.
pub fn notification_actions(
    tree: &Tree,
    localizer: &Localizer,
) -> Vec<(String, crate::tray::TrayAction)> {
    tree.root()
        .children
        .iter()
        .skip(1)
        .filter_map(|node| Some((node.text.as_ref()?.resolve(localizer), node.action.clone()?)))
        .collect()
}

fn card(
    title: TextRef,
    body: TextRef,
    actions: Option<(crate::hud::NoticeAction, Option<crate::hud::NoticeAction>)>,
    body_action: bool,
    hold_longer: bool,
    picture: Option<crate::notification::NoticePicture>,
) -> Tree {
    let id = NodeId::root(Surface::Notification).child("notification");
    let card = TreeNode::new(id.clone(), NodeKind::Notification)
        .with_text(title)
        .with_symbol(Symbol::BrandMark)
        .with_child(TreeNode::new(id.child("body"), NodeKind::Info).with_text(body));
    let mut card = card;
    card.notice_hold_longer = hold_longer;
    card.notice_picture = picture;
    if let Some((first, second)) = actions {
        card.action = body_action.then(|| first.action.clone());
        for (name, button) in ["primary", "secondary"]
            .into_iter()
            .zip(std::iter::once(first).chain(second))
        {
            card = card.with_child(
                TreeNode::new(id.child(name), NodeKind::Button)
                    .with_text(button.label)
                    .with_action(button.action),
            );
        }
    }
    Tree::of(card)
}

/// The title and the body of the notification `tree` declares, worded by `localizer`; `None`
/// for a tree that is no notification card.
pub fn notification_text(tree: &Tree, localizer: &Localizer) -> Option<(String, String)> {
    let card = tree.root();
    if card.kind != NodeKind::Notification {
        return None;
    }
    let text = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(localizer));
    Some((text(card)?, card.children.first().and_then(text)?))
}

/// [`notification_text`] for a server that draws no buttons: the body ends with where to find what
/// a button would have done.
pub fn notification_text_without_buttons(
    tree: &Tree,
    localizer: &Localizer,
) -> Option<(String, String)> {
    let (title, mut body) = notification_text(tree, localizer)?;
    let mut swap_place = false;
    for (_, action) in notification_actions(tree, localizer) {
        if matches!(action, TrayAction::AnswerSwap { .. }) {
            if !swap_place {
                body.push('\n');
                body.push_str(&localizer.text("ui-swap-offer-open-layouts"));
                swap_place = true;
            }
            continue;
        }
        let place = match action {
            TrayAction::OpenPage(SectionId::About) => HudMessage::SeeDiagnostics,
            TrayAction::ArrangeAgain => HudMessage::ArrangeTray,
            _ => continue,
        };
        body.push('\n');
        body.push_str(&message_text(place).resolve(localizer));
    }
    Some((title, body))
}
#[test]
fn swap_notification_requires_button_and_names_the_recovery_page() {
    use crate::hud::{HudNotice, NoticeAction};
    use crate::preferences::SwapAnswer;
    let localizer = Localizer::with_locale("en");
    let button = |answer| NoticeAction {
        label: TextRef::verbatim("Answer"),
        action: TrayAction::AnswerSwap {
            id: "one".into(),
            answer,
        },
    };
    let mut notice = HudNotice::told(Level::Info, "Offer").with_actions(
        button(SwapAnswer::Apply),
        Some(button(SwapAnswer::Dismiss)),
        &localizer,
    );
    notice.body_action = false;
    notice.hold_longer = true;
    let tree = notification_of("Tessera", notice);
    assert!(tree.root().action.is_none());
    assert!(tree.root().notice_hold_longer);
    assert_eq!(notification_actions(&tree, &localizer).len(), 2);
    let (_, body) = notification_text_without_buttons(&tree, &localizer).unwrap();
    assert_eq!(
        body.matches(&localizer.text("ui-swap-offer-open-layouts"))
            .count(),
        1
    );
}
