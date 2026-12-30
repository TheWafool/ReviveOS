import QtQuick
import Quickshell
import Quickshell.Wayland

// Search, groups on the left, apps on the right. A click beside it closes it.
PanelWindow {
    id: menu

    signal done

    readonly property var groups: [["All apps", ""], ["Internet", "Network"], ["Games", "Game"], ["Sound and video", "AudioVideo"], ["Graphics", "Graphics"], ["Office", "Office"], ["Development", "Development"], ["Tools", "Utility"], ["System", "System Settings"]]
    property int group: 0
    readonly property var all: [...DesktopEntries.applications.values].filter(a => !a.noDisplay).sort((a, b) => a.name.localeCompare(b.name))
    readonly property var shown: {
        const t = field.text.trim().toLowerCase();
        if (t !== "") {
            const at = a => a.name.toLowerCase().indexOf(t);
            const hit = all.filter(a => at(a) >= 0 || [a.genericName, a.comment, ...a.keywords].some(w => (w ?? "").toLowerCase().includes(t)));
            const rank = a => at(a) === 0 ? 0 : at(a) > 0 ? 1 : 2;
            return hit.sort((a, b) => rank(a) - rank(b));
        }
        const want = groups[group][1].split(" ");
        return group === 0 ? all : all.filter(a => a.categories.some(c => want.includes(c)));
    }

    function open(app: var): void {
        if (!app)
            return;
        // A slice of its own for every app, so a greedy one can be held back alone.
        const words = app.runInTerminal ? ["foot", ...app.command] : app.command;
        Quickshell.execDetached({
            command: ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=app.slice", "--", ...words],
            workingDirectory: app.workingDirectory || Quickshell.env("HOME")
        });
        done();
    }

    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    color: "transparent"
    exclusionMode: ExclusionMode.Normal
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

    MouseArea {
        anchors.fill: parent
        onClicked: menu.done()
    }
    Rectangle {
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        width: Math.min(640, parent.width)
        height: Math.min(600, parent.height)
        topRightRadius: Theme.round
        color: Theme.ink

        MouseArea {
            anchors.fill: parent
        }
        Rectangle {
            id: side
            width: 190
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            color: Theme.well

            Column {
                y: 16
                width: parent.width
                Repeater {
                    model: menu.groups
                    Press {
                        required property var modelData
                        required property int index
                        width: parent.width
                        height: 38
                        radius: 0
                        on: index === menu.group && field.text === ""
                        back: Theme.well
                        color: on ? Theme.main : back
                        Label {
                            x: 18
                            height: parent.height
                            text: parent.modelData[0]
                            color: parent.ink
                        }
                        onPressed: {
                            field.text = "";
                            menu.group = index;
                        }
                    }
                }
            }
            Column {
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 12
                width: parent.width
                Repeater {
                    model: [["Log out", ["labwc", "--exit"]], ["Restart", ["systemctl", "reboot"]], ["Shut down", ["systemctl", "poweroff"]]]
                    Press {
                        required property var modelData
                        width: parent.width
                        height: 34
                        radius: 0
                        back: Theme.well
                        Label {
                            x: 18
                            height: parent.height
                            text: parent.modelData[0]
                            color: Theme.mist
                        }
                        onPressed: Quickshell.execDetached(modelData[1])
                    }
                }
            }
        }
        Rectangle {
            id: search
            anchors.left: side.right
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 16
            height: 40
            radius: Theme.control
            color: Theme.well

            TextInput {
                id: field
                anchors.fill: parent
                anchors.margins: 12
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                focus: true
                color: Theme.white
                selectionColor: Theme.main
                font.family: Theme.font
                font.pixelSize: Theme.text
                Accessible.name: "Search"
                onTextEdited: list.currentIndex = 0
                onAccepted: menu.open(menu.shown[list.currentIndex])
                Keys.onEscapePressed: menu.done()
                Keys.onDownPressed: list.incrementCurrentIndex()
                Keys.onUpPressed: list.decrementCurrentIndex()
                Component.onCompleted: forceActiveFocus()

                Label {
                    anchors.fill: parent
                    visible: field.text === ""
                    text: "Search apps"
                    color: Theme.mist
                }
            }
        }
        ListView {
            id: list
            anchors.left: side.right
            anchors.right: parent.right
            anchors.top: search.bottom
            anchors.bottom: parent.bottom
            anchors.margins: 16
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            highlightMoveDuration: 0
            model: menu.shown

            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool on: ListView.isCurrentItem

                width: list.width
                height: 44
                radius: Theme.control
                color: on ? Theme.main : "transparent"

                Image {
                    x: 10
                    anchors.verticalCenter: parent.verticalCenter
                    source: Quickshell.iconPath(row.modelData.icon, "application-x-executable")
                    sourceSize: Qt.size(28, 28)
                }
                Label {
                    x: 50
                    width: parent.width - 60
                    height: parent.height
                    text: row.modelData.name
                    color: row.on ? Theme.ink : Theme.white
                }
                MouseArea {
                    anchors.fill: parent
                    hoverEnabled: true
                    onPositionChanged: list.currentIndex = row.index
                    onClicked: menu.open(row.modelData)
                }
            }
            Label {
                visible: list.count === 0
                text: "Nothing found"
                color: Theme.mist
            }
        }
    }
}
