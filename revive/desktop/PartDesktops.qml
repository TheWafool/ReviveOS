import QtQuick
import Quickshell.WindowManager

Part {
    label: "Desktops"
    width: row.width + 16
    still: true
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 5
        Repeater {
            model: WindowManager.windowsets
            Rectangle {
                required property var modelData
                visible: modelData.shouldDisplay
                width: 24
                height: 16
                radius: 4
                color: modelData.active ? Theme.main : "transparent"
                border.width: modelData.active ? 0 : 1.5
                border.color: Theme.mist
                MouseArea {
                    anchors.fill: parent
                    anchors.topMargin: -10
                    anchors.bottomMargin: -10
                    anchors.leftMargin: -2
                    anchors.rightMargin: -2
                    onClicked: parent.modelData.activate()
                }
            }
        }
    }
}
