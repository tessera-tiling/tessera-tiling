// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import org.kde.layershell as LayerShell
GuideWindow {
    LayerShell.Window.scope: "tessera-shortcuts"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorNone
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand
    // Zero: the compositor centres the panel in the work area.
    LayerShell.Window.exclusionZone: 0
}
