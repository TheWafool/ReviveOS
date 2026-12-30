import QtQuick

// A switch in the quick settings: icon, name, and what is going on.
Rectangle {
    id: me

    property string icon
    property string name
    property string state_
    property bool on
    signal pressed

    height: 64
    radius: Theme.control
    color: on ? Theme.main : mouse.containsMouse ? Theme.hover : Theme.raised
    activeFocusOnTab: true
    border.width: activeFocus ? 2 : 0
    border.color: Theme.light
    Accessible.role: Accessible.CheckBox
    Accessible.name: name
    Accessible.checked: on
    Keys.onSpacePressed: pressed()

    Rectangle {
        x: 12
        anchors.verticalCenter: parent.verticalCenter
        width: 38
        height: 38
        radius: 19
        color: me.on ? Theme.ink : Theme.panel
        Symbol {
            anchors.centerIn: parent
            name: me.icon
        }
    }
    Column {
        x: 60
        width: parent.width - 68
        anchors.verticalCenter: parent.verticalCenter
        Label {
            width: parent.width
            text: me.name
            font.weight: Font.DemiBold
            color: me.on ? Theme.ink : Theme.white
        }
        Label {
            width: parent.width
            text: me.state_
            font.pixelSize: Theme.small
            color: me.on ? Theme.ink : Theme.mist
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
