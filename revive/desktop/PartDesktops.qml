import QtQuick
import Quickshell.WindowManager

Part {
    id: me
    label: "Desktops"
    width: row.width + 16
    still: true
    Row {
        id: row
        anchors.centerIn: parent
        height: me.opts.look === "numbers" ? 28 : me.opts.look === "dots" ? 9 : 16
        spacing: 5
        Repeater {
            model: WindowManager.windowsets
            Rectangle {
                required property var modelData
                visible: modelData.shouldDisplay
                width: me.opts.look === "numbers" ? 28 : me.opts.look === "dots" ? modelData.active ? 22 : 9 : 24
                height: me.opts.look === "numbers" ? 28 : me.opts.look === "dots" ? 9 : 16
                radius: me.opts.look === "numbers" ? 8 : 4.5
                color: modelData.active ? Theme.main : "transparent"
                border.width: modelData.active || me.opts.look === "numbers" ? 0 : 1.5
                border.color: Theme.mist
                Label {
                    visible: me.opts.look === "numbers"
                    anchors.centerIn: parent
                    text: parent.modelData.name
                    color: parent.modelData.active ? Theme.ink : Theme.mist
                }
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
