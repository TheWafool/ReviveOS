import QtQuick
import Quickshell

// Two columns: on the left apps and the search, on the right places and power.
Popup {
    id: menu

    wide: 520
    high: 600

    readonly property var kinds: [["Internet", "Network", "applications-internet"], ["Games", "Game", "applications-games"], ["Sound and video", "AudioVideo", "applications-multimedia"], ["Graphics", "Graphics", "applications-graphics"], ["Office", "Office", "applications-office"], ["Development", "Development", "applications-development"], ["Tools", "Utility", "applications-utilities"], ["System", "System Settings", "applications-system"]]
    property bool everything: false
    property string opened
    readonly property string words: field.text.trim().toLowerCase()
    onWordsChanged: Addons.search(words)

    // The rows of the list: an app, a folder of apps, or a line.
    readonly property var rows: {
        const app = (a, inside) => ({
                    id: a.id + (inside ? "/" : ""),
                    app: a,
                    inside: inside
                });
        if (words !== "") {
            const at = a => System.title(a).toLowerCase().indexOf(words);
            const rank = a => at(a) === 0 ? 0 : at(a) > 0 ? 1 : 2;
            return System.apps.filter(a => at(a) >= 0 || [a.name, a.genericName, a.comment, ...a.keywords].some(w => (w ?? "").toLowerCase().includes(words))).sort((a, b) => rank(a) - rank(b)).map(a => app(a, false)).concat(Addons.results.map((r, i) => ({
                        id: "addon" + i + r.title,
                        hit: r
                    })));
        }
        if (!everything) {
            const kept = Settings.pinned.map(id => System.apps.find(a => a.id === id)).filter(a => a);
            const often = System.apps.filter(a => !kept.includes(a)).sort((a, b) => (Settings.used[b.id] ?? 0) - (Settings.used[a.id] ?? 0)).slice(0, Math.max(0, 9 - kept.length));
            return [...kept.map(a => app(a, false)), {
                    id: "line"
                }, ...often.map(a => app(a, false))];
        }
        const out = [], used = new Set();
        for (const k of kinds) {
            const inside = System.apps.filter(a => !used.has(a) && a.categories.some(c => k[1].split(" ").includes(c)));
            if (inside.length === 0)
                continue;
            inside.forEach(a => used.add(a));
            out.push({
                id: k[0],
                folder: k,
                count: inside.length
            });
            if (opened === k[0])
                out.push(...inside.map(a => app(a, true)));
        }
        return [...out, ...System.apps.filter(a => !used.has(a)).map(a => app(a, false))];
    }

    function start(app: var): void {
        System.open(app);
        done("");
    }
    function run(...command): void {
        Quickshell.execDetached(command);
        done("");
    }
    function press(row: var): void {
        if (row?.app)
            start(row.app);
        else if (row?.hit) {
            Addons.send(row.hit.addon, {
                press: row.hit.press
            });
            done("");
        }
        else if (row?.folder)
            opened = opened === row.id ? "" : row.id;
    }
    function step(by: int): void {
        let i = list.currentIndex + by;
        if (rows[i]?.id === "line")
            i += by;
        if (i >= 0 && i < rows.length)
            list.currentIndex = i;
    }
    function ask(item: Item, app: var): void {
        const on = Settings.pinned.includes(app.id);
        choices.show(item, [["Open", () => menu.start(app)], ["Put on the desktop", () => menu.run("revive", "desk", "keep", app.id)], [on ? "Remove from taskbar" : "Keep on taskbar", () => Settings.pin(app.id, !on)]]);
    }

    Menu {
        id: choices
    }

    // Left: a dark sheet inside the glass.
    Rectangle {
        id: sheet
        x: 8
        y: 8
        width: 306
        height: parent.height - 16
        radius: 5
        color: Theme.paper
        border.color: "#D0021217"

        ListView {
            id: list
            x: 5
            y: 6
            width: parent.width - 10
            height: parent.height - 104
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 0
            model: menu.rows

            delegate: Item {
                id: row
                required property var modelData
                required property int index
                readonly property bool line: modelData.id === "line"
                readonly property bool on: ListView.isCurrentItem && !line
                readonly property bool small: menu.everything && menu.words === ""

                width: list.width
                height: line ? 11 : small ? 32 : 46

                Rectangle {
                    visible: row.line
                    x: 12
                    y: 5
                    width: parent.width - 24
                    height: 1
                    color: Theme.edge
                }
                Rectangle {
                    visible: row.on
                    anchors.fill: parent
                    anchors.bottomMargin: 1
                    radius: 4
                    border.color: "#7FE3EE"
                    gradient: Gradient {
                        GradientStop {
                            position: 0
                            color: "#304FD8E6"
                        }
                        GradientStop {
                            position: 1
                            color: "#804FD8E6"
                        }
                    }
                }
                Image {
                    visible: !row.line
                    x: row.modelData.inside ? 26 : 9
                    anchors.verticalCenter: parent.verticalCenter
                    width: row.small ? 22 : 34
                    height: width
                    source: row.line ? "" : row.modelData.hit ? Quickshell.iconPath(row.modelData.hit.icon || "package-x-generic", "package-x-generic") : row.modelData.folder ? Quickshell.iconPath(menu.kinds.find(k => k[0] === row.modelData.id)[2], "folder") : Quickshell.iconPath(row.modelData.app.icon, "application-x-executable")
                    sourceSize: Qt.size(width, height)
                }
                Label {
                    visible: !row.line
                    x: (row.modelData.inside ? 26 : 9) + (row.small ? 32 : 46)
                    width: parent.width - x - 30
                    height: parent.height
                    text: row.modelData.hit ? row.modelData.hit.title : row.modelData.folder ? row.modelData.id : row.modelData.app ? System.title(row.modelData.app) : ""
                }
                Label {
                    visible: row.modelData.folder !== undefined
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    height: parent.height
                    text: row.modelData.count ?? ""
                    font.pixelSize: Theme.small
                    color: Theme.mist
                }
                MouseArea {
                    enabled: !row.line
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    onPositionChanged: list.currentIndex = row.index
                    onClicked: e => {
                        if (e.button === Qt.LeftButton)
                            menu.press(row.modelData);
                        else if (row.modelData.app)
                            menu.ask(row, row.modelData.app);
                    }
                }
            }
            Label {
                visible: list.count === 0
                x: 12
                y: 10
                text: "Nothing found"
                color: Theme.mist
            }
        }
        Rectangle {
            x: 12
            y: parent.height - 97
            width: parent.width - 24
            height: 1
            color: Theme.edge
        }
        Rectangle {
            x: 5
            y: parent.height - 92
            width: parent.width - 10
            height: 36
            radius: 4
            color: more.containsMouse ? Theme.hover : "transparent"
            Symbol {
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                size: 16
                name: menu.everything ? "go-previous" : "go-next"
            }
            Label {
                x: 40
                height: parent.height
                text: menu.everything ? "Back" : "All apps"
                font.weight: Font.DemiBold
            }
            MouseArea {
                id: more
                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    field.text = "";
                    menu.everything = !menu.everything;
                    list.currentIndex = 0;
                }
            }
        }
        Rectangle {
            x: 10
            y: parent.height - 46
            width: parent.width - 20
            height: 34
            radius: 4
            color: "#F4FBFC"
            border.color: field.activeFocus ? "#5ADDEA" : "#021217"
            TextInput {
                id: field
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 34
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                focus: true
                color: "#10262C"
                selectionColor: Theme.main
                font.family: Theme.font
                font.pixelSize: Theme.text
                Accessible.name: "Search apps"
                onTextChanged: list.currentIndex = 0
                onAccepted: menu.press(menu.rows[list.currentIndex])
                Keys.onEscapePressed: text === "" ? menu.done("") : text = ""
                Keys.onDownPressed: menu.step(1)
                Keys.onUpPressed: menu.step(-1)
                Component.onCompleted: forceActiveFocus()
                Label {
                    anchors.fill: parent
                    visible: field.text === ""
                    text: "Search apps"
                    color: "#55707A"
                    font.italic: true
                }
            }
            Image {
                anchors.right: parent.right
                anchors.rightMargin: 9
                anchors.verticalCenter: parent.verticalCenter
                source: "search.svg"
                width: 16
                height: 16
                sourceSize: Qt.size(32, 32)
            }
        }
    }

    // The user's picture stands out of the top edge.
    Glass {
        id: face
        x: 380
        y: -34
        width: 74
        height: 74
        radius: 7
        cover: 0.15
        shine: 34
        Image {
            anchors.fill: parent
            anchors.margins: 6
            source: "face.svg"
            sourceSize: Qt.size(124, 124)
        }
    }
    Column {
        x: 322
        y: 52
        width: 190
        Repeater {
            model: [[Quickshell.env("USER") ?? "", "", true], ["Documents", "Documents", false], ["Pictures", "Pictures", false], ["Music", "Music", false], ["Downloads", "Downloads", false]].filter(() => System.files)
            Place {
                required property var modelData
                width: 190
                text: modelData[0]
                bold: modelData[2]
                onPressed: menu.run("xdg-open", Quickshell.env("HOME") + "/" + modelData[1])
            }
        }
        Item {
            visible: System.files
            width: 1
            height: 12
        }
        Place {
            width: 190
            text: "Control Center"
            onPressed: {
                System.run("revive-control", "revive", "app", "control");
                menu.done("");
            }
        }
        Place {
            width: 190
            text: "Get apps"
            onPressed: {
                System.run("revive-store", "revive", "app", "store");
                menu.done("");
            }
        }
        Place {
            width: 190
            text: "Edit taskbar"
            onPressed: menu.done("edit")
        }
        Place {
            width: 190
            text: "Pause everything"
            onPressed: menu.run("revive", "choke", "pause-all")
        }
        Place {
            width: 190
            text: "Repair"
            onPressed: menu.run("revive", "desk", "open", "revive-terminal", "revive", "app", "terminal", "sudo", "-p", "Your password: ", "revive")
        }
    }
    Row {
        x: 330
        y: parent.height - 46
        Press {
            implicitWidth: 118
            implicitHeight: 32
            glass: true
            text: "Shut down"
            onPressed: menu.run("systemctl", "poweroff")
        }
        Press {
            id: other
            implicitWidth: 34
            implicitHeight: 32
            glass: true
            icon: Quickshell.iconPath("go-next")
            picture: 14
            Accessible.name: "Restart or log out"
            onPressed: choices.show(other, [["Lock", () => menu.run("revive", "desk", "lock")], ["Sleep", () => menu.run("sh", "-c", "revive desk lock; sleep 1; systemctl suspend")], ["Restart", () => menu.run("systemctl", "reboot")], ["Log out", () => menu.run("labwc", "--exit")]])
        }
    }
}
