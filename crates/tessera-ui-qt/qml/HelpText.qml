// SPDX-License-Identifier: GPL-3.0-or-later
// A help text on a row, in the caption size and the line height of the core. Qt keeps the font's
// own height for one line whatever `lineHeight` says, so the layout around it takes `linesHeight`.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.Label {
    readonly property real linesHeight: lineCount * lineHeight

    textFormat: Text.PlainText
    font.pointSize: Translation.fontPointSizeCaption
    lineHeight: Translation.textLineHeight(font.pointSize)
    lineHeightMode: Text.FixedHeight
    verticalAlignment: Text.AlignVCenter
    wrapMode: Text.Wrap
    color: Ui.mutedText
}
