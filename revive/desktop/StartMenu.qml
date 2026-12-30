import QtQuick
import Quickshell

Popup {
    id: menu

    wide: 760
    high: 580

    readonly property var groups: [["All apps", "", "view-app-grid-symbolic"], ["Internet", "Network", "globe"], ["Games", "Game", "input-gamepad"], ["Sound and video", "AudioVideo", "music-note-16th"], ["Graphics", "Graphics", "draw-brush"], ["Office", "Office", "document-edit"], ["Development", "Development", "code-context"], ["Tools", "Utility", "configure"], ["System", "System Settings", "computer"]]
    property int group: 0
    // Helper entries of a program that nobody starts by hand.
    readonly property var hidden: ["footclient", "foot-server"]
    readonly property var all: [...DesktopEntries.applications.values].filter(a => !a.noDisplay && !hidden.includes(a.id)).sort((a, b) => a.name.localeCompare(b.name))
    readonly property var used: groups.map((g, i) => i).filter(i => i === 0 || inGroup(i).length > 0)
    readonly property var shown: {
        const t = field.text.trim().toLowerCase();
        if (t === "")
            return inGroup(group);
        const at = a => a.name.toLowerCase().indexOf(t);
        const hit = all.filter(a => at(a) >= 0 || [a.genericName, a.comment, ...a.keywords].some(w => (w ?? "").toLowerCase().includes(t)));
        const rank = a => at(a) === 0 ? 0 : at(a) > 0 ? 1 : 2;
        return hit.sort((a, b) => rank(a) - rank(b));
    }

    function inGroup(i: int): var {
        const want = groups[i][1].split(" ");
        return i === 0 ? all : all.filter(a => a.categories.some(c => want.includes(c)));
    }
    function open(app: var): void {
        if (app)
            System.open(app);
        done();
    }

    function ask(item: Item, app: var): void {
        const on = Settings.pinned.includes(app.id);
        choices.show(item, [["Open", () => menu.open(app)], [on ? "Remove from taskbar" : "Keep on taskbar", () => Settings.pin(app.id, !on)]]);
    }

    Menu {
        id: choices
        parentWindow: menu
    }
    Rectangle {
        id: search
        x: 16
        y: 16
        width: parent.width - 32
        height: 44
        radius: Theme.control
        color: Theme.sunken
        border.width: 1
        border.color: field.activeFocus ? Theme.pulse : Theme.edge

        Symbol {
            x: 14
            anchors.verticalCenter: parent.verticalCenter
            name: "search"
        }
        TextInput {
            id: field
            anchors.fill: parent
            anchors.leftMargin: 46
            anchors.rightMargin: 12
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            focus: true
            color: Theme.white
            selectionColor: Theme.main
            selectedTextColor: Theme.ink
            font.family: Theme.font
            font.pixelSize: 16
            Accessible.name: "Search"
            onTextEdited: grid.currentIndex = 0
            onAccepted: menu.open(menu.shown[grid.currentIndex])
            Keys.onEscapePressed: text === "" ? menu.done() : text = ""
            Keys.onDownPressed: grid.moveCurrentIndexDown()
            Keys.onUpPressed: grid.moveCurrentIndexUp()
            Keys.onLeftPressed: grid.moveCurrentIndexLeft()
            Keys.onRightPressed: grid.moveCurrentIndexRight()
            Component.onCompleted: forceActiveFocus()

            Label {
                anchors.fill: parent
                visible: field.text === ""
                text: "Search"
                color: Theme.mist
                font.pixelSize: 16
            }
        }
    }
    Column {
        id: side
        x: 12
        anchors.top: search.bottom
        anchors.topMargin: 12
        width: 176

        Repeater {
            model: menu.used
            Rectangle {
                id: kind
                required property int modelData
                readonly property bool on: modelData === menu.group && field.text === ""

                width: side.width
                height: 40
                radius: Theme.control
                color: on ? Theme.raised : kindMouse.containsMouse ? Theme.hover : "transparent"
                Accessible.role: Accessible.Button
                Accessible.name: menu.groups[modelData][0]
                Symbol {
                    x: 12
                    anchors.verticalCenter: parent.verticalCenter
                    name: menu.groups[kind.modelData][2]
                }
                Label {
                    x: 42
                    height: parent.height
                    width: parent.width - 50
                    text: menu.groups[kind.modelData][0]
                    color: kind.on ? Theme.white : Theme.mist
                    font.weight: kind.on ? Font.DemiBold : Font.Normal
                }
                MouseArea {
                    id: kindMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        field.text = "";
                        menu.group = kind.modelData;
                        grid.currentIndex = 0;
                    }
                }
            }
        }
    }
    GridView {
        id: grid
        anchors.left: side.right
        anchors.leftMargin: 12
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.top: search.bottom
        anchors.topMargin: 12
        anchors.bottom: foot.top
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cellWidth: Math.floor(width / 5)
        cellHeight: 108
        model: menu.shown
        highlightMoveDuration: 0

        delegate: Item {
            id: tile
            required property var modelData
            required property int index

            width: grid.cellWidth
            height: grid.cellHeight
            Rectangle {
                anchors.fill: parent
                anchors.margins: 3
                radius: Theme.control
                color: tile.GridView.isCurrentItem ? Theme.hover : "transparent"
            }
            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 14
                width: 48
                height: 48
                source: Quickshell.iconPath(tile.modelData.icon, "application-x-executable")
                sourceSize: Qt.size(48, 48)
            }
            Label {
                x: 8
                y: 68
                width: parent.width - 16
                height: 34
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignTop
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                lineHeight: 0.95
                font.pixelSize: Theme.small
                text: System.title(tile.modelData)
            }
            Rectangle {
                visible: Settings.pinned.includes(tile.modelData.id)
                x: parent.width / 2 + 20
                y: 10
                width: 8
                height: 8
                radius: 4
                color: Theme.main
            }
            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPositionChanged: grid.currentIndex = tile.index
                onClicked: e => {
                    if (e.button === Qt.RightButton)
                        menu.ask(tile, tile.modelData);
                    else
                        menu.open(tile.modelData);
                }
            }
        }
        Label {
            visible: grid.count === 0
            x: 12
            y: 12
            text: field.text === "" ? "No apps here yet" : "Nothing found"
            color: Theme.mist
        }
    }
    Rectangle {
        id: foot
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 60
        color: "#30000000"
        bottomLeftRadius: Theme.round
        bottomRightRadius: Theme.round

        Rectangle {
            id: face
            x: 18
            anchors.verticalCenter: parent.verticalCenter
            width: 34
            height: 34
            radius: 17
            gradient: Glow {}
            Label {
                anchors.centerIn: parent
                color: Theme.ink
                text: (Quickshell.env("USER") ?? "?").charAt(0).toUpperCase()
                font.weight: Font.DemiBold
            }
        }
        Label {
            anchors.left: face.right
            anchors.leftMargin: 12
            height: parent.height
            text: Quickshell.env("USER") ?? ""
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            Round {
                name: "system-log-out"
                label: "Log out"
                onPressed: Quickshell.execDetached(["labwc", "--exit"])
            }
            Round {
                name: "system-reboot"
                label: "Restart"
                onPressed: Quickshell.execDetached(["systemctl", "reboot"])
            }
            Round {
                name: "system-shutdown"
                label: "Shut down"
                onPressed: Quickshell.execDetached(["systemctl", "poweroff"])
            }
        }
    }
}
