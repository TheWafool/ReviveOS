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
    signal finished(string next)

    function done(next: string): void {
        finished(next ?? "");
    }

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
        onClicked: me.done("")
    }
    Glass {
        area: Qt.size(me.width, me.screen?.height ?? me.height)
        x: box.x
        y: box.y
        width: box.width
        height: box.height
        opacity: box.opacity
        origin: Qt.point(0, 0)
        cover: 0.5
    }
    Item {
        id: box
        property real up: 14
        x: me.middle ? (parent.width - width) / 2 : me.right ? parent.width - width - Theme.gap : Theme.gap
        y: Settings.look.place === "top" ? Theme.gap - up : parent.height - height - Theme.gap + up
        width: Math.min(me.wide, parent.width - 2 * Theme.gap)
        height: Math.min(me.high, parent.height - 2 * Theme.gap)
        opacity: 0
        Component.onCompleted: {
            up = 0;
            opacity = 1;
        }
        Behavior on up {
            NumberAnimation {
                duration: 170
                easing.type: Easing.OutCubic
            }
        }
        Behavior on opacity {
            NumberAnimation {
                duration: 120
            }
        }

        MouseArea {
            anchors.fill: parent
        }
    }
}
