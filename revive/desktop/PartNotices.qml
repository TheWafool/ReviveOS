import QtQuick

Part {
    id: me
    readonly property int count: Notices.all.length

    label: "Notifications"
    width: count > 0 || bar.editing || opts.always ? 40 : 0
    visible: width > 0
    open: bar.panel === "calendar"
    onPressed: bar.toggle("calendar")
    Symbol {
        anchors.centerIn: parent
        name: Settings.opt.quiet ? "notifications-disabled" : "notifications"
    }
    Rectangle {
        visible: me.count > 0
        x: parent.width / 2 + 2
        y: parent.height / 2 - 14
        width: Math.max(16, number.implicitWidth + 8)
        height: 16
        radius: 8
        gradient: Glow {}
        Label {
            id: number
            anchors.centerIn: parent
            text: Math.min(99, me.count)
            font.pixelSize: 11
            font.weight: Font.Bold
            color: Theme.ink
        }
    }
}
