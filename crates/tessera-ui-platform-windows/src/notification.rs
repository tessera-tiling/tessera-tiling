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
}

impl AppNotificationPayload {
    /// Resolves the core notification tree with the application's localizer.
    pub fn from_tree(tree: &Tree, localizer: &Localizer) -> Option<Self> {
        let (title, body) = notification_text(tree, localizer)?;
        Some(Self { title, body })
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
        format!(
            "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
            xml_text(&self.title),
            xml_text(&self.body)
        )
    }

    /// Returns title and body without copying their text.
    pub fn into_parts(self) -> (String, String) {
        (self.title, self.body)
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
    fn toast_xml_escapes_markup_in_the_text() {
        let payload = AppNotificationPayload {
            title: "A & B".into(),
            body: "<move> done".into(),
        };
        assert_eq!(
            payload.toast_xml(),
            "<toast><visual><binding template=\"ToastGeneric\"><text>A &amp; B</text><text>&lt;move&gt; done</text></binding></visual></toast>"
        );
    }
}
