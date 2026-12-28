// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

// Questions over the same prompt: one whose node lists `cancel` then `confirm` (and is
// destructive), one that lists `confirm` first, one whose refusal is not called `cancel`, one the
// core declares not modal and one for which it declares no Escape. The prompt draws what the node
// says: the default button is the one the node names, and modality and the button Escape answers
// are what the node declares in `dialog`.
QQC2.ApplicationWindow {
    id: window
    objectName: "preferences"
    width: 800
    height: 600
    visible: true

    property string logged: ""
    readonly property color danger: Translation.colorDanger
    QQC2.Label { objectName: "log"; text: window.logged }
    property string sampledDefaults: ""
    function sampleDefaults() {
        sampledDefaults = [ordered, swapped].map(prompt => prompt.customFooterActions
            .filter(action => prompt.customFooterButton(action)?.Accessible.defaultButton)
            .map(action => action.nodeId).join("+")).join(",");
    }

    function node(key, names, failure, refusal, dialog) {
        return {
            id: "window/question:" + key, name: "question", key: key, kind: "Question",
            text: "Delete it?", failure: failure,
            destructiveButton: failure ? "confirm" : null,
            // The core names the default button of every question, whatever the order.
            defaultButton: refusal ?? "cancel",
            // The core declares how the question acts as a window: modal, fixed in size, and the
            // button Escape presses. The prompt answers that one when it is closed any other way.
            dialog: dialog ?? { modal: true, resizable: false, escape: refusal ?? "cancel" },
            children: [{ id: "body", name: "body", kind: "Note", text: "Body" }].concat(
                names.map(name => ({ id: name, name: name, kind: "Button", text: name === "confirm" ? "Delete" : "Keep" })))
        };
    }

    QuestionPrompt {
        id: ordered
        objectName: "ask-ordered"
        actionPrefix: "ask-ordered"
        question: window.node("a", ["cancel", "confirm"], true)
        onAnswered: name => window.logged = "ask-ordered:" + name
    }
    QuestionPrompt {
        objectName: "ask-swapped"
        id: swapped
        actionPrefix: "ask-swapped"
        question: window.node("b", ["confirm", "cancel"], false)
    }
    // A question whose refusal is not called `cancel`: Escape answers the button the node declares.
    QuestionPrompt {
        objectName: "ask-renamed"
        actionPrefix: "ask-renamed"
        question: window.node("c", ["keep", "confirm"], false, "keep")
        onAnswered: name => window.logged = "ask-renamed:" + name
    }
    // A question the core does not declare modal.
    QuestionPrompt {
        objectName: "ask-modeless"
        actionPrefix: "ask-modeless"
        question: window.node("d", ["cancel", "confirm"], false, undefined,
                              { modal: false, resizable: false, escape: "cancel" })
    }
    // A question for which the core declares no Escape: closing it answers no button.
    QuestionPrompt {
        objectName: "ask-silent"
        actionPrefix: "ask-silent"
        question: window.node("e", ["cancel", "confirm"], false, undefined,
                              { modal: true, resizable: false, escape: null })
        onAnswered: name => window.logged = "ask-silent:" + name
    }
}
