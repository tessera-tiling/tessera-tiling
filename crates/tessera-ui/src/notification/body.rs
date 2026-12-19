// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification body a desktop server receives.

/// The body a desktop notification server receives.
///
/// The body names text Tessera did not write, such as a window's class, so it
/// is escaped for a server that parses markup. `server_markup` is `Some(false)`
/// for a server that shows markup as regular text, which gets the body as
/// written; `None` is a server that could not be asked, taken to parse markup.
pub fn notification_body(body: &str, server_markup: Option<bool>) -> String {
    if server_markup == Some(false) {
        return body.to_owned();
    }
    let mut out = String::with_capacity(body.len());
    for c in body.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}
