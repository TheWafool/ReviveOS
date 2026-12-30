import QtQuick

// The base of every part of the taskbar: a place that reacts to the mouse.
Rectangle {
    id: me

    required property var bar
    // Its options, see Parts.qml.
    property var opts: ({})
    property string label
    property bool open: false
    property bool still: false
    readonly property bool hovered: mouse.containsMouse
    readonly property real mouseX: mouse.mouseX
    signal pressed
    signal menu
    signal wheeled(real steps)

    height: Settings.height - 8
    radius: Theme.control
    color: !still && (open || mouse.containsMouse) ? Theme.hover : "transparent"
    Accessible.role: Accessible.Button
    Accessible.name: label
    onMenu: bar.barMenu(me, [])

    Behavior on color {
        ColorAnimation {
            duration: Theme.quick
        }
    }
    MouseArea {
        id: mouse
        z: -1
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: e => e.button === Qt.RightButton ? me.menu() : me.pressed()
        onWheel: e => me.wheeled(e.angleDelta.y / 120)
    }
}
