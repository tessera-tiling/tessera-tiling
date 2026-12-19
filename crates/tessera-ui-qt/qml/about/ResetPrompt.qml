// SPDX-License-Identifier: GPL-3.0-or-later
// ResetPrompt.qml
// The question before the layouts are restored; closing it any other way is a no. The node of
// the question is the one the page holds; the answer goes back to the page.
import app.tesseratiling.tessera

QuestionPrompt {
    objectName: "diag-reset-prompt"
    actionPrefix: "diag-reset"
}
