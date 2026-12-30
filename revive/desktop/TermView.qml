import QtQuick
import Quickshell
import Quickshell.Io

// The screen of one shell. `revive term-host` runs the shell and says what to draw.
FocusScope {
    id: me
    property var command: []
    property int size: 15
    property string title
    property bool dead: false
    property int code: 0
    signal ended
    signal rang
    signal wish(key: string)

    property var rows: []
    property var cursor: [0, 0, 0]
    property int offset: 0
    property int history: 0
    property bool grabs: false
    property bool marked: false

    readonly property real cw: measure.advanceWidth
    readonly property int ch: Math.round(size * 1.4)
    readonly property int columns: Math.max(2, Math.floor((width - 24) / cw))
    readonly property int lines: Math.max(1, Math.floor((height - 16) / ch))
    onColumnsChanged: fit.restart()
    onLinesChanged: fit.restart()

    // What was typed while the clipboard was still being read comes after the pasted text.
    property var held: []
    function tell(v: var): void {
        if (clip.running && !v.ok && v.paste === undefined)
            held.push(v);
        else if (host.running)
            host.write(JSON.stringify(v) + "\n");
    }
    function copy(): void {
        tell({
            copy: true
        });
    }
    function paste(): void {
        clip.running = true;
    }
    function clear(): void {
        tell({
            sel: [-1, 0, 0, 0]
        });
    }

    TextMetrics {
        id: measure
        font.family: Theme.mono
        font.pixelSize: me.size
        text: "M"
    }
    Timer {
        id: fit
        interval: 30
        onTriggered: me.tell({
            size: [me.columns, me.lines]
        })
    }
    Process {
        id: host
        command: ["revive", "term-host", ...me.command]
        running: true
        stdinEnabled: true
        onStarted: fit.restart()
        stdout: SplitParser {
            onRead: t => me.hear(JSON.parse(t))
        }
        onExited: if (!me.dead) {
            me.dead = true;
            me.ended();
        }
    }
    Process {
        id: clip
        command: ["wl-paste", "--no-newline", "--type", "text"]
        stdout: StdioCollector {
            onStreamFinished: if (text)
                me.tell({
                    paste: text
                })
        }
        onRunningChanged: if (!running) {
            const all = me.held;
            me.held = [];
            for (const v of all)
                me.tell(v);
        }
    }
    function hear(v: var): void {
        if (v.rows) {
            const next = v.lines === rows.length ? rows.slice() : Array.from({
                length: v.lines
            }, (x, i) => rows[i] ?? [i, [], []]);
            for (const r of v.rows)
                next[r[0]] = r;
            rows = next;
            cursor = v.cursor;
            offset = v.offset;
            history = v.history;
            grabs = v.mouse;
            marked = v.marked;
            // Only when this picture is on the screen may the next one come.
            Qt.callLater(tell, {
                ok: true
            });
        } else if (v.title !== undefined)
            title = v.title;
        else if (v.copy !== undefined)
            Quickshell.execDetached(["sh", "-c", "printf %s \"$1\" | wl-copy", "sh", v.copy]);
        else if (v.link)
            Quickshell.execDetached(["xdg-open", v.link]);
        else if (v.bell)
            rang();
        else if (v.exit !== undefined) {
            code = v.exit;
            dead = true;
            ended();
        }
    }

    readonly property var keyNames: ({
            [Qt.Key_Up]: "Up",
            [Qt.Key_Down]: "Down",
            [Qt.Key_Left]: "Left",
            [Qt.Key_Right]: "Right",
            [Qt.Key_Home]: "Home",
            [Qt.Key_End]: "End",
            [Qt.Key_Insert]: "Insert",
            [Qt.Key_Delete]: "Delete",
            [Qt.Key_PageUp]: "PageUp",
            [Qt.Key_PageDown]: "PageDown",
            [Qt.Key_Backtab]: "Backtab",
            [Qt.Key_Backspace]: "Backspace"
        })
    focus: true
    Keys.onPressed: e => {
        const shift = e.modifiers & Qt.ShiftModifier, alt = e.modifiers & Qt.AltModifier, ctrl = e.modifiers & Qt.ControlModifier;
        e.accepted = true;
        if (ctrl && shift && e.key === Qt.Key_C)
            return copy();
        if ((ctrl && shift && e.key === Qt.Key_V) || (shift && e.key === Qt.Key_Insert))
            return paste();
        if (ctrl && shift && e.key === Qt.Key_A)
            return tell({
                sel: [4, 0, 0, 0]
            });
        if (shift && !ctrl && (e.key === Qt.Key_PageUp || e.key === Qt.Key_PageDown))
            return tell({
                scroll: Math.max(0, Math.min(history, offset + (e.key === Qt.Key_PageUp ? 1 : -1) * (lines - 1)))
            });
        // Keys of the window: tabs and the size of the letters.
        const w = ctrl && shift && e.key === Qt.Key_T ? "new" : ctrl && shift && e.key === Qt.Key_W ? "close" : ctrl && shift && e.key === Qt.Key_N ? "window" : ctrl && (e.key === Qt.Key_Tab || e.key === Qt.Key_PageDown) ? "next" : ctrl && (e.key === Qt.Key_Backtab || e.key === Qt.Key_PageUp) ? "last" : ctrl && (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal) ? "larger" : ctrl && e.key === Qt.Key_Minus ? "smaller" : ctrl && e.key === Qt.Key_0 ? "normal" : "";
        if (w)
            return wish(w);
        const f = e.key >= Qt.Key_F1 && e.key <= Qt.Key_F12 ? "F" + (e.key - Qt.Key_F1 + 1) : "";
        const name = keyNames[e.key] ?? f;
        let text = e.text;
        if (ctrl && e.key === Qt.Key_Space)
            text = "\u0000";
        if (!name && !text) {
            e.accepted = false;
            return;
        }
        tell({
            key: name,
            text: text,
            mod: (shift ? 1 : 0) + (alt ? 2 : 0) + (ctrl ? 4 : 0)
        });
    }

    Rectangle {
        anchors.fill: parent
        color: "#11191C"
    }
    Item {
        id: page
        x: 12
        y: 8
        width: me.columns * me.cw
        height: me.lines * me.ch

        Repeater {
            model: me.lines
            Item {
                id: line
                required property int index
                readonly property var row: me.rows[index] ?? [index, [], []]
                // Pieces are kept and filled again, which is much cheaper than making new ones.
                property int pieces: 0
                property int boxes: 0
                onRowChanged: {
                    if (row[1].length > pieces)
                        pieces = row[1].length + 2;
                    if (row[2].length > boxes)
                        boxes = row[2].length + 2;
                }
                y: index * me.ch
                height: me.ch
                Repeater {
                    model: line.pieces
                    Rectangle {
                        required property int index
                        readonly property var p: line.row[1][index] ?? null
                        visible: p !== null
                        x: p ? p[0] * me.cw : 0
                        width: p ? p[1] * me.cw : 0
                        height: me.ch
                        color: p?.[4] || "transparent"
                        Text {
                            height: parent.height
                            verticalAlignment: Text.AlignVCenter
                            textFormat: Text.PlainText
                            text: parent.p?.[2] ?? ""
                            color: parent.p?.[3] ?? "white"
                            font.family: Theme.mono
                            font.pixelSize: me.size
                            font.bold: ((parent.p?.[5] ?? 0) & 1) !== 0
                            font.italic: ((parent.p?.[5] ?? 0) & 2) !== 0
                            font.underline: ((parent.p?.[5] ?? 0) & 4) !== 0
                            font.strikeout: ((parent.p?.[5] ?? 0) & 8) !== 0
                            font.kerning: false
                        }
                    }
                }
                Repeater {
                    model: line.boxes
                    Rectangle {
                        required property int index
                        readonly property var b: line.row[2][index] ?? null
                        visible: b !== null
                        x: b ? Math.round(b[0] * me.cw) : 0
                        y: b ? Math.round(b[1] * me.ch) : 0
                        width: b ? Math.max(1, Math.round((b[0] + b[2]) * me.cw) - x) : 0
                        height: b ? Math.max(1, Math.round((b[1] + b[3]) * me.ch) - y) : 0
                        color: b?.[4] ?? "white"
                    }
                }
            }
        }
        Rectangle {
            id: caret
            readonly property int shape: me.cursor[2]
            visible: shape >= 0 && !me.dead
            x: me.cursor[0] * me.cw
            y: me.cursor[1] * me.ch + (shape === 2 ? me.ch - 2 : 0)
            width: shape === 1 ? 2 : me.cw
            height: shape === 2 ? 2 : me.ch
            color: me.activeFocus && shape !== 3 ? "#B078ECF6" : "transparent"
            border.width: me.activeFocus && shape !== 3 ? 0 : 1
            border.color: Theme.light
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
        cursorShape: me.grabs ? Qt.ArrowCursor : Qt.IBeamCursor
        property int taps: 0
        property bool ours: true
        property var last: []
        function cell(e: var): var {
            const x = (e.x - page.x) / me.cw, y = Math.floor((e.y - page.y) / me.ch);
            return [Math.floor(x), y, x - Math.floor(x) > 0.5 ? 1 : 0];
        }
        function button(b: int): int {
            return b === Qt.LeftButton ? 0 : b === Qt.MiddleButton ? 1 : 2;
        }
        Timer {
            id: again
            interval: 400
            onTriggered: mouse.taps = 0
        }
        onPressed: e => {
            me.forceActiveFocus();
            const c = cell(e);
            last = c;
            // Shift keeps the mouse for us when a program wants it.
            ours = !me.grabs || (e.modifiers & Qt.ShiftModifier);
            if (!ours)
                return me.tell({
                    mouse: [1, button(e.button), c[0], c[1]]
                });
            if (e.button === Qt.MiddleButton)
                return me.paste();
            if (e.button === Qt.RightButton)
                return menu.show(at(e), [...(me.marked ? [["Copy", () => me.copy()]] : []), ["Paste", () => me.paste()], ["Select all", () => me.tell({
                                sel: [4, 0, 0, 0]
                            })], ["New tab", () => me.wish("new")], ["Close tab", () => me.wish("close")]]);
            if (e.modifiers & Qt.ControlModifier)
                return me.tell({
                    link: [c[0], c[1]]
                });
            taps = taps % 3 + 1;
            again.restart();
            me.tell({
                sel: taps === 1 && !me.marked ? [1, ...c] : [taps, ...c]
            });
        }
        onPositionChanged: e => {
            const c = cell(e);
            if (c.join() === last.join())
                return;
            last = c;
            if (!ours)
                me.tell({
                    mouse: [2, button(e.buttons), c[0], c[1]]
                });
            else if (e.buttons & Qt.LeftButton && !(e.modifiers & Qt.ControlModifier)) {
                me.tell({
                    sel: [0, ...c]
                });
                if (c[1] < 0 || c[1] >= me.lines)
                    me.tell({
                        scroll: Math.max(0, Math.min(me.history, me.offset + (c[1] < 0 ? 1 : -1)))
                    });
            }
        }
        onReleased: e => {
            if (!ours) {
                const c = cell(e);
                me.tell({
                    mouse: [0, button(e.button), c[0], c[1]]
                });
            }
        }
        onWheel: e => {
            if (e.modifiers & Qt.ControlModifier)
                return me.wish(e.angleDelta.y > 0 ? "larger" : "smaller");
            const c = cell(e), n = Math.round(e.angleDelta.y / 40);
            if (n !== 0)
                me.tell({
                    wheel: [n, c[0], c[1]]
                });
        }
        function at(e: var): Item {
            spot.x = e.x;
            spot.y = e.y;
            return spot;
        }
    }
    Item {
        id: spot
        width: 1
        height: 1
    }
    Menu {
        id: menu
        up: false
    }
    // Where in the past we are.
    Rectangle {
        visible: me.history > 0 && !me.dead
        opacity: me.offset > 0 || grip.containsMouse || grip.pressed ? 1 : 0.35
        anchors.right: parent.right
        anchors.rightMargin: 2
        width: 8
        radius: 4
        color: grip.containsMouse || grip.pressed ? Theme.mist : "#50FFFFFF"
        readonly property real all: me.history + me.lines
        height: Math.max(30, me.height * me.lines / all)
        y: (me.height - height) * (1 - me.offset / Math.max(1, me.history))
        MouseArea {
            id: grip
            anchors.fill: parent
            anchors.margins: -3
            hoverEnabled: true
            property real held
            onPressed: e => held = e.y
            onPositionChanged: e => {
                if (pressed)
                    me.tell({
                        scroll: Math.max(0, Math.min(me.history, Math.round(me.offset - (e.y - held) * me.history / Math.max(1, me.height - parent.height))))
                    });
            }
        }
    }
    Label {
        visible: me.dead
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        height: 34
        text: me.code === 0 ? "Finished. Press Ctrl+Shift+W to close." : "Ended with error " + me.code + ". Press Ctrl+Shift+W to close."
        color: Theme.amber
    }
}
