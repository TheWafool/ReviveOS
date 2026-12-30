import QtQuick

// A line with a name and an on/off switch.
Item {
    id: me

    property string text
    property bool on
    signal pressed

    height: 40
    activeFocusOnTab: true
    Accessible.role: Accessible.CheckBox
    Accessible.name: text
    Accessible.checked: on
    Keys.onSpacePressed: pressed()

    Label {
        height: parent.height
        width: parent.width - 60
        text: me.text
    }
    Rectangle {
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: 44
        height: 24
        radius: 12
        color: me.on ? Theme.main : Theme.raised
        border.width: me.activeFocus ? 2 : 1
        border.color: me.activeFocus ? Theme.light : me.on ? Theme.main : Theme.edge
        Rectangle {
            x: me.on ? 23 : 3
            y: 3
            width: 18
            height: 18
            radius: 9
            color: me.on ? Theme.ink : Theme.mist
        }
    }
    MouseArea {
        anchors.fill: parent
        onClicked: me.pressed()
    }
}
