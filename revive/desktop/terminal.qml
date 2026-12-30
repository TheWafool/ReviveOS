// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-terminal
import QtQuick
import Quickshell

ShellRoot {
    App {
        id: win
        // The first tab runs what was asked for, all others the shell.
        readonly property var wish: (Quickshell.env("REVIVE_ARGS") ?? "").split("\n").filter(w => w)
        property int size: 15
        property int now: 0
        property int number: 1
        property int rung: -1
        title: views.itemAt(now)?.view.title || "Terminal"
        implicitWidth: 860
        implicitHeight: 540
        color: "#11191C"

        function add(): void {
            tabs.append({
                key: number
            });
            number++;
            now = tabs.count - 1;
        }
        function shut(i: int): void {
            if (tabs.count === 1)
                Qt.quit();
            else {
                tabs.remove(i);
                now = Math.max(0, Math.min(tabs.count - 1, now > i ? now - 1 : now));
            }
        }
        function go(what: string, i: int): void {
            if (what === "new")
                add();
            else if (what === "close")
                shut(i);
            else if (what === "window")
                Quickshell.execDetached(["revive", "desk", "open", "revive-terminal", "revive", "app", "terminal"]);
            else if (what === "next")
                now = (now + 1) % tabs.count;
            else if (what === "last")
                now = (now + tabs.count - 1) % tabs.count;
            else
                size = what === "larger" ? Math.min(40, size + 1) : what === "smaller" ? Math.max(8, size - 1) : 15;
        }

        ListModel {
            id: tabs
            ListElement {
                key: 0
            }
        }
        Rectangle {
            id: bar
            width: parent.width
            height: tabs.count > 1 ? 38 : 0
            visible: height > 0
            clip: true
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#17525F"
                }
                GradientStop {
                    position: 1
                    color: "#103B46"
                }
            }
            Row {
                x: 6
                y: 4
                spacing: 3
                Repeater {
                    model: tabs
                    Rectangle {
                        id: tab
                        required property int index
                        readonly property bool on: win.now === index
                        width: Math.min(200, (bar.width - 56) / tabs.count - 3)
                        height: 38
                        radius: 5
                        color: on ? "#11191C" : over.containsMouse ? Theme.hover : Theme.raised
                        Accessible.role: Accessible.PageTab
                        Accessible.name: name.text
                        Label {
                            id: name
                            x: 12
                            width: parent.width - 42
                            height: 34
                            text: views.count > tab.index ? views.itemAt(tab.index)?.view.title || "Terminal" : ""
                            font.weight: tab.on ? Font.DemiBold : Font.Medium
                        }
                        MouseArea {
                            id: over
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                            onClicked: e => e.button === Qt.MiddleButton ? win.shut(tab.index) : win.now = tab.index
                        }
                        Press {
                            anchors.right: parent.right
                            anchors.rightMargin: 4
                            y: 4
                            implicitWidth: 26
                            implicitHeight: 26
                            picture: 14
                            activeFocusOnTab: false
                            icon: Quickshell.iconPath("window-close")
                            Accessible.name: "Close tab"
                            onPressed: win.shut(tab.index)
                        }
                    }
                }
                Press {
                    implicitWidth: 32
                    implicitHeight: 30
                    picture: 16
                    activeFocusOnTab: false
                    icon: Quickshell.iconPath("list-add")
                    Accessible.name: "New tab"
                    onPressed: win.add()
                }
            }
        }
        Repeater {
            id: views
            model: tabs
            FocusScope {
                id: place
                required property int index
                required property int key
                property alias view: view
                anchors.fill: parent
                anchors.topMargin: bar.height
                visible: win.now === index
                onVisibleChanged: if (visible)
                    view.forceActiveFocus()
                TermView {
                    id: view
                    anchors.fill: parent
                    size: win.size
                    command: place.key === 0 ? win.wish : []
                    Component.onCompleted: forceActiveFocus()
                    onWish: k => win.go(k, place.index)
                    // A command that failed stays, so its message can be read.
                    onEnded: if (code === 0 || command.length === 0)
                        win.shut(place.index)
                    onRang: flash.restart()
                }
            }
        }
        Rectangle {
            id: light
            anchors.fill: parent
            color: Theme.light
            opacity: 0
            NumberAnimation on opacity {
                id: flash
                running: false
                from: 0.18
                to: 0
                duration: 180
            }
        }
    }
}
