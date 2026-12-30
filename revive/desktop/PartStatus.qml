import QtQuick

Part {
    label: "Quick settings"
    width: row.width + 24
    open: bar.panel === "quick"
    onPressed: bar.toggle("quick")
    onWheeled: s => System.setVolume(System.volume + s * 0.05)
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 12
        Symbol {
            name: System.netIcon
        }
        Symbol {
            name: System.volumeIcon
        }
        Label {
            visible: System.battery !== null
            text: Math.round((System.battery?.percentage ?? 0) * 100) + "%"
        }
    }
}
