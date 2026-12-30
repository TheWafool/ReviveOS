import QtQuick
import Quickshell

// A small menu at an item: entries are [text, function].
PopupWindow {
    id: me

    property var entries: []
    // Opens upwards on the taskbar, downwards on the desktop.
    property bool up: true

    function show(item: Item, list: var): void {
        entries = list;
        anchor.item = item;
        at = -1;
        visible = true;
        keys.forceActiveFocus();
    }
    function start(i: int): void {
        const act = entries[i]?.[1];
        visible = false;
        act?.();
    }
    // The line the arrow keys are on.
    property int at: -1

    readonly property bool below: !up || Settings.look.place === "top"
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
        radius: 6
        color: Theme.panel
        border.color: "#021217"
        Item {
            id: keys
            focus: true
            Keys.onEscapePressed: me.visible = false
            Keys.onUpPressed: me.at = (me.at < 1 ? me.entries.length : me.at) - 1
            Keys.onDownPressed: me.at = (me.at + 1) % me.entries.length
            Keys.onReturnPressed: me.start(me.at)
        }

        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: 5
            color: "transparent"
            border.color: Theme.edge
        }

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
                    required property int index
                    width: list.width
                    height: 36
                    radius: 4
                    color: mouse.containsMouse || me.at === index ? Theme.hover : "transparent"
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
                        onClicked: me.start(line.index)
                    }
                }
            }
        }
    }
}
