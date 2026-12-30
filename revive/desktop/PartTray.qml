import QtQuick
import Quickshell
import Quickshell.Services.SystemTray

Row {
    id: me
    required property var bar

    width: bar.editing ? Math.max(48, implicitWidth) : implicitWidth
    Repeater {
        model: SystemTray.items
        Part {
            id: one
            required property var modelData
            bar: me.bar
            width: 34
            label: modelData.title
            onPressed: modelData.activate()
            onMenu: if (modelData.hasMenu)
                opener.open()
            QsMenuAnchor {
                id: opener
                menu: one.modelData.menu
                anchor.item: one
                anchor.edges: Edges.Top
                anchor.gravity: Edges.Top
            }
            Image {
                anchors.centerIn: parent
                source: one.modelData.icon
                sourceSize: Qt.size(20, 20)
            }
        }
    }
}
