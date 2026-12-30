import QtQuick
import Quickshell
import Quickshell.Wayland

// The window of the taskbar: where it is, and when it hides.
PanelWindow {
    id: bar

    required property var modelData
    property string panel
    readonly property var look: Settings.look
    readonly property int gap: look.floating ? Theme.gap : 0
    readonly property bool top_: look.place === "top"
    readonly property bool covered: ToplevelManager.toplevels.values.some(w => (w.maximized || w.fullscreen) && !w.minimized)
    readonly property bool away: panel === "" && !hover.hovered && (look.hide === "auto" || look.hide === "maximized" && covered)
    signal toggle(string what)
    signal configure(string id)

    screen: modelData
    anchors {
        top: bar.top_
        bottom: !bar.top_
        left: true
        right: true
    }
    // The room above the bar is for its shadow.
    readonly property int room: 26
    implicitHeight: Settings.height + gap + room
    exclusiveZone: look.hide === "never" ? Settings.height + gap : 0
    WlrLayershell.layer: look.hide === "under" ? WlrLayer.Bottom : WlrLayer.Top
    color: "transparent"
    // Clicks beside a short or hidden bar go to what is behind it.
    mask: Region {
        x: bar.away ? 0 : plate.x
        y: bar.away ? bar.top_ ? 0 : bar.height - 3 : bar.top_ ? 0 : bar.room
        width: bar.away ? bar.width : plate.width
        height: bar.away ? 3 : bar.height - bar.room
    }

    // The editor shows its own bar. Only the content hides: without its window the menu would be lost.
    Item {
        visible: bar.panel !== "edit"
        anchors.fill: parent
        HoverHandler {
            id: hover
        }
        Plate {
            id: plate
            window: bar
            panel: bar.panel
            x: Settings.look.wide === "full" ? bar.gap : Settings.look.align === "left" ? bar.gap : Settings.look.align === "right" ? bar.width - width - bar.gap : (bar.width - width) / 2
            y: (bar.away ? (bar.top_ ? -1 : 1) * (bar.height + 4) : 0) + (bar.top_ ? bar.gap : bar.room)
            width: Settings.look.wide === "full" ? bar.width - 2 * bar.gap : Math.min(needed, bar.width - 2 * bar.gap)
            height: Settings.height
            onToggle: what => bar.toggle(what)
            onConfigure: id => bar.configure(id)
            Behavior on y {
                NumberAnimation {
                    duration: 140
                    easing.type: Easing.OutCubic
                }
            }
        }
    }
}
