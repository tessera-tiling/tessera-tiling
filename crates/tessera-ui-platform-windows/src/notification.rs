// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification payload prepared from the core's notification tree.

#[cfg(windows)]
pub(crate) mod app_notification;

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
        format!(
            "<toast{launch}><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>{buttons}</toast>",
            xml_text(&self.title),
            xml_text(&self.body)
        )
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
            ),
        )]);
        let (_, action) = invoked(&mut pending, argument).unwrap();
        assert_eq!(action, expected, "{label}");
    }
}

type Buttons = Vec<(String, tessera_ui::tray::TrayAction)>;
#[cfg_attr(not(windows), allow(dead_code))]
type Pending = std::collections::HashMap<String, (Buttons, tessera_ui::tray::TrayActionCallback)>;

#[cfg_attr(not(windows), allow(dead_code))]
fn invoked(
    pending: &mut Pending,
    argument: &str,
) -> Option<(
    tessera_ui::tray::TrayActionCallback,
    tessera_ui::tray::TrayAction,
)> {
    let (id, index) = argument.split_once(':')?;
    let action = pending
        .get(id)?
        .0
        .get(index.parse::<usize>().ok()?)?
        .1
        .clone();
    Some((pending.remove(id)?.1, action))
}
