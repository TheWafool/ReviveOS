import QtQuick

// A row on a sheet: picture, name, a second line, and buttons on the right.
Rectangle {
    id: me
    property string icon
    property string name
    property string about
    property bool on: false
    default property alias buttons: right.data
    signal pressed

    width: parent?.width ?? 300
    height: about ? 56 : 48
    radius: 5
    color: mouse.containsMouse ? Theme.hover : Theme.raised
    border.width: on ? 1 : 0
    border.color: Theme.main
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
    Symbol {
        visible: me.icon !== ""
        x: 14
        anchors.verticalCenter: parent.verticalCenter
        name: me.icon
        size: 22
    }
    Column {
        x: me.icon ? 50 : 14
        width: parent.width - x - right.width - 22
        anchors.verticalCenter: parent.verticalCenter
        Label {
            width: parent.width
            text: me.name
            font.weight: Font.Medium
        }
        Label {
            visible: text !== ""
            width: parent.width
            text: me.about
            font.pixelSize: Theme.small
            color: Theme.mist
        }
    }
    Row {
        id: right
        anchors.right: parent.right
        anchors.rightMargin: 10
        anchors.verticalCenter: parent.verticalCenter
        spacing: 6
    }
}
