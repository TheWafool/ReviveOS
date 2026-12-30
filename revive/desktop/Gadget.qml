import QtQuick
import Quickshell

// A widget on the wallpaper. Under the mouse it shows how to move and remove it.
Item {
    id: me

    property var it
    property size area
    readonly property var kinds: ({
            clock: "GadgetClock.qml",
            note: "GadgetNote.qml",
            load: "GadgetLoad.qml",
            month: "GadgetMonth.qml"
        })

    function save(change: var): void {
        Settings.put("gadgets", Settings.opt.gadgets.map(g => g.id === it.id ? Object.assign({}, g, change) : g));
    }

    width: inside.item?.implicitWidth ?? 100
    height: inside.item?.implicitHeight ?? 60
    Component.onCompleted: place()
    onAreaChanged: place()
    function place(): void {
        x = Math.max(0, Math.min(area.width - width, it.x * area.width));
        y = Math.max(0, Math.min(area.height - height - 60, it.y * area.height));
    }

    // On small widgets the two buttons sit outside, or they would cover what it shows.
    readonly property bool small: height < 90
    HoverHandler {
        id: hover
        margin: me.small ? 34 : 0
    }
    Glass {
        anchors.fill: parent
        area: me.area
        origin: Qt.point(me.x, me.y)
        shadow: true
    }
    Loader {
        id: inside
        anchors.fill: parent
        Component.onCompleted: setSource(me.it.type.startsWith("addon:") ? "GadgetAddon.qml" : me.kinds[me.it.type] ?? "", {
            gadget: me
        })
    }
    Row {
        visible: hover.hovered || hold.drag.active
        anchors.right: parent.right
        anchors.rightMargin: 4
        y: !me.small ? 4 : me.y < 34 ? me.height + 2 : -30
        spacing: 2
        Rectangle {
            width: 28
            height: 28
            radius: 4
            color: hold.containsMouse ? Theme.hover : Theme.sunken
            Symbol {
                anchors.centerIn: parent
                size: 16
                name: "transform-move"
            }
            MouseArea {
                id: hold
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.SizeAllCursor
                drag.target: me
                drag.minimumX: 0
                drag.minimumY: 0
                drag.maximumX: me.area.width - me.width
                drag.maximumY: me.area.height - me.height
                onReleased: me.save({
                    x: me.x / me.area.width,
                    y: me.y / me.area.height
                })
            }
        }
        Round {
            size: 28
            picture: 14
            name: "window-close"
            label: "Remove widget"
            onPressed: Settings.put("gadgets", Settings.opt.gadgets.filter(g => g.id !== me.it.id))
        }
    }
}
