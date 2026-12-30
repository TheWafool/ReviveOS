import QtQuick
import QtQuick.Layouts
import Quickshell

// The taskbar: a row of parts, in the order the user chose (Settings.bar).
PanelWindow {
    id: bar

    required property var modelData
    property string panel
    readonly property bool editing: panel === "edit"
    readonly property int gap: Settings.floating ? Theme.gap : 0
    signal toggle(string what)

    function show(item: Item, list: var): void {
        menu.show(item, list);
    }
    function barMenu(item: Item): void {
        show(item, [["Edit taskbar", () => bar.toggle("edit")]]);
    }

    screen: modelData
    anchors {
        bottom: true
        left: true
        right: true
    }
    implicitHeight: Settings.height + gap
    color: "transparent"

    Menu {
        id: menu
        parentWindow: bar
    }
    Rectangle {
        id: plate
        anchors.fill: parent
        anchors.leftMargin: bar.gap
        anchors.rightMargin: bar.gap
        anchors.bottomMargin: bar.gap
        radius: Settings.floating ? Theme.round : 0
        color: Theme.panel
        border.width: Settings.floating || bar.editing ? 1 : 0
        border.color: bar.editing ? Theme.main : Theme.edge

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.RightButton
            onClicked: bar.barMenu(plate)
        }
        RowLayout {
            id: row
            anchors.fill: parent
            anchors.leftMargin: 5
            anchors.rightMargin: 5
            spacing: 4

            Repeater {
                id: parts
                model: Settings.bar
                Loader {
                    id: slot
                    required property string modelData
                    Layout.fillWidth: modelData === "spacer"
                    Layout.alignment: Qt.AlignVCenter
                    Component.onCompleted: if (Settings.parts[modelData])
                        setSource("Part" + modelData.charAt(0).toUpperCase() + modelData.slice(1) + ".qml", {
                            bar: bar
                        })

                    Rectangle {
                        visible: bar.editing
                        z: 5
                        anchors.fill: parent
                        anchors.margins: 1
                        radius: Theme.control
                        color: "#301CB0C4"
                        border.color: Theme.main
                        Label {
                            anchors.centerIn: parent
                            visible: slot.modelData === "spacer"
                            text: "Empty space"
                            font.pixelSize: Theme.small
                            color: Theme.mist
                        }
                    }
                }
            }
        }
        // While editing, the parts can be dragged. This lies above them, because they are
        // made anew each time the order changes.
        MouseArea {
            property int held: -1

            function at(x: real): int {
                for (let i = 0; i < parts.count; i++) {
                    const p = parts.itemAt(i);
                    if (p && x >= p.x + row.x - 2 && x < p.x + row.x + p.width + 2)
                        return i;
                }
                return -1;
            }
            visible: bar.editing
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: held >= 0 ? Qt.ClosedHandCursor : Qt.OpenHandCursor
            onPressed: e => {
                held = at(e.x);
                if (e.button === Qt.RightButton && held >= 0) {
                    const i = held;
                    bar.show(parts.itemAt(i), [["Remove " + Settings.parts[Settings.bar[i]][0], () => Settings.remove(i)]]);
                    held = -1;
                }
            }
            onReleased: held = -1
            onPositionChanged: e => {
                if (held < 0)
                    return;
                const to = e.x < parts.itemAt(held).x + row.x ? held - 1 : e.x > parts.itemAt(held).x + row.x + parts.itemAt(held).width ? held + 1 : held;
                if (to === held || to < 0 || to >= parts.count)
                    return;
                const next = parts.itemAt(to), middle = next.x + row.x + next.width / 2;
                if (to < held ? e.x < middle : e.x > middle) {
                    Settings.move(held, to);
                    held = to;
                }
            }
        }
    }
}
