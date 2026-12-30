// The handbook. Its text is in docs/, a chapter for each file.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-help
import QtQuick
import Quickshell
import Quickshell.Io
import "rules/help.js" as Book

ShellRoot {
    App {
        id: win
        title: "Help"
        pages: [["start", "First steps", "go-home"], ["desktop", "The desktop", "video-display"], ["packages", "Software", "applications-all"], ["choke", "PC is stuck", "media-playback-pause"], ["repair", "Repair", "tools"], ["server", "Servers", "network-server"], ["addons", "Writing addons", "preferences-plugin"], ["inside", "How it works", "help-about"], ["develop", "Developing", "code-context"]]
        page: Quickshell.env("REVIVE_ARGS") || "start"
        onPageChanged: {
            search.text = "";
            view.contentY = 0;
        }

        property var texts: ({})
        readonly property var found: search.text.trim().length > 1 ? Book.find(pages.map(p => [p[0], texts[p[0]] ?? ""]), search.text) : []
        readonly property bool looking: search.text.trim().length > 1

        function show(hit: var): void {
            page = hit.page;
            search.text = "";
            Qt.callLater(() => view.contentY = Math.max(0, Math.min(view.contentHeight - view.height, (parts.itemAt(hit.at)?.y ?? 0) - 8)));
        }

        Instantiator {
            model: win.pages.map(p => p[0])
            FileView {
                required property string modelData
                path: Quickshell.shellPath("../docs/" + modelData + ".md")
                onLoaded: win.texts = Object.assign({}, win.texts, {
                    [modelData]: text()
                })
            }
        }

        Shortcut {
            sequence: "Ctrl+F"
            onActivated: search.grab()
        }

        Field {
            id: search
            x: 28
            y: 16
            width: parent.width - 56
            hint: "Search the handbook"
            onEntered: if (win.found.length > 0)
                win.show(win.found[0])
            onEscaped: text = ""
            Component.onCompleted: grab()
        }

        Flickable {
            id: view
            anchors.fill: parent
            anchors.topMargin: 66
            contentHeight: (win.looking ? hits.height : body.height) + 40
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            focus: true
            function by(way: real): void {
                contentY = Math.max(0, Math.min(contentHeight - height, contentY + way));
            }

            Column {
                id: hits
                visible: win.looking
                x: 20
                width: Math.min(720, view.width - 40)
                Label {
                    visible: win.found.length === 0
                    leftPadding: 8
                    text: "Nothing found. Try a shorter word."
                    color: Theme.mist
                }
                Repeater {
                    model: win.found
                    Rectangle {
                        id: hit
                        required property var modelData
                        width: hits.width
                        height: words.height + 16
                        radius: Theme.control
                        color: over.containsMouse || activeFocus ? Theme.hover : "transparent"
                        border.width: activeFocus ? 1 : 0
                        border.color: Theme.light
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.head
                        Keys.onReturnPressed: win.show(modelData)
                        Keys.onSpacePressed: win.show(modelData)
                        Column {
                            id: words
                            x: 8
                            y: 8
                            width: parent.width - 16
                            spacing: 2
                            Label {
                                width: parent.width
                                text: win.pages.find(p => p[0] === hit.modelData.page)[1] + (hit.modelData.head ? ": " + hit.modelData.head : "")
                                color: Theme.light
                                font.weight: Font.Medium
                            }
                            Label {
                                visible: hit.modelData.weight > 0
                                width: parent.width
                                text: hit.modelData.text
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                            }
                        }
                        MouseArea {
                            id: over
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: win.show(hit.modelData)
                        }
                    }
                }
            }

            Column {
                id: body
                visible: !win.looking
                x: 28
                width: Math.min(720, view.width - 56)
                spacing: 10
                Repeater {
                    id: parts
                    model: Book.blocks(win.texts[win.page] ?? "")
                    Loader {
                        id: part
                        required property var modelData
                        width: body.width
                        sourceComponent: ({
                                head: head,
                                code: code,
                                table: table,
                                item: item
                            })[modelData.kind] ?? words

                        Component {
                            id: head
                            Label {
                                text: Book.plain(part.modelData.text)
                                wrapMode: Text.Wrap
                                font.pixelSize: part.modelData.level === 1 ? 26 : part.modelData.level === 2 ? 19 : 16
                                font.weight: Font.DemiBold
                                topPadding: part.modelData.level === 1 ? 0 : 14
                            }
                        }
                        Component {
                            id: words
                            Label {
                                text: Book.rich(part.modelData.text)
                                textFormat: Text.StyledText
                                wrapMode: Text.Wrap
                                font.pixelSize: 15
                                lineHeight: 1.35
                            }
                        }
                        Component {
                            id: item
                            Item {
                                implicitHeight: line.height
                                Label {
                                    x: 6 + part.modelData.level * 20
                                    text: part.modelData.mark
                                    color: Theme.main
                                    font.pixelSize: 15
                                    lineHeight: 1.35
                                }
                                Label {
                                    id: line
                                    x: 28 + part.modelData.level * 20
                                    width: parent.width - x
                                    text: Book.rich(part.modelData.text)
                                    textFormat: Text.StyledText
                                    wrapMode: Text.Wrap
                                    font.pixelSize: 15
                                    lineHeight: 1.35
                                }
                            }
                        }
                        Component {
                            id: code
                            Rectangle {
                                implicitHeight: inner.height + 20
                                radius: Theme.control
                                color: "#0B181D"
                                border.width: 1
                                border.color: "#21404A"
                                TextEdit {
                                    id: inner
                                    x: 14
                                    y: 10
                                    width: parent.width - 28
                                    text: part.modelData.text
                                    readOnly: true
                                    selectByMouse: true
                                    wrapMode: TextEdit.Wrap
                                    color: Theme.white
                                    selectionColor: Theme.deep
                                    font.family: Theme.mono
                                    font.pixelSize: 13
                                }
                            }
                        }
                        Component {
                            id: table
                            Column {
                                id: rows
                                readonly property int count: part.modelData.rows[0].length
                                // The first column is as wide as its longest text needs, up to a limit.
                                readonly property real first: Math.min(body.width * .42, 24 + 8.2 * Math.max(...part.modelData.rows.map(r => Book.plain(r[0]).length)))
                                Repeater {
                                    model: part.modelData.rows
                                    Rectangle {
                                        id: row
                                        required property var modelData
                                        required property int index
                                        width: rows.width
                                        height: Math.max(...[...cells.children].map(c => c.implicitHeight)) + 14
                                        color: index === 0 ? "#1C4550" : index % 2 ? "#16303A" : "#122830"
                                        Row {
                                            id: cells
                                            y: 7
                                            Repeater {
                                                model: row.modelData
                                                Label {
                                                    required property string modelData
                                                    required property int index
                                                    leftPadding: 12
                                                    rightPadding: 8
                                                    width: index === 0 ? rows.first : (rows.width - rows.first) / (rows.count - 1)
                                                    text: Book.rich(modelData)
                                                    textFormat: Text.StyledText
                                                    wrapMode: Text.Wrap
                                                    verticalAlignment: Text.AlignTop
                                                    font.weight: row.index === 0 ? Font.DemiBold : Font.Normal
                                                    lineHeight: 1.2
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // How far down the page is.
        Rectangle {
            visible: view.contentHeight > view.height
            anchors.right: parent.right
            anchors.rightMargin: 3
            width: 5
            radius: 2
            color: "#50FFFFFF"
            height: Math.max(30, view.height * view.height / view.contentHeight)
            y: view.y + (view.height - height) * view.contentY / Math.max(1, view.contentHeight - view.height)
        }
        Shortcut {
            sequence: "PgDown"
            onActivated: view.by(view.height * .9)
        }
        Shortcut {
            sequence: "PgUp"
            onActivated: view.by(-view.height * .9)
        }
    }
}
