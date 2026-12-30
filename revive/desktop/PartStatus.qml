import QtQuick

Part {
    id: me
    label: "Quick settings"
    width: Math.max(40, row.width + 24)
    open: bar.panel === "quick"
    onPressed: bar.toggle("quick")
    onWheeled: s => System.setVolume(System.volume + s * 0.05)
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 12
        Symbol {
            visible: me.opts.net
            name: System.netIcon
        }
        Symbol {
            visible: me.opts.sound
            name: System.volumeIcon
        }
        Symbol {
            visible: me.opts.blue
            opacity: System.blue?.enabled ? 1 : 0.4
            name: "network-bluetooth"
        }
        Symbol {
            visible: System.battery !== null
            name: "battery-" + String(Math.round((System.battery?.percentage ?? 0) * 10) * 10).padStart(3, "0")
        }
        Label {
            visible: System.battery !== null && me.opts.percent
            text: Math.round((System.battery?.percentage ?? 0) * 100) + "%"
        }
    }
}
