import QtQuick
import Quickshell

// A small menu at an item: entries are [text, function].
PopupWindow {
    id: me

    required property var parentWindow
    property var entries: []

    function show(item: Item, list: var): void {
        entries = list;
        anchor.item = item;
        visible = true;
    }

    anchor.window: anchor.item ? null : parentWindow
    readonly property bool below: Settings.look.place === "top"
    anchor.edges: (below ? Edges.Bottom : Edges.Top) | Edges.Left
    anchor.gravity: (below ? Edges.Bottom : Edges.Top) | Edges.Right
    anchor.margins.top: below ? 0 : -8
    anchor.margins.bottom: below ? -8 : 0
    implicitWidth: 220
    implicitHeight: list.height + 12
    color: "transparent"
    grabFocus: true

    Rectangle {
        anchors.fill: parent
        radius: Theme.control
        color: Theme.panel
        border.color: Theme.edge

        Column {
            id: list
            x: 6
            y: 6
            width: parent.width - 12
            Repeater {
                model: me.entries
                Rectangle {
                    id: line
                    required property var modelData
                    width: list.width
                    height: 36
                    radius: 6
                    color: mouse.containsMouse ? Theme.hover : "transparent"
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: modelData[0]
                    Label {
                        x: 12
                        height: parent.height
                        width: parent.width - 20
                        text: line.modelData[0]
                    }
                    MouseArea {
                        id: mouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            const act = line.modelData[1];
                            me.visible = false;
                            act();
                        }
                    }
                }
            }
        }
    }
}
