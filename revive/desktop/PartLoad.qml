import QtQuick
import Quickshell.Io

Part {
    id: me
    property real busy: 0
    property real full: 0
    property var last: [0, 0]

    label: "Processor " + Math.round(busy * 100) + "%, memory " + Math.round(full * 100) + "%"
    width: 96
    Timer {
        interval: 2000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            stat.reload();
            mem.reload();
        }
    }
    FileView {
        id: stat
        path: "/proc/stat"
        onLoaded: {
            const n = text().split("\n")[0].trim().split(/\s+/).slice(1, 9).map(Number);
            const all = n.reduce((a, b) => a + b, 0), idle = n[3] + n[4];
            if (me.last[0] > 0 && all > me.last[0])
                me.busy = 1 - (idle - me.last[1]) / (all - me.last[0]);
            me.last = [all, idle];
        }
    }
    FileView {
        id: mem
        path: "/proc/meminfo"
        onLoaded: {
            const get = k => Number(text().match(new RegExp(k + ":\\s+(\\d+)"))[1]);
            me.full = 1 - get("MemAvailable") / get("MemTotal");
        }
    }
    Column {
        anchors.centerIn: parent
        spacing: 5
        Repeater {
            model: [["CPU", me.busy], ["RAM", me.full]]
            Row {
                required property var modelData
                spacing: 6
                Label {
                    width: 28
                    height: 12
                    text: parent.modelData[0]
                    font.pixelSize: 11
                    color: Theme.mist
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 44
                    height: 6
                    radius: 3
                    color: Theme.raised
                    Rectangle {
                        width: Math.max(6, parent.width * parent.parent.modelData[1])
                        height: 6
                        radius: 3
                        color: parent.parent.modelData[1] > 0.9 ? Theme.amber : Theme.main
                    }
                }
            }
        }
    }
}
