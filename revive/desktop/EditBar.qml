import QtQuick
import Quickshell

// Shown above the taskbar while it is being changed.
Popup {
    id: me

    wide: 640
    high: body.height + 40
    middle: true

    Item {
        focus: true
        Keys.onEscapePressed: me.done()
    }
    Column {
        id: body
        x: 20
        y: 20
        width: parent.width - 40
        spacing: 14

        Item {
            width: parent.width
            height: 36
            Label {
                height: parent.height
                text: "Edit taskbar"
                font.pixelSize: Theme.title
                font.weight: Font.DemiBold
            }
            Press {
                anchors.right: parent.right
                text: "Done"
                on: true
                onPressed: me.done()
            }
        }
        Label {
            text: "Drag the parts on the bar. Right-click one to remove it."
            color: Theme.mist
        }
        Flow {
            width: parent.width
            spacing: 8
            Repeater {
                model: Object.keys(Settings.parts).filter(p => p === "spacer" || !Settings.bar.includes(p))
                Press {
                    required property string modelData
                    text: Settings.parts[modelData][0]
                    icon: Quickshell.iconPath("list-add")
                    back: Theme.raised
                    onPressed: Settings.add(modelData)
                }
            }
        }
        Column {
            width: parent.width
            Switch {
                width: parent.width
                text: "Float above the edge"
                on: Settings.floating
                onPressed: Settings.floating = !Settings.floating
            }
            Switch {
                width: parent.width
                text: "Show window names"
                on: Settings.titles
                onPressed: Settings.titles = !Settings.titles
            }
            Item {
                width: parent.width
                height: 44
                Label {
                    height: parent.height
                    text: "Size"
                }
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    Repeater {
                        model: [["Small", 40], ["Medium", 48], ["Large", 60]]
                        Press {
                            required property var modelData
                            text: modelData[0]
                            on: Settings.height === modelData[1]
                            back: Theme.raised
                            onPressed: Settings.height = modelData[1]
                        }
                    }
                }
            }
        }
        Press {
            text: "Put back the usual taskbar"
            back: Theme.raised
            onPressed: {
                Settings.bar = Settings.usual;
                Settings.floating = true;
                Settings.titles = false;
                Settings.height = 48;
            }
        }
    }
}
