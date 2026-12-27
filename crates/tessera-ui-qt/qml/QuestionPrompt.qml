// SPDX-License-Identifier: GPL-3.0-or-later
// QuestionPrompt.qml
// A `Question` node of `tessera-ui`, realized as a Kirigami prompt. The node decides everything:
// its text is the title, its `body` child the subtitle, and its buttons follow in the order the
// node lists them, the default one being the button the node names (`defaultButton`: cancel, so
// Enter never confirms). A question that carries `failure` is destructive: its last
// button is drawn in the negative colour. Pressing a button emits `answered` with the button's
// name; closing the prompt any other way (Escape, the close button) answers `dismissName`, the
// name of the button the node declares for Escape (`dialog.escape`), and the icon of a button is the
// symbol the node gives it, none when it gives none.
// Nothing here knows an id or an order: the page that holds the prompt maps the name to the node
// (`Ui.part`) and carries the answer back.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Kirigami.PromptDialog {
    id: prompt

    background: Rectangle {
        objectName: "prompt-background"
        color: Kirigami.Theme.backgroundColor
        radius: Translation.values.measureCardRadius
        border.width: Translation.values.measureCardBorder
        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutlineSoft)
    }

    // The question's node (`null` while none is asked).
    property var question: null
    // Names the buttons in the page's objectNames: `<actionPrefix>-<button name>`.
    property string actionPrefix: ""

    signal answered(string name)

    // The question's buttons in the node's order.
    readonly property var buttons: question ? question.children.filter(child => child.kind === "Button") : []
    // What Escape and the close button answer: the button the core declares for Escape
    // (`dialog.escape`), whatever the order. Empty while no question is asked or it names none.
    readonly property string dismissName: buttons.find(child => child.id === question.dialog?.escape)?.name ?? ""

    parent: QQC2.Overlay.overlay
    // Where the core anchors the question (`anchor`): at the centre of the window. A node that
    // declares none gets no placement rule here, so Kirigami's own centring is replaced too.
    readonly property bool centered: !!(question && question.anchor && question.anchor.kind === "center")
    // The overlay adopts the prompt a frame after creation; no placement until it does.
    x: prompt.centered && parent ? Math.round((parent.width - width) / 2) : 0
    y: prompt.centered && parent ? Math.round((parent.height - height) / 2) : 0
    modal: !!(question && question.dialog && question.dialog.modal)
    // Escape closes the question only when the node names a button for it (`dialog.escape`).
    closePolicy: question?.dialog?.escape ? QQC2.Popup.CloseOnEscape : QQC2.Popup.NoAutoClose
    title: Ui.text(question)
    readonly property var bodyNode: Ui.part(question, "body")
    subtitle: bodyNode?.scrolls ? "" : Ui.text(bodyNode)
    QQC2.ScrollView {
        objectName: "prompt-body"
        // As wide as the core wraps the text: the view has no width of its own.
        Layout.fillWidth: true
        implicitWidth: prompt.wrapWidth
        visible: !!prompt.bodyNode?.scrolls
        implicitHeight: visible ? Math.min(contentHeight, prompt.bodyNode.maxHeight) : 0
        contentWidth: availableWidth
        QQC2.Label { textFormat: Text.PlainText; width: parent.width; wrapMode: Text.Wrap; text: Ui.text(prompt.bodyNode) }
    }
    // The width the core wraps the body at (`wrapAt` of the body node, in characters): the body's
    // own width, so the dialog is that wide plus its padding. Zero when the node declares none.
    readonly property real wrapWidth: Ui.measure(Ui.part(question, "body")?.wrapAt) * Translation.values.measureCharPx
    // Kirigami's prompt insets the body on each side.
    readonly property real boxWidth: prompt.wrapWidth + prompt.leftPadding + prompt.rightPadding + 2 * Translation.spacingPromptBodyInset
    preferredWidth: prompt.wrapWidth > 0 ? prompt.boxWidth : implicitWidth
    maximumWidth: prompt.wrapWidth > 0 ? prompt.boxWidth : Number.POSITIVE_INFINITY
    standardButtons: Kirigami.Dialog.NoButton

    // Where the buttons of the question share their line: the end the node names (`buttons`).
    function lineUp(button) {
        const end = { "start": Qt.AlignLeading, "center": Qt.AlignHCenter, "end": Qt.AlignTrailing, "stretch": 0 }[prompt.question?.buttons];
        if (end !== undefined)
            button.QQC2.DialogButtonBox.buttonBox.alignment = end;
    }

    // The default button is the one the node names; a destructive question draws its last
    // button in the negative colour. The highlight is applied before the cosmetic alignment
    // and palette, each guarded: a button the box has not adopted yet must not keep the
    // default from showing highlighted, and a dress that ran before the buttons existed
    // retries until every action has one.
    property int dressPasses: 0
    // Return and Enter activate the focused button, the default one until the focus moves:
    // Qt Quick buttons take only Space on most platform themes. Each button is wired once.
    property var returnWired: []
    function answerOnReturn(button, action) {
        if (prompt.returnWired.includes(button))
            return;
        prompt.returnWired.push(button);
        const press = event => {
            event.accepted = true;
            action.trigger();
        };
        button.Keys.returnPressed.connect(press);
        button.Keys.enterPressed.connect(press);
    }
    function dress() {
        let missing = false;
        for (let index = 0; index < footerActions.count; ++index) {
            const action = footerActions.objectAt(index);
            const button = prompt.customFooterButton(action);
            if (!button) {
                missing = true;
                continue;
            }
            const isDefault = prompt.question && action.nodeId === prompt.question.defaultButton;
            button.objectName = action.objectName + "-button";
            button.highlighted = isDefault;
            if (isDefault)
                button.forceActiveFocus();
            prompt.answerOnReturn(button, action);
            if (button.QQC2.DialogButtonBox.buttonBox)
                prompt.lineUp(button);
            if (button.palette)
                button.palette.buttonText = prompt.question && prompt.question.failure && index === footerActions.count - 1 ? Translation.stateText(Kirigami.Theme.negativeTextColor, button.highlighted ? button.palette.highlight : button.palette.button) : Kirigami.Theme.textColor;
        }
        if (missing && prompt.dressPasses < 5) {
            prompt.dressPasses++;
            Qt.callLater(prompt.dress);
        }
    }

    function rebuild() {
        const list = [];
        for (let index = 0; index < footerActions.count; ++index)
            list.push(footerActions.objectAt(index));
        prompt.customFooterActions = list;
        prompt.dressPasses = 0;
        Qt.callLater(prompt.dress);
    }

    readonly property Instantiator footerActions: Instantiator {
        model: prompt.buttons
        delegate: Kirigami.Action {
            required property var modelData
            readonly property string nodeId: modelData.id
            objectName: prompt.actionPrefix + "-" + modelData.name
            text: Ui.text(modelData)
            icon.name: Ui.symbol(modelData.symbol)
            onTriggered: prompt.answered(modelData.name)
        }
        onObjectAdded: prompt.rebuild()
        onObjectRemoved: prompt.rebuild()
    }

    onOpened: prompt.dress()
    onClosed: prompt.answered(prompt.dismissName)
}
