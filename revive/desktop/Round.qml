import QtQuick

// A round button with a line icon.
Rectangle {
    id: me

    property string name
    property string label
    property int size: 40
    property int picture: 20
    signal pressed

    width: size
    height: size
    radius: Theme.control
    color: mouse.containsMouse || activeFocus ? Theme.hover : "transparent"
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: label
    Keys.onReturnPressed: pressed()

    Symbol {
        anchors.centerIn: parent
        name: me.name
        size: me.picture
    }
    Behavior on color {
        ColorAnimation {
            duration: Theme.quick
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
