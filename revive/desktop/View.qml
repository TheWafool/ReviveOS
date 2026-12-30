import QtQuick
import QtQuick.Layouts
import Quickshell

// Draws what an addon describes: tables with a kind and items, see docs/addons.md.
Loader {
    id: me

    property var node
    // Which widget it belongs to, for buttons.
    property string type
    readonly property string kind: node?.kind ?? (Array.isArray(node) ? "column" : "")
    readonly property var items: Array.isArray(node) ? node : node?.items ?? []
    readonly property string first: String(items[0] ?? node?.text ?? "")
    readonly property bool wide: node?.fill === true || ["space", "bar", "slider", "field", "graph", "switch", "line"].includes(kind)
    readonly property color ink: ({
            soft: Theme.mist,
            main: Theme.main,
            warn: Theme.amber
        })[node?.color] ?? Theme.white

    function press(number: var, value: var): void {
        if (typeof number === "number")
            Addons.press(type, number, value);
    }

    sourceComponent: ({
            row: row,
            column: column,
            text: text,
            icon: icon,
            image: image,
            button: button,
            field: field,
            switch: toggle,
            slider: slider,
            bar: bar,
            graph: graph,
            space: space,
            line: line
        })[kind] ?? null

    component Inside: Loader {
        id: inside
        property var part
        source: "View.qml"
        visible: item?.kind !== ""
        Binding {
            target: inside.item
            property: "node"
            value: inside.part
        }
        Binding {
            target: inside.item
            property: "type"
            value: me.type
        }
    }

    Component {
        id: row
        RowLayout {
            spacing: me.node?.gap ?? 8
            Repeater {
                model: me.items.length
                Inside {
                    required property int index
                    part: me.items[index]
                    Layout.fillWidth: item?.wide ?? false
                    Layout.alignment: Qt.AlignVCenter
                }
            }
        }
    }
    Component {
        id: column
        ColumnLayout {
            spacing: me.node?.gap ?? 10
            Repeater {
                model: me.items.length
                Inside {
                    required property int index
                    part: me.items[index]
                    Layout.fillWidth: !["icon", "image", "button"].includes(item?.kind)
                }
            }
        }
    }
    Component {
        id: text
        Label {
            text: me.first
            color: me.ink
            wrapMode: Text.Wrap
            font.pixelSize: ({
                    small: Theme.small,
                    title: Theme.title,
                    big: 36
                })[me.node?.size] ?? Theme.text
            font.weight: me.node?.bold ? Font.DemiBold : Font.Normal
        }
    }
    Component {
        id: icon
        Symbol {
            name: me.first
            size: Math.max(8, Math.min(256, me.node?.size ?? 20))
        }
    }
    Component {
        id: image
        Image {
            readonly property string from: me.first
            source: /^https?:\/\//.test(from) ? from : from.startsWith("/") ? "file://" + from : "file://" + (Addons.found.find(a => a.id === me.type.slice(6).split("/")[0])?.dir ?? "") + "/" + from
            sourceSize: Qt.size(me.node?.wide ?? 200, me.node?.high ?? 0)
            asynchronous: true
            fillMode: Image.PreserveAspectFit
        }
    }
    Component {
        id: button
        Press {
            text: me.first
            icon: me.node?.icon ? Quickshell.iconPath(me.node.icon, true) : ""
            on: me.node?.main === true
            back: Theme.raised
            Accessible.name: me.node?.name ?? text
            onPressed: me.press(me.node?.press, null)
        }
    }
    Component {
        id: field
        Field {
            hint: me.first
            // What is being typed stays, also when the addon draws itself again.
            readonly property string given: me.node?.value ?? ""
            onGivenChanged: text = given
            Component.onCompleted: text = given
            onTyped: me.press(me.node?.change, text)
            onEntered: {
                me.press(me.node?.enter, text);
                if (me.node?.enter)
                    text = "";
            }
        }
    }
    Component {
        id: toggle
        Switch {
            implicitWidth: 220
            text: me.first
            on: me.node?.on === true
            onPressed: me.press(me.node?.change, !on)
        }
    }
    Component {
        id: slider
        Option {
            option: ({
                    name: me.first,
                    kind: "slider",
                    from: me.node?.from ?? 0,
                    to: me.node?.to ?? 100,
                    unit: me.node?.unit ?? ""
                })
            value: me.node?.value ?? 0
            onChanged: v => me.press(me.node?.change, v)
        }
    }
    Component {
        id: bar
        Rectangle {
            implicitWidth: me.node?.wide ?? 80
            implicitHeight: 6
            radius: 3
            color: Theme.sunken
            Rectangle {
                width: parent.width * Math.max(0, Math.min(1, Number(me.items[0] ?? 0)))
                height: 6
                radius: 3
                color: me.node?.color ? me.ink : Theme.main
            }
        }
    }
    Component {
        id: graph
        Item {
            id: all
            readonly property var points: me.items.map(Number)
            readonly property real most: me.node?.top ?? Math.max(1e-9, ...points)
            implicitWidth: me.node?.wide ?? 80
            implicitHeight: me.node?.high ?? 24
            Row {
                anchors.fill: parent
                Repeater {
                    model: all.points.length
                    Item {
                        id: one
                        required property int index
                        width: all.width / all.points.length
                        height: all.height
                        Rectangle {
                            anchors.bottom: parent.bottom
                            width: Math.max(1, parent.width - 1)
                            height: Math.max(1, parent.height * Math.max(0, Math.min(1, all.points[one.index] / all.most)))
                            color: me.node?.color ? me.ink : Theme.main
                        }
                    }
                }
            }
        }
    }
    Component {
        id: space
        Item {
            implicitWidth: 8
            implicitHeight: 8
        }
    }
    Component {
        id: line
        Rectangle {
            implicitWidth: 40
            implicitHeight: 1
            color: Theme.edge
        }
    }
}
