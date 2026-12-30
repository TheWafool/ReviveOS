import QtQuick
import Quickshell.Io

// Runs one change to the system and shows what it says.
Rectangle {
    id: me
    property string what
    property var lines: []
    property int code: -1
    readonly property bool busy: job.running
    signal ended(bool good)

    // `own`: only for this user, so nobody has to allow it.
    function start(name: string, command: var, own = false): void {
        if (busy)
            return;
        what = name;
        lines = [];
        code = -1;
        job.command = [...(own ? [] : ["pkexec"]), "/run/current-system/bin/" + command[0], ...command.slice(1)];
        job.running = true;
    }
    function add(text: string): void {
        // Progress is written over itself: only its last state counts.
        const t = text.replace(/\r+$/, "").split("\r").pop().replace(/\x1b\[[0-9;?]*[a-zA-Z]/g, "").replace(/^(ok|xx|!!) /, "").trim();
        // Flatpak says this about its icon folder although all is well.
        if (t && !/^cp: .*index\.theme/.test(t))
            lines = [...lines.slice(-200), t];
    }

    visible: what !== ""
    height: body.height + 24
    radius: 5
    color: Theme.paper
    border.color: code > 0 ? Theme.amber : Theme.edge

    Process {
        id: job
        stdout: SplitParser {
            onRead: t => me.add(t)
        }
        stderr: SplitParser {
            onRead: t => me.add(t)
        }
        onExited: code => {
            me.code = code;
            // 126: the password window was closed.
            if (code === 126)
                me.lines = ["Nothing was changed."];
            me.ended(code === 0);
        }
    }
    Column {
        id: body
        x: 16
        y: 12
        width: parent.width - 32
        spacing: 8
        Item {
            width: parent.width
            height: 26
            Label {
                height: parent.height
                text: me.busy ? me.what + "..." : me.code === 0 ? "Done" : me.code === 126 ? "Canceled" : "That did not work"
                font.weight: Font.DemiBold
            }
            Press {
                visible: !me.busy
                anchors.right: parent.right
                implicitHeight: 28
                text: "Close"
                onPressed: me.what = ""
            }
        }
        // Moves while something is being done.
        Rectangle {
            visible: me.busy
            width: parent.width
            height: 6
            radius: 3
            color: Theme.sunken
            clip: true
            Rectangle {
                width: parent.width / 4
                height: 6
                radius: 3
                gradient: Glow {}
                NumberAnimation on x {
                    running: me.busy
                    loops: Animation.Infinite
                    from: -me.width / 4
                    to: me.width
                    duration: 1600
                }
            }
        }
        Label {
            width: parent.width
            text: me.lines.slice(-6).join("\n")
            color: Theme.mist
            wrapMode: Text.Wrap
        }
    }
}
