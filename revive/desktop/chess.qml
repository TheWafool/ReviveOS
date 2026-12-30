// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-chess
import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    Game {
        id: win

        // Moves such as "e2e4". The rules live in our program (chess.rs).
        property var played: []
        property var now: ({
                board: "rnbqkbnrpppppppp                                PPPPPPPPRNBQKBNR",
                white: true,
                check: false,
                end: "",
                written: [],
                moves: []
            })
        property bool white: true
        property bool shownOnce: false
        property string from: ""
        // A pawn has arrived: from and to, until its new piece is chosen.
        property string pawn: ""
        property int at: -1
        property bool counted: false
        readonly property bool alone: level !== "two"
        readonly property bool mine: now.end === "" && (!alone || now.white === white)
        readonly property bool thinking: alone && !mine && now.end === ""
        readonly property int side: Math.min(200, Math.max(150, roomWide * 0.24))
        readonly property int cell: Math.floor(Math.min(roomHigh - 44, roomWide - side - 60) / 8)

        // Fields count from the top left as they are shown.
        function square(i: int): string {
            const x = i % 8, y = Math.floor(i / 8);
            return white ? "abcdefgh"[x] + (8 - y) : "abcdefgh"[7 - x] + (y + 1);
        }
        function piece(sq: string): string {
            return now.board[(8 - parseInt(sq[1])) * 8 + "abcdefgh".indexOf(sq[0])] ?? " ";
        }
        function look(): void {
            host.write("look " + played.join(" ") + "\n");
        }
        function play(m: string): void {
            played = [...played, m];
            from = pawn = "";
            keep({
                level: level,
                played: played,
                white: white
            });
            look();
        }
        function press(sq: string): void {
            if (!mine || pawn)
                return;
            const p = piece(sq), own = p !== " " && (p === p.toUpperCase()) === now.white;
            if (own) {
                from = from === sq ? "" : sq;
                return;
            }
            const all = now.moves.filter(m => m.startsWith(from + sq));
            if (from && all.length > 1)
                pawn = from + sq;
            else if (from && all.length === 1)
                play(all[0]);
            else
                from = "";
        }
        function got(r: var): void {
            if (r.error)
                return console.warn(r.error);
            if (r.plays) {
                if (thinking)
                    play(r.plays);
                return;
            }
            now = r;
            if (thinking)
                wait.restart();
            if (r.end && !counted) {
                counted = true;
                const won = r.end === "mate" && r.white !== white;
                if (alone)
                    over(won);
                end.title = r.end !== "mate" ? "Draw" : alone ? (won ? "You won" : "You lost") : (r.white ? "Black" : "White") + " won";
                end.lines = [({
                            mate: "Checkmate",
                            stalemate: "Stalemate: no move is left",
                            "too little": "Too few pieces are left to win",
                            repeated: "The same position came three times",
                            fifty: "50 moves without a capture or a pawn move"
                        })[r.end] + " after " + Math.ceil(played.length / 2) + " moves", ...(alone ? [result.won + " of " + result.played + " games won at this level"] : [])];
            }
        }

        game: "chess"
        name: "Chess"
        levels: [
            {
                key: "1",
                name: "Easy"
            },
            {
                key: "2",
                name: "Medium"
            },
            {
                key: "3",
                name: "Hard"
            },
            {
                key: "two",
                name: "Two players"
            }
        ]
        hasUndo: true
        canUndo: played.length > (alone && !white ? 1 : 0) && !thinking
        implicitWidth: 820
        implicitHeight: 680
        minimumSize: Qt.size(560, 440)
        onUndo: {
            // Against the computer: back to your own turn.
            const n = alone ? (now.white === white ? 2 : 1) : 1;
            played = played.slice(0, -n);
            counted = false;
            end.title = from = pawn = "";
            look();
        }
        onFresh: {
            const old = kept;
            if (!shownOnce && old?.played && old.level === level) {
                played = old.played;
                white = old.white;
            } else {
                played = [];
            }
            shownOnce = true;
            counted = false;
            end.title = from = pawn = "";
            look();
        }
        onKey: e => {
            const x = at % 8, y = Math.floor(at / 8);
            if (at < 0 && [Qt.Key_Left, Qt.Key_Right, Qt.Key_Up, Qt.Key_Down].includes(e.key))
                at = 52;
            else if (e.key === Qt.Key_Left)
                at = x > 0 ? at - 1 : at;
            else if (e.key === Qt.Key_Right)
                at = x < 7 ? at + 1 : at;
            else if (e.key === Qt.Key_Up)
                at = y > 0 ? at - 8 : at;
            else if (e.key === Qt.Key_Down)
                at = y < 7 ? at + 8 : at;
            else if ((e.key === Qt.Key_Space || e.key === Qt.Key_Return) && at >= 0)
                press(square(at));
            else if (e.key === Qt.Key_Escape)
                from = pawn = "";
            else if (pawn && "QRBN".includes(e.text.toUpperCase()) && e.text)
                play(pawn + e.text.toLowerCase());
            else
                return;
            e.accepted = true;
        }

        Process {
            id: host
            running: true
            command: ["revive", "chess-host"]
            stdinEnabled: true
            stdout: SplitParser {
                onRead: t => win.got(JSON.parse(t))
            }
        }
        // The move just made is seen before the computer answers.
        Timer {
            id: wait
            interval: 350
            onTriggered: if (win.thinking)
                host.write("think " + win.level + " " + win.played.join(" ") + "\n")
        }

        Rectangle {
            id: board
            x: Math.round((win.roomWide - win.side - width - 24) / 2) + 8
            y: Math.round((win.roomHigh - height) / 2) - 4
            width: win.cell * 8 + 4
            height: width
            color: "#04161B"
            Repeater {
                model: 64
                Rectangle {
                    id: field
                    required property int index
                    readonly property string sq: win.square(index)
                    readonly property string piece: win.piece(sq)
                    readonly property string last: win.played[win.played.length - 1] ?? ""
                    readonly property bool dark: (index + Math.floor(index / 8)) % 2 === 1
                    readonly property bool lit: last.startsWith(sq) || last.slice(2, 4) === sq
                    readonly property bool goal: win.from !== "" && win.now.moves.some(m => m.startsWith(win.from + sq))
                    readonly property bool danger: win.now.check && piece === (win.now.white ? "K" : "k")
                    x: 2 + index % 8 * win.cell
                    y: 2 + Math.floor(index / 8) * win.cell
                    width: win.cell
                    height: win.cell
                    color: danger ? "#E2675D" : win.from === sq ? "#F2C75C" : lit ? (dark ? "#8FA94E" : "#D6DF8E") : dark ? "#3C8494" : "#DCE9EB"
                    border.width: win.at === index ? 3 : 0
                    border.color: "#FFC93C"
                    Accessible.role: Accessible.Button
                    Accessible.name: sq + (piece === " " ? "" : " " + (piece === piece.toUpperCase() ? "white " : "black ") + ({
                                p: "pawn",
                                n: "knight",
                                b: "bishop",
                                r: "rook",
                                q: "queen",
                                k: "king"
                            })[piece.toLowerCase()])

                    Label {
                        visible: field.index % 8 === 0
                        x: 3
                        y: 1
                        text: field.sq[1]
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: field.dark ? "#E8F3F4" : "#1C5A67"
                    }
                    Label {
                        visible: field.index > 55
                        x: parent.width - width - 3
                        y: parent.height - height - 1
                        text: field.sq[0]
                        font.pixelSize: 11
                        font.weight: Font.DemiBold
                        color: field.dark ? "#E8F3F4" : "#1C5A67"
                    }
                    Rectangle {
                        visible: field.goal
                        anchors.centerIn: parent
                        width: field.piece === " " ? parent.width * 0.3 : parent.width * 0.94
                        height: width
                        radius: width / 2
                        color: field.piece === " " ? "#80103038" : "transparent"
                        border.width: field.piece === " " ? 0 : 5
                        border.color: "#80103038"
                    }
                    Image {
                        id: man
                        visible: field.piece !== " "
                        width: Math.round(win.cell * 0.88)
                        height: width
                        x: (parent.width - width) / 2
                        y: x
                        source: visible ? "games/chess/" + (field.piece === field.piece.toUpperCase() ? "w" : "b") + field.piece.toLowerCase() + ".svg" : ""
                        sourceSize: Qt.size(width, width)
                    }
                    MouseArea {
                        id: mouse
                        property bool moved: false
                        // Clicked again: put down when the button goes up, unless it is dragged.
                        property bool again: false
                        anchors.fill: parent
                        onPressed: {
                            moved = false;
                            win.at = -1;
                            again = win.from === field.sq;
                            if (!again)
                                win.press(field.sq);
                        }
                        // Pieces can also be dragged.
                        onPositionChanged: e => {
                            if (win.from !== field.sq || field.piece === " ")
                                return;
                            if (Math.abs(e.x - width / 2) > width / 2 || Math.abs(e.y - height / 2) > height / 2)
                                moved = true;
                            field.z = 10;
                            man.x = e.x - man.width / 2;
                            man.y = e.y - man.height / 2;
                        }
                        onReleased: e => {
                            field.z = 0;
                            man.x = man.y = Qt.binding(() => (field.width - man.width) / 2);
                            if (moved) {
                                const p = mapToItem(board, e.x, e.y), x = Math.floor((p.x - 2) / win.cell), y = Math.floor((p.y - 2) / win.cell);
                                if (x >= 0 && x < 8 && y >= 0 && y < 8)
                                    win.press(win.square(y * 8 + x));
                            } else if (again) {
                                win.from = "";
                            }
                        }
                    }
                }
            }
            // Which piece the pawn becomes.
            Rectangle {
                visible: win.pawn !== ""
                anchors.centerIn: parent
                z: 20
                width: win.cell * 4 + 24
                height: win.cell + 24
                radius: Theme.round
                color: "#F20C2D36"
                border.color: "#8BEAF4"
                Row {
                    anchors.centerIn: parent
                    Repeater {
                        model: ["q", "r", "b", "n"]
                        Rectangle {
                            required property string modelData
                            width: win.cell
                            height: win.cell
                            radius: 5
                            color: over.containsMouse ? "#60FFFFFF" : "#30FFFFFF"
                            Image {
                                anchors.centerIn: parent
                                width: Math.round(win.cell * 0.86)
                                height: width
                                sourceSize: Qt.size(width, width)
                                source: "games/chess/" + (win.now.white ? "w" : "b") + parent.modelData + ".svg"
                            }
                            MouseArea {
                                id: over
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: win.play(win.pawn + parent.modelData)
                            }
                        }
                    }
                }
            }
        }
        // Whose turn it is, the moves so far, and which side you play.
        Rectangle {
            x: board.x + board.width + 16
            y: board.y
            width: win.roomWide - x - 14
            height: board.height
            radius: Theme.control
            color: Theme.paper
            border.color: Theme.edge
            Label {
                id: who
                x: 14
                y: 10
                width: parent.width - 28
                text: win.now.end ? "The game is over" : win.thinking ? "Thinking..." : win.alone ? "Your turn" : (win.now.white ? "White" : "Black") + " to move"
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
            ListView {
                x: 14
                anchors.top: who.bottom
                anchors.topMargin: 8
                anchors.bottom: turnRow.top
                anchors.bottomMargin: 8
                width: parent.width - 20
                clip: true
                model: Math.ceil(win.now.written.length / 2)
                onCountChanged: positionViewAtEnd()
                delegate: Row {
                    required property int index
                    height: 24
                    Repeater {
                        model: [parent.index + 1 + ".", win.now.written[parent.index * 2] ?? "", win.now.written[parent.index * 2 + 1] ?? ""]
                        Label {
                            required property string modelData
                            required property int index
                            width: index === 0 ? 32 : 58
                            height: 24
                            text: modelData
                            color: index === 0 ? Theme.mist : Theme.white
                        }
                    }
                }
            }
            Press {
                id: turnRow
                visible: win.alone
                x: 10
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 10
                width: parent.width - 20
                back: Theme.raised
                text: win.white ? "Play as black" : "Play as white"
                onPressed: {
                    win.white = !win.white;
                    win.fresh();
                }
            }
        }
        GameOver {
            id: end
            onAgain: win.fresh()
        }
    }
}
