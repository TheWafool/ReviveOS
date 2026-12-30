import QtQuick
import Quickshell
import Quickshell.Io

// The window every game shares: new game, undo, levels, and how often you won.
FloatingWindow {
    id: me

    // Also the name of the file the results are kept in.
    required property string game
    property string name
    // [{ key, name }, ...]; empty if there is only one kind.
    property var levels: []
    property string level: saved.level || levels[0]?.key || ""
    property bool canUndo: false
    property bool hasUndo: false
    // Short facts for the bar at the bottom, such as the time.
    property var status: []
    // Space for the table itself.
    readonly property int roomWide: width
    readonly property int roomHigh: height - top.height - foot.height
    // What the picked level is called in the results.
    readonly property string kind: level || "all"
    readonly property var result: saved.results[kind] ?? {}
    // The game that was open last, for games that go on where you left.
    readonly property var kept: saved.kept
    default property alias content: table.data
    signal fresh
    signal undo
    signal key(var event)
    signal keyUp(var event)

    function keep(state: var): void {
        saved.kept = state;
        file.writeAdapter();
    }
    // `score`: seconds or points. `low`: less is better.
    function over(won: bool, score = null, low = true): void {
        const all = Object.assign({}, saved.results), r = Object.assign({
            played: 0,
            won: 0
        }, all[kind]);
        r.played++;
        if (won) {
            r.won++;
            if (score !== null && (r.best === undefined || (low ? score < r.best : score > r.best)))
                r.best = score;
        }
        all[kind] = r;
        saved.results = all;
        saved.kept = null;
        file.writeAdapter();
    }
    function time(s: int): string {
        return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
    }

    title: name
    color: "#0B2A32"
    // Shown once the saved level is known, because that decides its size.
    visible: false
    property bool ready: false
    Component.onCompleted: Qt.callLater(() => {
        ready = true;
        fresh();
        visible = true;
    })
    onVisibleChanged: if (ready && !visible)
        Qt.quit()

    FileView {
        id: file
        path: Quickshell.env("HOME") + "/.local/state/revive/games/" + me.game + ".json"
        blockLoading: true
        printErrors: false
        JsonAdapter {
            id: saved
            property string level: ""
            property var results: ({})
            property var kept: null
        }
    }
    Process {
        // The folder for the results.
        running: true
        command: ["mkdir", "-p", Quickshell.env("HOME") + "/.local/state/revive/games"]
    }

    Rectangle {
        id: top
        width: parent.width
        height: 46
        gradient: Gradient {
            GradientStop {
                position: 0
                color: "#1E6472"
            }
            GradientStop {
                position: 1
                color: "#124650"
            }
        }
        Row {
            x: 6
            height: parent.height
            spacing: 4
            Press {
                anchors.verticalCenter: parent.verticalCenter
                text: "New game"
                onPressed: me.fresh()
            }
            Press {
                visible: me.hasUndo
                anchors.verticalCenter: parent.verticalCenter
                text: "Undo"
                enabled: me.canUndo
                opacity: enabled ? 1 : 0.45
                onPressed: me.undo()
            }
            Rectangle {
                visible: me.levels.length > 1
                anchors.verticalCenter: parent.verticalCenter
                width: 1
                height: 24
                color: Theme.edge
            }
            Repeater {
                model: me.levels
                Press {
                    required property var modelData
                    anchors.verticalCenter: parent.verticalCenter
                    text: modelData.name
                    on: me.level === modelData.key
                    Accessible.role: Accessible.RadioButton
                    Accessible.checked: on
                    onPressed: {
                        saved.level = modelData.key;
                        file.writeAdapter();
                        me.fresh();
                    }
                }
            }
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: "#021217"
        }
    }
    Rectangle {
        id: foot
        visible: me.status.length > 0
        anchors.bottom: parent.bottom
        width: parent.width
        height: visible ? 36 : 0
        color: "#0C2D36"
        Rectangle {
            width: parent.width
            height: 1
            color: "#021217"
        }
        Row {
            anchors.centerIn: parent
            spacing: 36
            Repeater {
                model: me.status
                Label {
                    required property string modelData
                    text: modelData
                    font.weight: Font.DemiBold
                }
            }
        }
    }
    FocusScope {
        id: table
        anchors.fill: parent
        anchors.topMargin: top.height
        anchors.bottomMargin: foot.height
        focus: true
        Keys.onReleased: e => me.keyUp(e)
        Keys.onPressed: e => {
            const ctrl = e.modifiers & Qt.ControlModifier;
            if (e.key === Qt.Key_F2 || (ctrl && e.key === Qt.Key_N))
                me.fresh();
            else if (ctrl && e.key === Qt.Key_Z && me.canUndo)
                me.undo();
            else if (ctrl && e.key === Qt.Key_Q)
                me.visible = false;
            else {
                e.accepted = false;
                me.key(e);
                return;
            }
            e.accepted = true;
        }
    }
}
