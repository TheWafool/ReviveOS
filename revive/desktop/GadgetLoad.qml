import QtQuick

Item {
    id: me
    property var gadget
    implicitWidth: 230
    implicitHeight: 108
    // The taskbar's widget measures; this only draws it larger.
    PartLoad {
        id: load
        visible: false
        bar: ({
                panel: "",
                editing: false
            })
        opts: ({
                look: "graph",
                cpu: true,
                ram: true
            })
    }
    Column {
        x: 16
        y: 34
        width: parent.width - 32
        spacing: 12
        Repeater {
            model: [["Processor", load.busy], ["Memory", load.full]]
            Item {
                id: line
                required property var modelData
                width: parent.width
                height: 24
                Label {
                    text: line.modelData[0]
                    font.pixelSize: Theme.small
                }
                Label {
                    anchors.right: parent.right
                    text: Math.round(line.modelData[1] * 100) + "%"
                    font.pixelSize: Theme.small
                }
                Rectangle {
                    y: 18
                    width: parent.width
                    height: 6
                    radius: 3
                    color: Theme.sunken
                    Rectangle {
                        width: Math.max(6, parent.width * line.modelData[1])
                        height: 6
                        radius: 3
                        color: line.modelData[1] > 0.9 ? Theme.amber : Theme.main
                    }
                }
            }
        }
    }
}
