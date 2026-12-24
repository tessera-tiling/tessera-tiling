// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2

// Native mnemonic labels consume a single ampersand. Keep the control text and accessible name literal.
Binding {
    required property QQC2.AbstractButton button
    target: button.contentItem
    property: "text"
    when: button.text.includes("&") && !!button.contentItem && "text" in button.contentItem
    value: button.text.replace(/&/g, "&&")
}
