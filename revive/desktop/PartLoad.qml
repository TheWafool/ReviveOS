import QtQuick
import Quickshell.Io

Part {
    id: me
    property real busy: 0
    property real full: 0
    property var last: [0, 0]
    property var past: []
    readonly property var lines: [["CPU", busy, opts.cpu], ["RAM", full, opts.ram]].filter(l => l[2])

    label: "Processor " + Math.round(busy * 100) + "%, memory " + Math.round(full * 100) + "%"
    width: opts.look === "graph" ? 84 : opts.look === "numbers" ? numbers.implicitWidth + 20 : 96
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
            me.past = [...me.past.slice(-23), [me.busy, me.full]];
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
        visible: me.opts.look === "bars"
        anchors.centerIn: parent
        spacing: 5
        Repeater {
            model: me.lines.length
            Row {
                id: line
                required property int index
                readonly property var it: me.lines[index] ?? ["", 0]
                spacing: 6
                Label {
                    width: 28
                    height: 12
                    text: line.it[0]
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
                        width: Math.max(6, parent.width * line.it[1])
                        height: 6
                        radius: 3
                        color: line.it[1] > 0.9 ? Theme.amber : Theme.main
                    }
                }
            }
        }
    }
    Row {
        id: numbers
        visible: me.opts.look === "numbers"
        anchors.centerIn: parent
        spacing: 12
        Repeater {
            model: me.lines.length
            Label {
                required property int index
                text: (me.lines[index]?.[0] ?? "") + " " + Math.round((me.lines[index]?.[1] ?? 0) * 100) + "%"
                font.pixelSize: Theme.small
            }
        }
    }
    // The last 48 seconds. The processor in front, the memory behind it.
    Rectangle {
        visible: me.opts.look === "graph"
        anchors.centerIn: parent
        width: 72
        height: parent.height - 8
        radius: 6
        color: Theme.raised
        clip: true
        Repeater {
            model: me.past.length
            Item {
                id: bar
                required property int index
                readonly property var it: me.past[index] ?? [0, 0]
                x: (24 - me.past.length + index) * 3
                width: 3
                height: parent.height
                Rectangle {
                    visible: me.opts.ram
                    anchors.bottom: parent.bottom
                    width: 3
                    height: parent.height * bar.it[1]
                    color: "#40FFFFFF"
                }
                Rectangle {
                    visible: me.opts.cpu
                    anchors.bottom: parent.bottom
                    width: 3
                    height: Math.max(1, parent.height * bar.it[0])
                    color: Theme.main
                }
            }
        }
    }
}
