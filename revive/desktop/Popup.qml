import QtQuick
import Quickshell
import Quickshell.Wayland

// A panel that floats above the taskbar. A click beside it closes it.
PanelWindow {
    id: me

    property bool right: false
    property bool middle: false
    property int wide: 400
    property int high: 400
    default property alias content: box.data
    signal done

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: "transparent"
    exclusionMode: ExclusionMode.Normal
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    MouseArea {
        anchors.fill: parent
        onClicked: me.done()
    }
    Rectangle {
        id: box
        x: me.middle ? (parent.width - width) / 2 : me.right ? parent.width - width - Theme.gap : Theme.gap
        y: Settings.look.place === "top" ? Theme.gap : parent.height - height - Theme.gap
        width: Math.min(me.wide, parent.width - 2 * Theme.gap)
        height: Math.min(me.high, parent.height - 2 * Theme.gap)
        radius: Theme.round
        color: Theme.panel
        border.color: Theme.edge
        clip: true

        MouseArea {
            anchors.fill: parent
        }
    }
}
