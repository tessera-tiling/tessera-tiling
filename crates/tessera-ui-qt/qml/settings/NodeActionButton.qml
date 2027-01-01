// SPDX-License-Identifier: GPL-3.0-or-later
// A node's text, state and drawn metrics on the native button; the caller handles its action.
import QtQuick
import app.tesseratiling.tessera

ActionButton {
    property var entry: null
    property var drawn: null
    metrics: drawn?.button ?? null
    primary: entry?.prominent === true
    readonly property string nodeId: entry?.id ?? ""
    text: Ui.text(entry)
    enabled: entry ? entry.enabled : false
}
