import QtQuick
import Quickshell

Item {
    id: me
    property var gadget
    readonly property date now: clock.date
    readonly property int shift: new Date(now.getFullYear(), now.getMonth(), 1).getDay()
    implicitWidth: 236
    implicitHeight: 232
    SystemClock {
        id: clock
        precision: SystemClock.Hours
    }
    Label {
        x: 16
        y: 8
        height: 26
        text: Qt.formatDate(me.now, "MMMM yyyy")
        font.weight: Font.DemiBold
    }
    Grid {
        x: 13
        y: 40
        columns: 7
        Repeater {
            model: 42
            Rectangle {
                required property int index
                readonly property date day: new Date(me.now.getFullYear(), me.now.getMonth(), 1 - me.shift + index)
                readonly property bool today: day.toDateString() === me.now.toDateString()
                width: 30
                height: 30
                radius: 15
                color: today ? Theme.main : "transparent"
                Label {
                    anchors.centerIn: parent
                    visible: parent.day.getMonth() === me.now.getMonth()
                    text: parent.day.getDate()
                    font.pixelSize: Theme.small
                    color: parent.today ? Theme.ink : Theme.white
                }
            }
        }
    }
}
