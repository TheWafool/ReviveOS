import QtQuick

// A flat button with a word, a picture, or both.
Rectangle {
    id: me

    property string text
    property string icon
    property bool on: false
    property int picture: 20
    property color back: "transparent"
    property color ink: on ? Theme.ink : Theme.white
    signal pressed
    signal wheeled(real steps)

    implicitWidth: row.implicitWidth + 24
    implicitHeight: 36
    radius: Theme.control
    color: on ? Theme.main : mouse.containsMouse || activeFocus ? Theme.hover : back
    gradient: on ? glow : null
    border.width: on || activeFocus ? 1 : 0
    border.color: activeFocus ? Theme.light : "#40FFFFFF"
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: text
    Keys.onReturnPressed: pressed()
    Keys.onSpacePressed: pressed()

    Glow {
        id: glow
    }
    Row {
        id: row
        anchors.centerIn: parent
        width: Math.min(implicitWidth, me.width - 16)
        spacing: 8

        Image {
            visible: me.icon !== ""
            anchors.verticalCenter: parent.verticalCenter
            source: me.icon
            sourceSize: Qt.size(me.picture, me.picture)
            width: me.picture
            height: me.picture
        }
        Label {
            visible: me.text !== ""
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, me.width - (me.icon !== "" ? me.picture + 24 : 16))
            text: me.text
            color: me.ink
            font.weight: Font.Medium
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
        onWheel: e => me.wheeled(e.angleDelta.y / 120)
    }
}
