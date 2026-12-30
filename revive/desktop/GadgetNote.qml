import QtQuick

// A note that is saved while you type.
Item {
    id: me
    property var gadget
    implicitWidth: 240
    implicitHeight: 200
    Rectangle {
        anchors.fill: parent
        anchors.margins: 7
        radius: 4
        color: "#FFF1B8"
        border.color: "#021217"
        clip: true
        TextEdit {
            id: text
            anchors.fill: parent
            anchors.margins: 12
            anchors.topMargin: 26
            wrapMode: TextEdit.Wrap
            textFormat: TextEdit.PlainText
            font.family: Theme.font
            font.pixelSize: 15
            color: "#33290A"
            selectByMouse: true
            Accessible.name: "Note"
            Component.onCompleted: text.text = me.gadget.it.text ?? ""
            onTextChanged: if (activeFocus)
                save.restart()
            onActiveFocusChanged: if (!activeFocus && save.running) {
                save.stop();
                save.triggered();
            }
        }
        Label {
            x: 12
            y: 26
            visible: text.text === "" && !text.activeFocus
            text: "Click to write"
            color: "#7A6930"
        }
        Timer {
            id: save
            interval: 700
            onTriggered: me.gadget.save({
                text: text.text
            })
        }
    }
}
