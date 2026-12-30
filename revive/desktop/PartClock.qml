import QtQuick
import Quickshell

Part {
    id: me
    label: "Clock"
    width: text.width + 20
    open: bar.panel === "calendar"
    onPressed: bar.toggle("calendar")
    SystemClock {
        id: clock
        precision: me.opts.seconds ? SystemClock.Seconds : SystemClock.Minutes
    }
    Grid {
        id: text
        anchors.centerIn: parent
        columns: me.opts.date === "beside" ? 2 : 1
        layoutDirection: Qt.RightToLeft
        columnSpacing: 10
        horizontalItemAlignment: Grid.AlignHCenter
        verticalItemAlignment: Grid.AlignVCenter
        Label {
            text: Qt.formatTime(clock.date, (me.opts.hours === "24" ? "HH:mm" : "h:mm") + (me.opts.seconds ? ":ss" : "") + (me.opts.hours === "24" ? "" : " AP"))
            font.weight: Font.DemiBold
        }
        Label {
            visible: me.opts.date === "beside" || me.opts.date === "below" && Settings.height >= 42
            text: Qt.formatDate(clock.date, me.opts.format)
            font.pixelSize: Theme.small
            color: Theme.mist
        }
    }
}
