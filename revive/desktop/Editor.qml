import QtQuick
import Quickshell
import Quickshell.Wayland

// Changes the taskbar. On the left all widgets, on the right the settings of the bar or
// of the chosen widget, and the bar itself, where widgets are dropped.
PanelWindow {
    id: me

    property string chosen
    readonly property var part: Settings.bar.find(p => p.id === chosen) ?? null
    readonly property var look: Settings.look
    readonly property int gap: look.floating ? Theme.gap : 0
    // What is being dragged: { type, id, set, wide }, and where it would go.
    property var held: null
    property int spot: -1
    property bool far: false
    signal done

    readonly property var items: {
        if (!held)
            return Settings.bar;
        const rest = Settings.bar.filter(p => p.id !== held.id);
        if (spot < 0)
            return rest;
        return [...rest.slice(0, spot), {
                id: "gap",
                type: "gap",
                wide: held.wide
            }, ...rest.slice(spot)];
    }

    function lift(what: var): void {
        held = what;
        spot = -1;
    }
    function drag(x: real, y: real): void {
        ghost.x = x - ghost.width / 2;
        ghost.y = y - ghost.height / 2;
        const p = plate.mapFromItem(null, x, y);
        if (p.y < -60 || p.y > plate.height + 60) {
            spot = -1;
            return;
        }
        // Counts the widgets whose middle is left of the mouse.
        let n = 0;
        items.forEach((it, i) => {
            const at = plate.places[i];
            if (it.type !== "gap" && at && p.x > at[0] + at[1] / 2)
                n++;
        });
        spot = n;
    }
    function drop(): void {
        if (!held)
            return;
        const rest = Settings.bar.filter(p => p.id !== held.id), it = {
            id: held.id || Settings.make(held.type).id,
            type: held.type,
            set: held.set ?? {}
        };
        const at = spot, old = held.id;
        held = null;
        spot = -1;
        if (at >= 0) {
            const next = [...rest.slice(0, at), it, ...rest.slice(at)];
            if (next.map(p => p.id).join() !== Settings.bar.map(p => p.id).join())
                Settings.setBar(next);
            chosen = it.id;
        } else if (old) {
            // Dragged off the bar.
            Settings.setBar(rest);
            chosen = "";
        }
    }
    function add(type: string): void {
        const it = Settings.make(type), l = Settings.bar;
        const at = l.findIndex(p => p.type === "spacer") + 1;
        Settings.setBar([...l.slice(0, at), it, ...l.slice(at)]);
        chosen = it.id;
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: "#80060C0E"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    MouseArea {
        anchors.fill: parent
        onClicked: me.chosen = ""
    }
    Shortcut {
        sequence: "Ctrl+Z"
        onActivated: Settings.undo()
    }
    Shortcut {
        sequence: "Escape"
        onActivated: me.done()
    }
    Shortcut {
        sequence: "Delete"
        enabled: me.part !== null
        onActivated: {
            Settings.setBar(Settings.bar.filter(p => p.id !== me.chosen));
            me.chosen = "";
        }
    }

    readonly property bool top_: look.place === "top"
    component Side: Glass {
        area: Qt.size(me.width, me.height)
        cover: 0.72
        y: me.look.place === "top" ? Settings.height + 2 * Theme.gap + me.gap : Theme.gap
        width: Math.min(360, (me.width - 3 * Theme.gap) / 2)
        height: me.height - Settings.height - me.gap - 3 * Theme.gap
        MouseArea {
            anchors.fill: parent
        }
    }

    Side {
        id: gallery
        x: Theme.gap
        property string group: "All"
        readonly property var shown: Object.keys(Parts.all).filter(t => {
            const p = Parts.all[t], w = find.text.toLowerCase();
            return (group === "All" || p.group === group) && (p.name + " " + p.about).toLowerCase().includes(w);
        })

        Label {
            x: 20
            y: 16
            height: 32
            text: "Widgets"
            font.pixelSize: Theme.title
            font.weight: Font.DemiBold
        }
        Rectangle {
            id: field
            x: 16
            y: 60
            width: parent.width - 32
            height: 40
            radius: Theme.control
            color: Theme.sunken
            Symbol {
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                name: "search"
            }
            TextInput {
                id: find
                anchors.fill: parent
                anchors.leftMargin: 42
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                focus: true
                color: Theme.white
                font.family: Theme.font
                font.pixelSize: Theme.text
                Accessible.name: "Search widgets"
                Label {
                    anchors.fill: parent
                    visible: find.text === ""
                    text: "Search"
                    color: Theme.mist
                }
            }
        }
        Flow {
            id: kinds
            x: 16
            y: 110
            width: parent.width - 32
            spacing: 4
            Repeater {
                model: Parts.groups
                Press {
                    required property string modelData
                    implicitHeight: 30
                    text: modelData
                    on: gallery.group === modelData
                    onPressed: gallery.group = modelData
                }
            }
        }
        ListView {
            id: cards
            anchors.top: kinds.bottom
            anchors.topMargin: 10
            anchors.bottom: parent.bottom
            x: 16
            width: parent.width - 32
            clip: true
            spacing: 8
            bottomMargin: 16
            interactive: contentHeight > height && !me.held
            boundsBehavior: Flickable.StopAtBounds
            model: gallery.shown

            delegate: Rectangle {
                id: card
                required property string modelData
                readonly property var it: Parts.all[modelData]
                readonly property int count: Settings.bar.filter(p => p.type === modelData).length

                width: cards.width
                height: 118
                radius: 12
                color: cardMouse.containsMouse ? Theme.hover : Theme.raised

                // The widget itself, on a piece of bar.
                Rectangle {
                    x: 8
                    y: 8
                    width: parent.width - 16
                    height: 54
                    radius: 8
                    color: Theme.sunken
                    clip: true
                    Loader {
                        id: sample
                        anchors.centerIn: parent
                        Component.onCompleted: {
                            const start = {
                                bar: stage,
                                opts: Parts.values(card.modelData, {})
                            };
                            if (card.modelData.startsWith("addon:"))
                                start.type = card.modelData;
                            setSource(Parts.file(card.modelData), start);
                        }
                    }
                    Rectangle {
                        visible: card.modelData === "spacer"
                        anchors.centerIn: parent
                        width: 90
                        height: 30
                        radius: 8
                        color: "transparent"
                        border.color: Theme.pulse
                        Symbol {
                            anchors.centerIn: parent
                            name: "distribute-horizontal-equal"
                        }
                    }
                }
                Label {
                    x: 14
                    y: 70
                    width: parent.width - 60
                    text: card.it.name
                    font.weight: Font.DemiBold
                }
                Label {
                    x: 14
                    y: 91
                    width: parent.width - 28
                    text: card.it.about
                    font.pixelSize: Theme.small
                    color: Theme.mist
                }
                Rectangle {
                    visible: card.count > 0
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    y: 70
                    width: 22
                    height: 22
                    radius: 11
                    gradient: Glow {}
                    Label {
                        anchors.centerIn: parent
                        text: card.count
                        font.pixelSize: Theme.small
                        font.weight: Font.DemiBold
                        color: Theme.ink
                    }
                }
                MouseArea {
                    id: cardMouse
                    property point start
                    anchors.fill: parent
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: me.held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    onPressed: e => start = Qt.point(e.x, e.y)
                    onPositionChanged: e => {
                        if (!pressed)
                            return;
                        if (!me.held && Math.hypot(e.x - start.x, e.y - start.y) > 8)
                            me.lift({
                                type: card.modelData,
                                id: "",
                                set: {},
                                wide: Math.max(40, Math.min(200, sample.item?.width ?? 60))
                            });
                        if (me.held) {
                            const p = mapToItem(null, e.x, e.y);
                            me.drag(p.x, p.y);
                        }
                    }
                    onReleased: me.held ? me.drop() : me.add(card.modelData)
                }
            }
            Label {
                visible: cards.count === 0
                text: "Nothing found"
                color: Theme.mist
            }
        }
    }

    Side {
        x: me.width - width - Theme.gap

        Label {
            x: me.part ? 60 : 20
            y: 16
            height: 32
            width: 170
            text: me.part ? Parts.all[me.part.type].name : "Taskbar"
            font.pixelSize: Theme.title
            font.weight: Font.DemiBold
        }
        Round {
            visible: me.part !== null
            x: 12
            y: 12
            name: "go-previous"
            label: "Back to the taskbar"
            onPressed: me.chosen = ""
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 16
            y: 14
            spacing: 6
            Round {
                size: 36
                opacity: Settings.past.length > 0 ? 1 : 0.35
                name: "edit-undo"
                label: "Undo"
                onPressed: Settings.undo()
            }
            Press {
                text: "Done"
                on: true
                onPressed: me.done()
            }
        }
        Flickable {
            anchors.fill: parent
            anchors.topMargin: 64
            anchors.leftMargin: 20
            anchors.rightMargin: 20
            anchors.bottomMargin: 1
            clip: true
            contentHeight: (me.part ? own : general).height + 20
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: own
                visible: me.part !== null
                width: parent.width
                spacing: 18
                Repeater {
                    model: me.part ? Parts.all[me.part.type].options.length : 0
                    Option {
                        required property int index
                        width: own.width
                        option: Parts.all[me.part?.type]?.options[index] ?? ({
                                name: "",
                                kind: ""
                            })
                        value: me.part ? Parts.values(me.part.type, me.part.set)[option.key] : null
                        onChanged: v => Settings.setOption(me.chosen, option.key, v)
                    }
                }
                Label {
                    visible: me.part !== null && Parts.all[me.part.type].options.length === 0
                    text: "Nothing to set here."
                    color: Theme.mist
                }
                Press {
                    text: "Remove from the bar"
                    icon: Quickshell.iconPath("edit-delete")
                    back: Theme.raised
                    onPressed: {
                        Settings.setBar(Settings.bar.filter(p => p.id !== me.chosen));
                        me.chosen = "";
                    }
                }
            }
            Column {
                id: general
                visible: me.part === null
                width: parent.width
                spacing: 8

                component Head: Label {
                    topPadding: 8
                    color: Theme.mist
                    font.pixelSize: Theme.small
                }
                component Row3: Flow {
                    id: line
                    property string key
                    property var choices
                    width: general.width
                    spacing: 6
                    Repeater {
                        model: line.choices
                        Mini {
                            required property var modelData
                            name: modelData[1]
                            look: Object.assign({}, me.look, {
                                hide: "never"
                            }, {
                                [line.key]: modelData[0]
                            })
                            on: me.look[line.key] === modelData[0]
                            onPressed: Settings.setLook(line.key, modelData[0])
                        }
                    }
                }

                Head {
                    text: "Ready-made"
                }
                Flow {
                    width: parent.width
                    spacing: 6
                    Repeater {
                        model: Settings.layouts
                        Mini {
                            required property var modelData
                            width: 74
                            name: modelData.name
                            look: Object.assign({}, modelData.look, {
                                hide: "never"
                            })
                            onPressed: Settings.useLayout(modelData)
                        }
                    }
                }
                Head {
                    text: "Place"
                }
                Row3 {
                    key: "place"
                    choices: [["bottom", "Bottom"], ["top", "Top"]]
                }
                Head {
                    text: "Width"
                }
                Row3 {
                    key: "wide"
                    choices: [["full", "Whole screen"], ["fit", "As needed"]]
                }
                Row3 {
                    visible: me.look.wide === "fit"
                    key: "align"
                    choices: [["left", "Left"], ["center", "Center"], ["right", "Right"]]
                }
                Head {
                    text: "Hiding"
                }
                Row3 {
                    key: "hide"
                    choices: [["never", "Never"], ["maximized", "Full windows"], ["auto", "Always"], ["under", "Behind"]]
                }
                Head {
                    text: "Background"
                }
                Row3 {
                    key: "back"
                    choices: [["solid", "Solid"], ["glass", "See-through"], ["none", "None"]]
                }
                Option {
                    width: parent.width
                    option: ({
                            name: "Float above the edge",
                            kind: "switch"
                        })
                    value: me.look.floating
                    onChanged: v => Settings.setLook("floating", v)
                }
                Option {
                    width: parent.width
                    option: ({
                            name: "Height",
                            kind: "slider",
                            from: 32,
                            to: 72,
                            unit: " px"
                        })
                    value: me.look.height
                    onChanged: v => Settings.setLook("height", v)
                }
                Option {
                    width: parent.width
                    option: ({
                            name: "Round corners",
                            kind: "slider",
                            from: 0,
                            to: 32,
                            unit: " px"
                        })
                    value: me.look.corners
                    onChanged: v => Settings.setLook("corners", v)
                }
            }
        }
    }

    // What the samples in the gallery think is their bar.
    QtObject {
        id: stage
        property string panel
        property bool editing: true
        signal toggle(string what)
        function barMenu(item: Item, more: var): void {
        }
        function preview(item: Item, windows: var): void {
        }
    }

    Plate {
        id: plate
        window: me
        editing: true
        chosen: me.chosen
        items: me.items
        x: me.look.wide === "full" ? me.gap : me.look.align === "left" ? me.gap : me.look.align === "right" ? me.width - width - me.gap : (me.width - width) / 2
        y: me.look.place === "top" ? me.gap : me.height - height - me.gap
        width: me.look.wide === "full" ? me.width - 2 * me.gap : Math.min(needed, me.width - 2 * me.gap)
        height: Settings.height
    }
    MouseArea {
        property point start
        anchors.fill: plate
        cursorShape: me.held ? Qt.ClosedHandCursor : Qt.OpenHandCursor
        onPressed: e => start = Qt.point(e.x, e.y)
        onPositionChanged: e => {
            if (!me.held && Math.hypot(e.x - start.x, e.y - start.y) > 6) {
                const i = plate.slotAt(start.x), p = Settings.bar[i];
                if (p)
                    me.lift({
                        type: p.type,
                        id: p.id,
                        set: p.set,
                        wide: Math.min(200, plate.places[i][1])
                    });
            }
            if (me.held) {
                const p = mapToItem(null, e.x, e.y);
                me.drag(p.x, p.y);
            }
        }
        onReleased: e => {
            if (me.held)
                me.drop();
            else
                me.chosen = Settings.bar[plate.slotAt(e.x)]?.id ?? "";
        }
    }
    // Follows the mouse while dragging.
    Rectangle {
        id: ghost
        visible: me.held !== null
        width: Math.max(ghostName.implicitWidth + 28, 60)
        height: 40
        radius: Theme.control
        gradient: Glow {}
        Label {
            id: ghostName
            anchors.centerIn: parent
            text: me.held ? (me.spot < 0 && me.held.id ? "Remove " : "") + Parts.all[me.held.type].name : ""
            color: Theme.ink
            font.weight: Font.DemiBold
        }
    }
}
