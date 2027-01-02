// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

// A toast, a sheet and a question over a window of the scheme `dark` says: what each draws as
// its outline and radius, against the values written out here, not read from `Ui`.
QQC2.ApplicationWindow {
    id: window
    objectName: "preferences"
    width: 800
    height: 600
    visible: true
    property bool dark: false
    // The panels read the scheme from the window they are in, as the preferences window sets it.
    Component.onCompleted: {
        Ui.host = window;
        Translation.host = window.contentItem;
    }

    Item {
        objectName: "plain"
        width: 200
        height: 60
        CardSegment {}
    }

    Toast { id: toast }
    OverlaySheet { id: sheet; node: ({ children: [] }); Component.onCompleted: open() }
    QuestionPrompt {
        id: prompt
        question: ({ id: "q", name: "question", kind: "Question", text: "Delete it?", failure: false,
            defaultButton: "cancel", dialog: { modal: true, resizable: false, escape: "cancel" },
            children: [{ id: "cancel", name: "cancel", kind: "Button", text: "Keep" }] })
        Component.onCompleted: open()
    }


    Timer {
        interval: 300
        running: true
        onTriggered: {
            const bg = report.promptBg();
            if (!bg) { report.done = true; return; }
            report.promptOutline = String(bg.border.color) === String(Qt.alpha(bg.Kirigami.Theme.textColor, Translation.opacityOutlineSoft));
            report.promptRadius = bg.radius === 5;
            report.promptFill = String(bg.color) === String(bg.Kirigami.Theme.backgroundColor) && (bg.color.hslLightness < 0.5) === dark;
            report.done = true;
        }
    }

    QtObject {
        id: report
        objectName: "report"
        readonly property color windowSurface: Translation.colorWindowBackground
        readonly property color cardSurface: Translation.colorCard
        readonly property color sidebarSurface: Translation.colorSidebar
        readonly property color secondaryInk: Ui.mutedText
        readonly property color secondarySource: Qt.tint(Translation.colorWindowBackground, Kirigami.Theme.disabledTextColor)
        readonly property color secondaryText: Translation.colorText
        readonly property color secondaryGround: Translation.colorWindowBackground
        readonly property string secondaryGrounds: Translation.textGrounds.join(" ")
        readonly property bool secondaryAsked: Translation.moreContrast
        readonly property real mutedIcon: Translation.opacitySecondaryText
        readonly property string sheetOutlineSeen: String(sheet.background.border.color) + " vs " + String(Qt.alpha(sheet.background.Kirigami.Theme.textColor, Translation.opacityOutlineSoft)) + " bg " + sheet.background.Kirigami.Theme.backgroundColor
        readonly property bool sheetOutline: String(sheet.background.border.color) === String(Qt.alpha(sheet.background.Kirigami.Theme.textColor, Translation.opacityOutlineSoft))
        readonly property bool sheetRadius: sheet.background.radius === 5
        readonly property bool sheetFill: String(sheet.background.color) === String(sheet.Kirigami.Theme.backgroundColor)
            && (sheet.background.color.hslLightness < 0.5) === dark
        // The outline of the sheet, and the frame the desktop draws around its own groups there.
        readonly property string sheetBorder: String(sheet.background.border.color)
        readonly property string nativeFrame: String(Qt.alpha(sheet.background.Kirigami.Theme.textColor, Kirigami.Theme.frameContrast))
        // The share of the text colour in the outline of an area card.
        readonly property real cardShare: Translation.opacityOutlineMid
        readonly property real frameShare: Kirigami.Theme.frameContrast
        property bool promptOutline: false
        property bool promptRadius: false
        property bool promptFill: false

        property bool done: false
        function promptBg() { return find(prompt.parent, "prompt-background"); }

        function find(item, name) {
            if (item.objectName === name)
                return item;
            for (const child of item.children) {
                const hit = find(child, name);
                if (hit)
                    return hit;
            }
            return null;
        }
    }
}
