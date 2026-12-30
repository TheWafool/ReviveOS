import QtQuick

// Over the table when a game has ended: what happened, the results, and a way on.
Item {
    id: me
    property string title
    property var lines: []
    property string button: "Play again"
    signal again

    anchors.fill: parent
    visible: title !== ""
    onVisibleChanged: if (visible)
        go.forceActiveFocus()

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 24, Math.max(250, body.implicitWidth + 56))
        height: body.implicitHeight + 44
        radius: Theme.round
        color: "#F20C2D36"
        border.color: "#8BEAF4"
        // Clicks do not go through to the table.
        MouseArea {
            anchors.fill: parent
        }
        Column {
            id: body
            anchors.centerIn: parent
            spacing: 10
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: me.title
                font.pixelSize: 26
                font.weight: Font.DemiBold
            }
            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 4
                Repeater {
                    model: me.lines
                    Label {
                        required property string modelData
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: modelData
                        color: Theme.mist
                    }
                }
            }
            Press {
                id: go
                anchors.horizontalCenter: parent.horizontalCenter
                text: me.button
                on: true
                onPressed: me.again()
            }
        }
    }
}
