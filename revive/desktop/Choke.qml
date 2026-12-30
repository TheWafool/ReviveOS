import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

// Shows what the guard paused, above everything else.
Scope {
    id: me

    property var state: ({
            note: "",
            asking: false,
            paused: []
        })

    function tell(...words): void {
        Quickshell.execDetached(["revive", "choke", ...words]);
    }

    FileView {
        path: "/run/revive/choke.json"
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: me.state = JSON.parse(text())
    }
    LazyLoader {
        active: me.state.note !== "" || me.state.paused.length > 0

        PanelWindow {
            anchors {
                right: true
                bottom: true
            }
            margins {
                right: Theme.gap
                bottom: Theme.gap
            }
            implicitWidth: 440
            implicitHeight: box.implicitHeight + 32
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Overlay

            Rectangle {
                anchors.fill: parent
                radius: Theme.round
                color: Theme.panel
                border.color: Theme.edge

                Column {
                    id: box
                    x: 16
                    y: 16
                    width: parent.width - 32
                    spacing: 10

                    Label {
                        width: parent.width
                        text: me.state.note || "Paused"
                        font.pixelSize: Theme.title
                        font.weight: Font.DemiBold
                        wrapMode: Text.WordWrap
                    }
                    Repeater {
                        model: me.state.paused
                        Item {
                            id: row
                            required property var modelData
                            readonly property var entry: DesktopEntries.heuristicLookup(modelData.name)

                            width: box.width
                            height: 36
                            Label {
                                height: parent.height
                                width: parent.width - 230
                                text: row.entry?.name ?? row.modelData.name
                            }
                            Label {
                                height: parent.height
                                x: parent.width - 220
                                text: row.modelData.mb >= 1024 ? (row.modelData.mb / 1024).toFixed(1) + " GB" : row.modelData.mb + " MB"
                                color: Theme.mist
                            }
                            Row {
                                anchors.right: parent.right
                                spacing: 6
                                Press {
                                    text: "Close"
                                    back: Theme.raised
                                    onPressed: me.tell("end", row.modelData.id)
                                }
                                Press {
                                    text: "Go on"
                                    back: Theme.raised
                                    onPressed: me.tell("continue", row.modelData.id)
                                }
                            }
                        }
                    }
                    Row {
                        spacing: 8
                        Press {
                            visible: me.state.paused.length > 0
                            text: "Continue all"
                            on: true
                            onPressed: me.tell("continue-all")
                        }
                        Press {
                            visible: me.state.asking
                            text: "Close the greedy ones"
                            back: Theme.raised
                            onPressed: me.tell("end-greedy")
                        }
                        Press {
                            visible: me.state.paused.length === 0
                            text: "OK"
                            back: Theme.raised
                            onPressed: me.tell("ok")
                        }
                    }
                }
            }
        }
    }
}
