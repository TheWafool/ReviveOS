import QtQuick
import Quickshell

// The taskbar itself: its background and its widgets. The editor shows the same one.
Item {
    id: me

    // The window it is in, for menus, and which panel is open.
    required property var window
    property string panel
    property var items: Settings.bar
    property bool editing: false
    property string chosen
    readonly property var look: Settings.look
    readonly property int pad: Math.max(5, look.corners / 3)
    readonly property int space: 4
    readonly property real needed: {
        let w = 2 * pad - space;
        for (let i = 0; i < slots.count; i++)
            w += (slots.itemAt(i)?.natural ?? 0) + space;
        return w;
    }
    signal toggle(string what)
    signal configure(string id)

    // The left edge of every widget. Those that fill share what is left.
    readonly property var places: {
        const free = Math.max(0, width - needed);
        let fill = 0;
        for (let i = 0; i < slots.count; i++)
            fill += slots.itemAt(i)?.fills ? 1 : 0;
        let x = pad;
        const out = [];
        for (let i = 0; i < slots.count; i++) {
            const s = slots.itemAt(i);
            const w = (s?.natural ?? 0) + (s?.fills ? free / fill : 0);
            out.push([x, w]);
            x += w + space;
        }
        return out;
    }

    function show(item: Item, list: var): void {
        menu.show(item, list);
    }
    function barMenu(item: Item, more: var): void {
        const slot = me.slotAt(item.mapToItem(me, item.width / 2, 0).x);
        const own = slot >= 0 && Parts.all[items[slot].type].options.length > 0 ? [["Set up " + Parts.all[items[slot].type].name.toLowerCase(), () => me.configure(items[slot].id)]] : [];
        show(item, [...(more ?? []), ...own, ["Edit taskbar", () => me.configure("")]]);
    }
    function slotAt(x: real): int {
        return places.findIndex(p => x >= p[0] - space / 2 && x < p[0] + p[1] + space / 2);
    }

    Menu {
        id: menu
        parentWindow: me.window
    }
    Glass {
        id: plate
        visible: me.look.back !== "none"
        anchors.fill: parent
        radius: me.look.corners
        cover: me.look.back === "glass" ? 0.35 : 0.72
        area: Qt.size(me.window.width, me.window.screen?.height ?? 0)
        origin: Qt.point(me.x, me.y + (me.window.top_ ? 0 : area.height - me.window.height))
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.RightButton
        onClicked: me.show(me, [["Edit taskbar", () => me.configure("")]])
    }
    Repeater {
        id: slots
        model: ScriptModel {
            values: me.items
            objectProp: "id"
        }
        Item {
            id: slot
            required property var modelData
            required property int index
            readonly property bool fills: modelData.type === "spacer" && Parts.values("spacer", modelData.set).kind === "fill" && me.look.wide !== "fit"
            readonly property real natural: modelData.type === "gap" ? modelData.wide : loader.item?.width ?? 0
            readonly property bool on: me.editing && modelData.id === me.chosen

            x: me.places[index]?.[0] ?? 0
            width: me.places[index]?.[1] ?? 0
            height: me.height

            Behavior on x {
                enabled: me.editing
                NumberAnimation {
                    duration: 130
                    easing.type: Easing.OutCubic
                }
            }
            Rectangle {
                visible: slot.modelData.type === "gap"
                anchors.fill: parent
                anchors.topMargin: 5
                anchors.bottomMargin: 5
                radius: Theme.control
                color: "transparent"
                border.width: 2
                border.color: Theme.main
            }
            Loader {
                id: loader
                anchors.centerIn: parent
                readonly property var set: slot.modelData.set
                // The settings of a widget change while it is there.
                onSetChanged: if (item)
                    item.opts = Parts.values(slot.modelData.type, set)
                Component.onCompleted: if (Parts.all[slot.modelData.type])
                    setSource(Parts.file(slot.modelData.type), {
                        bar: me,
                        opts: Parts.values(slot.modelData.type, set)
                    })
            }
            Rectangle {
                visible: me.editing && slot.modelData.type !== "gap"
                anchors.fill: parent
                anchors.topMargin: 3
                anchors.bottomMargin: 3
                radius: Theme.control
                color: slot.modelData.type === "spacer" ? Qt.alpha(Theme.raised, 0.6) : "transparent"
                border.width: slot.on ? 2 : slot.modelData.type === "spacer" ? 1 : 0
                border.color: slot.on ? Theme.light : Theme.edge
            }
        }
    }
}
