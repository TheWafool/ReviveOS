//@ pragma AppId revive-store
import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    App {
        id: win
        title: "Get apps"
        pages: [["find", "Find apps", "search"], ["mine", "Installed", "view-list-details"]]
        page: Quickshell.env("REVIVE_ARGS") || "find"

        property var shelf: []
        property var mine: []
        property var hits: null
        readonly property var names: new Set(mine.map(a => a.name))

        function change(name: string, title: string): void {
            const gone = names.has(name);
            work.start((gone ? "Removing " : "Installing ") + title, ["pkg", gone ? "remove" : "install", "-y", name]);
        }

        FileView {
            path: Quickshell.shellPath("shelf.json")
            onLoaded: win.shelf = JSON.parse(text())
        }
        Process {
            id: list
            command: ["pkg", "list", "--json"]
            running: true
            stdout: StdioCollector {
                onStreamFinished: win.mine = JSON.parse(text || "[]")
            }
        }
        Process {
            id: search
            property string words
            command: ["pkg", "search", "--json", words]
            stdout: StdioCollector {
                onStreamFinished: win.hits = JSON.parse(text || "[]")
            }
            // Typed further while it was searching.
            onExited: if (words !== field.text.trim() && field.text.trim() !== "")
                pause.restart()
        }
        Timer {
            id: pause
            interval: 250
            onTriggered: if (!search.running) {
                search.words = field.text.trim();
                search.running = true;
            }
        }

        Work {
            id: work
            z: 2
            anchors.bottom: parent.bottom
            anchors.margins: 12
            anchors.left: parent.left
            anchors.right: parent.right
            color: "#182328"
            onEnded: list.running = true
        }

        component Get: Press {
            property string app
            property string title
            readonly property bool have: win.names.has(app)
            enabled: !work.busy
            opacity: work.busy ? 0.45 : 1
            text: have ? "Remove" : "Install"
            on: !have
            back: Theme.raised
            onPressed: if (!work.busy)
                win.change(app, title)
        }

        Page {
            visible: win.page === "find"
            title: "Find apps"
            Field {
                id: field
                width: parent.width
                hint: "Search all packages"
                Component.onCompleted: grab()
                onTyped: {
                    if (text.trim() === "")
                        win.hits = null;
                    else
                        pause.restart();
                }
                onEscaped: {
                    text = "";
                    win.hits = null;
                }
            }
            Label {
                visible: win.hits !== null && win.hits.length === 0
                text: "Nothing found. Try the name in English."
                color: Theme.mist
            }
            Repeater {
                model: win.hits ?? []
                Line {
                    id: hit
                    required property var modelData
                    name: modelData.name + "  " + modelData.version
                    about: modelData.about + (modelData.closed ? " (closed source)" : "")
                    Get {
                        app: hit.modelData.name
                        title: hit.modelData.name
                    }
                }
            }
            Repeater {
                model: win.hits === null ? win.shelf : []
                Column {
                    id: group
                    required property var modelData
                    width: parent.width
                    spacing: 6
                    Label {
                        topPadding: 10
                        text: group.modelData.title
                        font.pixelSize: 17
                        font.weight: Font.DemiBold
                    }
                    Repeater {
                        model: group.modelData.apps
                        Line {
                            id: app
                            required property var modelData
                            icon: Quickshell.hasThemeIcon(modelData[3]) ? modelData[3] : "application-x-executable"
                            name: modelData[1]
                            about: modelData[2]
                            Get {
                                app: app.modelData[0]
                                title: app.modelData[1]
                            }
                        }
                    }
                }
            }
            Item {
                width: 1
                height: work.visible ? work.height : 0
            }
        }
        Page {
            visible: win.page === "mine"
            title: "Installed"
            Label {
                visible: win.mine.length === 0
                text: "Nothing yet besides the system itself."
                color: Theme.mist
            }
            Repeater {
                model: win.mine
                Line {
                    id: own
                    required property var modelData
                    name: modelData.name
                    about: modelData.version
                    Get {
                        visible: own.modelData.name !== "revive-desktop"
                        app: own.modelData.name
                        title: own.modelData.name
                    }
                }
            }
            Item {
                width: 1
                height: work.visible ? work.height : 0
            }
        }
    }
}
