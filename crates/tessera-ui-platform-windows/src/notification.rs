// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification payload prepared from the core's notification tree.

#[cfg(windows)]
pub(crate) mod app_notification;
#[cfg(windows)]
pub(crate) mod picture_file;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::tray::notification_text;

/// Resolved title and body for a native Windows notification.
#[derive(Debug, Eq, PartialEq)]
pub struct AppNotificationPayload {
    title: String,
    body: String,
    pub(crate) actions: Buttons,
    body_action: bool,
    hold_longer: bool,
}

impl AppNotificationPayload {
    /// Resolves the core notification tree with the application's localizer.
    pub fn from_tree(tree: &Tree, localizer: &Localizer) -> Option<Self> {
        let (title, body) = notification_text(tree, localizer)?;
        Some(Self {
            title,
            body,
            actions: tessera_ui::toolkit::tray::notification_actions(tree, localizer),
            body_action: tree.root().action.is_some(),
            hold_longer: tree.root().notice_hold_longer,
        })
    }

    /// Resolved notification title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Resolved notification body.
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The toast XML `AppNotification` takes: the title and the body as the two generic lines.
    pub fn toast_xml(&self) -> String {
        self.xml_for("preview")
    }

    fn xml_for(&self, id: &str) -> String {
        self.xml_for_picture(id, None)
    }

    fn xml_for_picture(&self, id: &str, picture: Option<(&str, &str)>) -> String {
        let launch = self
            .body_action
            .then(|| tessera_ui::notification::body_action_index(self.actions.len()))
            .flatten()
            .map_or_else(String::new, |index| format!(" launch=\"{id}:{index}\""));
        let mut buttons = String::new();
        if !self.actions.is_empty() {
            buttons.push_str("<actions>");
            for (index, (label, _)) in self.actions.iter().enumerate() {
                let label = xml_text(label).replace('"', "&quot;");
                buttons.push_str(&format!(
                    "<action content=\"{label}\" arguments=\"{id}:{index}\"/>"
                ));
            }
            buttons.push_str("</actions>");
        }
        let image = picture.map_or_else(String::new, |(uri, description)| {
            format!(
                "<image placement=\"hero\" src=\"{}\" alt=\"{}\"/>",
                xml_attribute(uri),
                xml_attribute(description)
            )
        });
        format!(
            "<toast{launch}><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>{image}</binding></visual>{buttons}</toast>",
            xml_text(&self.title),
            xml_text(&self.body)
        )
    }
}

fn xml_attribute(text: &str) -> String {
    xml_text(text).replace('"', "&quot;")
}
/// `text` as XML element content.
fn xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
    }
    out
}

/// The notice of a refused swap with its comparison and its one button.
#[cfg(test)]
fn swap_offer_tree(localizer: &Localizer) -> Tree {
    use tessera_core::layout::LayoutId;
    use tessera_ui::hud::{HudNotice, HudPictureSource, NoticeAction};
    use tessera_ui::toolkit::component::{Level, TextRef};
    let mut notice = HudNotice::told(Level::Info, "Tall & Wide").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Apply"),
            action: tessera_ui::tray::TrayAction::AnswerSwap {
                id: "offer".into(),
                answer: tessera_ui::preferences::SwapAnswer::Apply,
            },
        },
        None,
        localizer,
    );
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::Wide),
    ));
    notice.body_action = false;
    tessera_ui::toolkit::tray::notification_of("Tessera", notice)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_picture_escapes_uri_and_alternative_text() {
        let payload = AppNotificationPayload {
            title: "App".into(),
            body: "Offer".into(),
            actions: vec![],
            body_action: false,
            hold_longer: false,
        };
        let xml =
            payload.xml_for_picture("notice", Some(("file:///A&B.png", "A \"wide\" <layout>")));
        assert!(xml.contains("<image placement=\"hero\" src=\"file:///A&amp;B.png\" alt=\"A &quot;wide&quot; &lt;layout&gt;\"/>"));
    }
    #[test]
    fn swap_picture_native_old_buttons_and_the_body_change_nothing() {
        use tessera_ui::tray::TrayAction;
        let localizer = Localizer::with_locale("en");
        let payload =
            AppNotificationPayload::from_tree(&swap_offer_tree(&localizer), &localizer).unwrap();
        let xml = payload.xml_for_picture("2-1", Some(("file:///C:/a.png", "Tall & Wide")));
        assert!(!xml.contains(" launch="), "{xml}");
        assert!(xml.contains("arguments=\"2-1:0\""), "{xml}");
        let callback: tessera_ui::tray::TrayActionCallback = std::sync::Arc::new(|_| {});
        let mut pending = Pending::from([("2-1".into(), (payload.actions, callback, None))]);
        // `1-1` is the first notice of an earlier process; a press on the body has no argument.
        for argument in ["1-1:0", "", "2-1", "2-1:1"] {
            assert!(invoked(&mut pending, argument).is_none(), "{argument:?}");
        }
        let (_, action) = invoked(&mut pending, "2-1:0").expect("the current button still works");
        assert!(matches!(action, TrayAction::AnswerSwap { id, .. } if id == "offer"));
    }
    #[test]
    fn swap_callback_expires_without_disabling_ordinary_notifications() {
        use tessera_ui::preferences::SwapAnswer;
        use tessera_ui::tray::TrayAction;
        let now = std::time::Instant::now();
        let callback: tessera_ui::tray::TrayActionCallback = std::sync::Arc::new(|_| {});
        let mut pending = Pending::from([
            (
                "swap".into(),
                (
                    vec![(
                        "Apply".into(),
                        TrayAction::AnswerSwap {
                            id: "offer".into(),
                            answer: SwapAnswer::Apply,
                        },
                    )],
                    callback.clone(),
                    Some(now),
                ),
            ),
            (
                "ordinary".into(),
                (
                    vec![("Open".into(), TrayAction::OpenPreferences)],
                    callback,
                    None,
                ),
            ),
        ]);
        assert!(invoked_at(&mut pending, "swap:0", now).is_none());
        assert!(invoked_at(&mut pending, "ordinary:0", now).is_some());
    }
    #[test]
    fn button_only_notice_has_no_body_launch() {
        let payload = AppNotificationPayload {
            title: "App".into(),
            body: "Offer".into(),
            actions: vec![(
                "Apply".into(),
                tessera_ui::tray::TrayAction::OpenPreferences,
            )],
            body_action: false,
            hold_longer: false,
        };
        let xml = payload.toast_xml();
        assert!(!xml.contains(" launch="));
        assert!(xml.contains("arguments=\"preview:0\""));
    }
    #[test]
    fn toast_xml_escapes_markup_in_the_text() {
        let payload = AppNotificationPayload {
            title: "A & B".into(),
            body: "<move> done".into(),
            actions: vec![],
            body_action: true,
            hold_longer: false,
        };
        assert_eq!(
            payload.toast_xml(),
            "<toast><visual><binding template=\"ToastGeneric\"><text>A &amp; B</text><text>&lt;move&gt; done</text></binding></visual></toast>"
        );
    }
}

#[cfg(test)]
#[test]
fn notice_xml_and_invocation_agree_on_the_button_and_body() {
    use tessera_ui::tray::TrayAction::*;
    let payload = AppNotificationPayload {
        title: "App".into(),
        body: "Done".into(),
        actions: vec![
            ("A & B".into(), OpenPreferences),
            ("Copy".into(), CopyReport),
        ],
        body_action: true,
        hold_longer: false,
    };
    let xml = payload.xml_for("notice");
    assert!(xml.contains("launch=\"notice:0\""));
    assert!(xml.contains("content=\"A &amp; B\""));
    assert!(xml.contains("arguments=\"notice:1\""));
    let mut pending = Pending::default();
    let (tx, rx) = std::sync::mpsc::channel();
    pending.insert(
        "notice".into(),
        (
            payload.actions,
            std::sync::Arc::new(move |action| tx.send(action).unwrap()),
            None,
        ),
    );
    assert!(invoked(&mut pending, "notice:2").is_none());
    let (callback, action) = invoked(&mut pending, "notice:1").unwrap();
    callback(action);
    assert_eq!(rx.try_recv().unwrap(), CopyReport);
    assert!(invoked(&mut pending, "notice:0").is_none());
}

#[cfg(test)]
#[test]
fn configuration_toast_labels_dispatch_their_own_actions() {
    use tessera_ui::hud::{HudNotice, NoticeAction};
    use tessera_ui::toolkit::component::{Level, TextRef};
    use tessera_ui::toolkit::tray::notification_of;
    use tessera_ui::tray::TrayAction::{OpenConfigFile, OpenPreferences};

    let localizer = Localizer::with_locale("en");
    let notice = HudNotice::told(Level::Failure, "Tiling paused").with_actions(
        NoticeAction {
            label: TextRef::new(tessera_i18n::ids::UI_CONFIG_PREFERENCES),
            action: OpenPreferences,
        },
        Some(NoticeAction {
            label: TextRef::new(tessera_i18n::ids::UI_CONFIG_OPEN),
            action: OpenConfigFile,
        }),
        &localizer,
    );
    let payload =
        AppNotificationPayload::from_tree(&notification_of("Tessera", notice), &localizer)
            .expect("a native notification");
    let xml = payload.xml_for("notice");
    for (label, expected) in [
        ("Open Preferences", OpenPreferences),
        ("Open the file", OpenConfigFile),
    ] {
        let (_, tail) = xml
            .split_once(&format!("content=\"{label}\" arguments=\""))
            .unwrap();
        let (argument, _) = tail.split_once('"').unwrap();
        let mut pending = Pending::from([(
            "notice".into(),
            (
                payload.actions.clone(),
                std::sync::Arc::new(|_| {}) as tessera_ui::tray::TrayActionCallback,
                None,
            ),
        )]);
        let (_, action) = invoked(&mut pending, argument).unwrap();
        assert_eq!(action, expected, "{label}");
    }
}

#[cfg(test)]
#[test]
fn unrelated_delivery_keeps_swap_callback() {
    use tessera_ui::preferences::SwapAnswer;
    use tessera_ui::tray::TrayAction;
    let callback: tessera_ui::tray::TrayActionCallback = std::sync::Arc::new(|_| {});
    let mut pending = Pending::from([
        (
            "swap".into(),
            (
                vec![(
                    "Apply".into(),
                    TrayAction::AnswerSwap {
                        id: "offer".into(),
                        answer: SwapAnswer::Apply,
                    },
                )],
                callback.clone(),
                None,
            ),
        ),
        (
            "ordinary".into(),
            (
                vec![("Open".into(), TrayAction::OpenPreferences)],
                callback,
                None,
            ),
        ),
    ]);
    retire_swap_deliveries(&mut pending, "ordinary");
    assert!(invoked(&mut pending, "swap:0").is_some());
}
#[cfg(test)]
#[test]
fn replacing_swap_delivery_keeps_ordinary_callbacks() {
    use tessera_ui::preferences::SwapAnswer;
    use tessera_ui::tray::TrayAction;
    let callback: tessera_ui::tray::TrayActionCallback = std::sync::Arc::new(|_| {});
    let swap = |id: &str| {
        (
            vec![(
                "Apply".into(),
                TrayAction::AnswerSwap {
                    id: id.into(),
                    answer: SwapAnswer::Apply,
                },
            )],
            callback.clone(),
            None,
        )
    };
    let mut pending = Pending::from([
        ("old".into(), swap("old-offer")),
        ("new".into(), swap("new-offer")),
        (
            "ordinary".into(),
            (
                vec![("Open".into(), TrayAction::OpenPreferences)],
                callback,
                None,
            ),
        ),
    ]);
    retire_swap_deliveries(&mut pending, "new");
    assert!(invoked(&mut pending, "old:0").is_none());
    assert!(invoked(&mut pending, "new:0").is_some());
    assert!(invoked(&mut pending, "ordinary:0").is_some());
}
type Buttons = Vec<(String, tessera_ui::tray::TrayAction)>;
#[cfg_attr(not(windows), allow(dead_code))]
type Pending = std::collections::HashMap<
    String,
    (
        Buttons,
        tessera_ui::tray::TrayActionCallback,
        Option<std::time::Instant>,
    ),
>;

#[cfg_attr(not(windows), allow(dead_code))]
fn retire_swap_deliveries(pending: &mut Pending, keep: &str) {
    let Some((replacement, _, _)) = pending.get(keep) else {
        return;
    };
    let retired: Vec<_> = pending
        .iter()
        .filter(|(id, (buttons, _, _))| {
            *id != keep && tessera_ui::notification::replaces_swap_actions(replacement, buttons)
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in retired {
        pending.remove(&id);
    }
}
#[cfg_attr(not(windows), allow(dead_code))]
fn invoked(
    pending: &mut Pending,
    argument: &str,
) -> Option<(
    tessera_ui::tray::TrayActionCallback,
    tessera_ui::tray::TrayAction,
)> {
    invoked_at(pending, argument, std::time::Instant::now())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn invoked_at(
    pending: &mut Pending,
    argument: &str,
    now: std::time::Instant,
) -> Option<(
    tessera_ui::tray::TrayActionCallback,
    tessera_ui::tray::TrayAction,
)> {
    let (id, index) = argument.split_once(':')?;
    if pending.get(id)?.2.is_some_and(|deadline| {
        !tessera_ui::notification::notice_delivery_current(0, 0, deadline, now)
    }) {
        pending.remove(id);
        return None;
    }
    let action = pending
        .get(id)?
        .0
        .get(index.parse::<usize>().ok()?)?
        .1
        .clone();
    Some((pending.remove(id)?.1, action))
}
