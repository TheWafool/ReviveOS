import QtQuick
import Quickshell

Item {
    property var gadget
    implicitWidth: 230
    implicitHeight: 112
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }
    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 10
        text: Qt.formatTime(clock.date, "h:mm AP")
        font.pixelSize: 44
        font.weight: Font.DemiBold
    }
    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 72
        text: Qt.formatDate(clock.date, "dddd, MMMM d")
        color: Theme.mist
    }
}
