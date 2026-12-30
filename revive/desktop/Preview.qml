import QtQuick
import Quickshell
import Quickshell.Io

// Small pictures of an app's windows, above its place on the taskbar. `grim` takes them, because
// Quickshell's own live pictures need the graphics driver.
PopupWindow {
    id: me

    property var windows: []
    property bool onTask: false
    readonly property bool below: Settings.look.place === "top"

    function show(item: Item, list: var): void {
        hide.stop();
        onTask = true;
        windows = list;
        anchor.item = item;
        visible = true;
    }
    function leave(): void {
        onTask = false;
        hide.restart();
    }

    anchor.edges: below ? Edges.Bottom : Edges.Top
    anchor.gravity: below ? Edges.Bottom : Edges.Top
    anchor.margins.top: below ? 0 : -6
    anchor.margins.bottom: below ? -6 : 0
    implicitWidth: Math.max(1, row.width + 16)
    implicitHeight: row.height + 16
    color: "transparent"

    Timer {
        id: hide
        interval: 260
        onTriggered: if (!me.onTask && !hover.hovered)
            me.visible = false
    }
    Item {
        anchors.fill: parent
        HoverHandler {
            id: hover
            onHoveredChanged: if (!hovered)
                hide.restart()
        }
        Glass {
            anchors.fill: parent
            shadow: false
            cover: 0.85
        }
        Row {
            id: row
            x: 8
            y: 8
            spacing: 6
            Repeater {
                model: ScriptModel {
                    values: me.windows.slice(0, 5)
                }
                Rectangle {
                    id: card
                    required property var modelData
                    required property int index
                    width: 216
                    height: 164
                    radius: Theme.control
                    color: mouse.containsMouse || close.hovered ? Theme.hover : "transparent"
                    MouseArea {
                        id: mouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            card.modelData.activate();
                            me.visible = false;
                        }
                    }
                    Label {
                        x: 10
                        y: 4
                        width: parent.width - 46
                        height: 26
                        text: card.modelData?.title ?? ""
                        font.pixelSize: Theme.small
                    }
                    Rectangle {
                        x: 8
                        y: 32
                        width: 200
                        height: 124
                        radius: 3
                        color: Theme.sunken
                        clip: true
                        Image {
                            id: picture
                            property int shots: 0
                            // Two files in turn, so that a half-written one is never shown.
                            readonly property string file: Quickshell.env("XDG_RUNTIME_DIR") + "/revive-window-" + card.index + "-"
                            anchors.fill: parent
                            fillMode: Image.PreserveAspectFit
                            mipmap: true
                            cache: false
                        }
                        Process {
                            id: shot
                            running: me.visible
                            // Windows with the same name are told apart by their order.
                            command: ["revive", "window-picture", card.modelData?.appId ?? "", card.modelData?.title ?? "", String(me.windows.slice(0, card.index).filter(w => w.title === card.modelData?.title && w.appId === card.modelData?.appId).length), picture.file + picture.shots % 2 + ".png"]
                            onExited: code => {
                                if (code !== 0)
                                    return;
                                // Empty first, or the same name would not be read again.
                                picture.source = "";
                                picture.source = "file://" + picture.file + picture.shots % 2 + ".png";
                                picture.shots++;
                            }
                        }
                        Timer {
                            running: me.visible
                            repeat: true
                            interval: 1000
                            onTriggered: shot.running = true
                        }
                        Label {
                            visible: picture.status !== Image.Ready
                            anchors.centerIn: parent
                            text: card.modelData?.minimized ? "Minimized" : ""
                            color: Theme.mist
                        }
                    }
                    Round {
                        id: close
                        anchors.right: parent.right
                        anchors.rightMargin: 3
                        y: 3
                        size: 26
                        picture: 12
                        name: "window-close"
                        label: "Close"
                        onPressed: {
                            me.visible = false;
                            card.modelData.close();
                        }
                    }
                }
            }
        }
    }
}
