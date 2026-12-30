import QtQuick
import Quickshell

Popup {
    id: me

    property date month: new Date()
    readonly property date first: new Date(month.getFullYear(), month.getMonth(), 1)

    right: true
    wide: 380
    high: 376 + news.height
    readonly property int down: news.height

    function turn(by: int): void {
        month = new Date(month.getFullYear(), month.getMonth() + by, 1);
    }

    SystemClock {
        id: clock
        precision: SystemClock.Hours
    }
    Item {
        focus: true
        Keys.onEscapePressed: me.done("")
        Keys.onLeftPressed: me.turn(-1)
        Keys.onRightPressed: me.turn(1)
    }
    // Messages that were not dealt with yet.
    Item {
        id: news
        width: parent.width
        height: 52 + (Notices.all.length > 0 ? list.height + 10 : 0)
        Label {
            x: 24
            y: 8
            height: 40
            text: Notices.all.length > 0 ? "Notifications" : "No notifications"
            color: Notices.all.length > 0 ? Theme.white : Theme.mist
            font.weight: Font.DemiBold
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 14
            y: 10
            spacing: 4
            Press {
                visible: Notices.all.length > 0
                text: "Clear"
                onPressed: Notices.clear()
            }
            Round {
                size: 36
                name: Settings.opt.quiet ? "notifications-disabled" : "notifications"
                label: Settings.opt.quiet ? "Show new messages again" : "Do not show new messages"
                onPressed: Settings.put("quiet", !Settings.opt.quiet)
            }
        }
        ListView {
            id: list
            x: 12
            y: 50
            width: parent.width - 24
            height: Math.min(contentHeight, Math.max(80, me.height - 480), 300)
            clip: true
            spacing: 6
            boundsBehavior: Flickable.StopAtBounds
            model: ScriptModel {
                values: Notices.all
            }
            delegate: Rectangle {
                id: row
                required property var modelData
                width: list.width
                height: notice.implicitHeight
                radius: Theme.control
                color: Theme.raised
                Notice {
                    id: notice
                    anchors.fill: parent
                    notice: row.modelData
                }
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            x: 16
            width: parent.width - 32
            height: 1
            color: Theme.edge
        }
    }
    Label {
        x: 24
        y: 16 + me.down
        height: 40
        text: Qt.formatDate(me.month, "MMMM yyyy")
        font.pixelSize: Theme.title
        font.weight: Font.DemiBold
    }
    Row {
        y: 16 + me.down
        anchors.right: parent.right
        anchors.rightMargin: 14
        Round {
            name: "go-previous"
            label: "Month before"
            onPressed: me.turn(-1)
        }
        Round {
            name: "go-next"
            label: "Next month"
            onPressed: me.turn(1)
        }
    }
    Grid {
        x: 36
        y: 68 + me.down
        columns: 7
        Repeater {
            model: ["S", "M", "T", "W", "T", "F", "S"]
            Label {
                required property string modelData
                width: 44
                height: 32
                horizontalAlignment: Text.AlignHCenter
                text: modelData
                font.pixelSize: Theme.small
                color: Theme.mist
            }
        }
        Repeater {
            model: 42
            Rectangle {
                required property int index
                readonly property date day: new Date(me.first.getFullYear(), me.first.getMonth(), 1 - me.first.getDay() + index)
                readonly property bool today: day.toDateString() === clock.date.toDateString()

                width: 44
                height: 42
                color: "transparent"
                Rectangle {
                    anchors.centerIn: parent
                    width: 36
                    height: 36
                    radius: 18
                    color: parent.today ? Theme.main : "transparent"
                }
                Label {
                    anchors.centerIn: parent
                    text: parent.day.getDate()
                    color: parent.today ? Theme.ink : parent.day.getMonth() === me.month.getMonth() ? Theme.white : Theme.pulse
                    font.weight: parent.today ? Font.DemiBold : Font.Normal
                }
            }
        }
    }
}
