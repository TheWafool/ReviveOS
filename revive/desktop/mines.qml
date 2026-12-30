// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-mines
import QtQuick
import Quickshell
import "rules/mines.js" as Rules

ShellRoot {
    Game {
        id: win

        readonly property var size: Rules.levels.find(l => l.key === level)
        property var state: Rules.start(size)
        // Changes with every move, so that the cells look again.
        property int turn: 0
        property int seconds: 0
        property int at: 0
        property bool keys: false
        readonly property int cell: Math.max(16, Math.floor(Math.min((width - 24) / size.wide, (height - 46 - 24) / size.high)))

        function begin(): void {
            state = Rules.start(size);
            seconds = 0;
            at = Math.floor(size.high / 2) * size.wide + Math.floor(size.wide / 2);
            end.title = "";
            turn++;
        }
        function moved(): void {
            turn++;
            if (!state.end)
                return;
            const won = state.end === "won", before = result.best;
            over(won, seconds);
            end.lines = [won ? "Your time: " + time(seconds) + (before === undefined || seconds < before ? ", your best" : "") : "That was a mine.", (result.won ?? 0) + " of " + (result.played ?? 0) + " games won" + (result.best === undefined ? "" : ", best time " + time(result.best))];
            shown.restart();
        }
        function open(i: int): void {
            const done = state.cells[i].open ? Rules.openAround(state, i) : Rules.open(state, i);
            if (done.length > 0)
                moved();
        }
        function flag(i: int): void {
            Rules.flag(state, i);
            turn++;
        }

        game: "mines"
        name: "Minesweeper"
        levels: Rules.levels
        implicitWidth: 40 * Math.max(9, size.wide) * (size.wide > 16 ? 0.85 : 1) + 60
        implicitHeight: 40 * size.high * (size.wide > 16 ? 0.85 : 1) + 80
        minimumSize: Qt.size(460, 380)
        status: turn >= 0 ? Rules.left(state) + " mines left     " + time(seconds) : ""
        onFresh: begin()
        onLevelChanged: begin()
        onKey: e => {
            const x = at % state.wide, y = Math.floor(at / state.wide);
            if (e.key === Qt.Key_Left)
                at = x > 0 ? at - 1 : at;
            else if (e.key === Qt.Key_Right)
                at = x < state.wide - 1 ? at + 1 : at;
            else if (e.key === Qt.Key_Up)
                at = y > 0 ? at - state.wide : at;
            else if (e.key === Qt.Key_Down)
                at = y < state.high - 1 ? at + state.wide : at;
            else if (e.key === Qt.Key_Space || e.key === Qt.Key_Return)
                open(at);
            else if (e.key === Qt.Key_F)
                flag(at);
            else
                return;
            keys = true;
            e.accepted = true;
        }

        Timer {
            running: win.state.laid && !win.state.end && win.turn >= 0 && win.backingWindowVisible
            repeat: true
            interval: 1000
            onTriggered: win.seconds++
        }
        Timer {
            id: shown
            interval: 700
            onTriggered: end.title = win.state.end === "won" ? "You won" : "You lost"
        }

        Rectangle {
            anchors.centerIn: parent
            width: field.width + 4
            height: field.height + 4
            radius: 4
            color: "#04161B"
            Grid {
                id: field
                anchors.centerIn: parent
                columns: win.size.wide
                Repeater {
                    model: win.size.wide * win.size.high
                    MineCell {
                        required property int index
                        width: win.cell
                        height: win.cell
                        cell: win.turn >= 0 ? win.state.cells[index] ?? null : null
                        turn: win.turn
                        end: win.state.end
                        lit: win.keys && win.at === index
                        onOpened: {
                            win.keys = false;
                            win.at = index;
                            win.open(index);
                        }
                        onFlagged: win.flag(index)
                    }
                }
            }
        }
        GameOver {
            id: end
            onAgain: win.begin()
        }
    }
}
