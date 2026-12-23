// SPDX-License-Identifier: GPL-3.0-or-later
// The HUD as a layer-shell overlay: a Wayland compositor places a plain window itself and
// keeps nothing above the others, so the HUD asks for the overlay layer, with no keyboard
// focus and no exclusive zone. Anchored to the top-left corner of the screen the core chose,
// its margins are the offset Rust computed from the core's rectangle (`placeLeft`, `placeTop`):
// this file places nothing itself. Rust loads this file on Wayland and falls back to
// `HudWindow.qml` when `org.kde.layershell` is not installed.
import QtQuick
import org.kde.layershell as LayerShell

HudWindow {
    screen: Qt.application.screens[screenIndex]

    layerRejectsKeyboard: LayerShell.Window.keyboardInteractivity === LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.scope: "tessera-hud"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.keyboardInteractivity: pointerMode === "button" ? LayerShell.Window.KeyboardInteractivityOnDemand : LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft
    LayerShell.Window.margins.left: placeLeft
    LayerShell.Window.margins.top: placeTop
    LayerShell.Window.exclusionZone: -1
}
