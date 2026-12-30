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
    gradient: on ? glow : null
    activeFocusOnTab: true
    border.width: 1
    border.color: activeFocus ? Theme.light : on ? "#50FFFFFF" : Theme.edge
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
        color: me.on ? "#30000000" : Theme.raised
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
    Glow {
        id: glow
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
