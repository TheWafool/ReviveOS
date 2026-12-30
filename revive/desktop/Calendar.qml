import QtQuick
import Quickshell

Popup {
    id: me

    property date month: new Date()
    readonly property date first: new Date(month.getFullYear(), month.getMonth(), 1)

    right: true
    wide: 340
    high: 376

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
    Label {
        x: 24
        y: 16
        height: 40
        text: Qt.formatDate(me.month, "MMMM yyyy")
        font.pixelSize: Theme.title
        font.weight: Font.DemiBold
    }
    Row {
        y: 16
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
        x: 16
        y: 68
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
