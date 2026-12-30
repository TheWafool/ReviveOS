import QtQuick
import Quickshell

Part {
    label: "Clock"
    width: text.width + 20
    open: bar.panel === "calendar"
    onPressed: bar.toggle("calendar")
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }
    Column {
        id: text
        anchors.centerIn: parent
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: Qt.formatTime(clock.date, "h:mm AP")
            font.weight: Font.DemiBold
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: Settings.height >= 44
            text: Qt.formatDate(clock.date, "ddd, MMM d")
            font.pixelSize: Theme.small
            color: Theme.mist
        }
    }
}
