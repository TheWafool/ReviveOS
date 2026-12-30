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
        // Moves made in advance, while the computer thinks. They happen if they are allowed then.
        property var pre: []
        // Own marks on the board, by right click: "e4" or "e2e4", and their colors.
        property var marks: ({})
        property var drawing: null
        // The evaluation: who is better, and the best move.
        property bool rating: false
        property var rated: ({})
        readonly property bool ratedNow: rating && rated.after === played.length
        // The board as it looks with the moves made in advance.
        readonly property string shown: {
            const b = [...now.board];
            for (const m of pre) {
                b[place(m.slice(2, 4))] = b[place(m)];
                b[place(m)] = " ";
            }
            return b.join("");
        }
        readonly property bool alone: level !== "two"
        readonly property bool mine: now.end === "" && (!alone || now.white === white)
        readonly property bool thinking: alone && !mine && now.end === ""
        readonly property int side: Math.min(200, Math.max(150, roomWide * 0.24))
        readonly property int cell: Math.floor(Math.min(roomHigh - 44, roomWide - side - 84) / 8)

        // Fields count from the top left as they are shown.
        function square(i: int): string {
            const x = i % 8, y = Math.floor(i / 8);
            return white ? "abcdefgh"[x] + (8 - y) : "abcdefgh"[7 - x] + (y + 1);
        }
        function place(sq: string): int {
            return (8 - parseInt(sq[1])) * 8 + "abcdefgh".indexOf(sq[0]);
        }
        function piece(sq: string): string {
            return shown[place(sq)] ?? " ";
        }
        // If a piece could go there on some board: enough for a move made in advance.
        function could(from: string, to: string): bool {
            const p = piece(from), kind = p.toLowerCase(), dx = to.charCodeAt(0) - from.charCodeAt(0), dy = parseInt(to[1]) - parseInt(from[1]);
            const x = Math.abs(dx), y = Math.abs(dy), up = p === kind ? -dy : dy, first = p === kind ? "7" : "2";
            if (!x && !y)
                return false;
            switch (kind) {
            case "p":
                return (up === 1 && x < 2) || (up === 2 && !x && from[1] === first);
            case "n":
                return x * y === 2;
            case "b":
                return x === y;
            case "r":
                return !x || !y;
            case "q":
                return !x || !y || x === y;
            }
            return (x < 2 && y < 2) || (!y && x === 2 && from[0] === "e");
        }
        function mark(name: string, color: string): void {
            const all = Object.assign({}, marks);
            if (all[name] === color)
                delete all[name];
            else
                all[name] = color;
            marks = all;
        }
        function rate(): void {
            if (rating && !now.end)
                judge.write("rate " + played.join(" ") + "\n");
        }
        function look(): void {
            host.write("look " + played.join(" ") + "\n");
        }
        function play(m: string): void {
            played = [...played, m];
            from = pawn = "";
            marks = {};
            save();
            look();
        }
        function save(): void {
            keep({
                level: level,
                played: played,
                white: white,
                rating: rating
            });
        }
        function press(sq: string): void {
            marks = {};
            if (thinking && !now.end) {
                const p = piece(sq), own = p !== " " && (p === p.toUpperCase()) === white;
                if (from && from !== sq && could(from, sq)) {
                    pre = [...pre, from + sq];
                    from = "";
                } else {
                    from = own && from !== sq ? sq : "";
                }
                return;
            }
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
                // The piece you have just picked up stays picked up.
                const mine = from, drawn = marks;
                if (thinking)
                    play(r.plays);
                from = mine;
                marks = drawn;
                return;
            }
            now = r;
            if (r.end)
                pre = [];
            else if (mine && pre.length) {
                // A pawn that arrives becomes a queen, as nobody can be asked now.
                const m = r.moves.find(m => m === pre[0] || m === pre[0] + "q");
                pre = m ? pre.slice(1) : [];
                if (m)
                    return play(m);
                from = "";
            }
            if (thinking)
                wait.restart();
            rate();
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
            pre = [];
            marks = {};
            look();
        }
        onFresh: {
            const old = kept;
            if (!shownOnce && old?.played && old.level === level) {
                played = old.played;
                white = old.white;
                rating = old.rating ?? false;
            } else {
                played = [];
            }
            shownOnce = true;
            counted = false;
            end.title = from = pawn = "";
            pre = [];
            marks = {};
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
                from = pawn = "", pre = [], marks = {};
            else if (e.key === Qt.Key_E)
                bar.toggle();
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
        // The evaluation has its own process, so the computer never waits for it.
        Process {
            id: judge
            running: win.rating
            command: ["revive", "chess-host"]
            stdinEnabled: true
            stdout: SplitParser {
                onRead: t => win.rated = JSON.parse(t)
            }
            onStarted: win.rate()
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
            x: Math.round((win.roomWide - win.side - width - 24) / 2) + (win.rating ? 20 : 8)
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
                    readonly property bool goal: win.from !== "" && (win.thinking ? win.could(win.from, sq) : win.now.moves.some(m => m.startsWith(win.from + sq)))
                    readonly property bool early: win.pre.some(m => m.startsWith(sq) || m.slice(2, 4) === sq)
                    readonly property string marked: win.marks[sq] ?? ""
                    readonly property bool danger: win.now.check && piece === (win.now.white ? "K" : "k")
                    x: 2 + index % 8 * win.cell
                    y: 2 + Math.floor(index / 8) * win.cell
                    width: win.cell
                    height: win.cell
                    color: danger ? "#E2675D" : marked ? marked : win.from === sq ? "#F2C75C" : early ? (dark ? "#C4574D" : "#EB9A8F") : lit ? (dark ? "#8FA94E" : "#D6DF8E") : dark ? "#3C8494" : "#DCE9EB"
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
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        // The square under the mouse, also while the button is held.
                        function under(e: var): string {
                            const p = mapToItem(board, e.x, e.y), x = Math.floor((p.x - 2) / win.cell), y = Math.floor((p.y - 2) / win.cell);
                            return x >= 0 && x < 8 && y >= 0 && y < 8 ? win.square(y * 8 + x) : "";
                        }
                        onPressed: e => {
                            moved = false;
                            win.at = -1;
                            if (e.button === Qt.RightButton) {
                                win.pre = [];
                                win.from = "";
                                win.drawing = {
                                    from: field.sq,
                                    to: field.sq,
                                    color: e.modifiers & Qt.ShiftModifier ? "#5DA843" : e.modifiers & Qt.ControlModifier ? "#D9483B" : e.modifiers & Qt.AltModifier ? "#3E8FE0" : "#F0962E"
                                };
                                return;
                            }
                            again = win.from === field.sq;
                            if (!again)
                                win.press(field.sq);
                        }
                        // Pieces can also be dragged.
                        onPositionChanged: e => {
                            if (win.drawing) {
                                const to = under(e);
                                if (to && to !== win.drawing.to)
                                    win.drawing = Object.assign({}, win.drawing, {
                                        to: to
                                    });
                                return;
                            }
                            if (win.from !== field.sq || field.piece === " ")
                                return;
                            if (Math.abs(e.x - width / 2) > width / 2 || Math.abs(e.y - height / 2) > height / 2)
                                moved = true;
                            field.z = 10;
                            man.x = e.x - man.width / 2;
                            man.y = e.y - man.height / 2;
                        }
                        onReleased: e => {
                            if (win.drawing) {
                                const d = win.drawing;
                                win.drawing = null;
                                win.mark(d.from === d.to ? d.from : d.from + d.to, d.color);
                                return;
                            }
                            field.z = 0;
                            man.x = man.y = Qt.binding(() => (field.width - man.width) / 2);
                            if (moved) {
                                const to = under(e);
                                if (to)
                                    win.press(to);
                            } else if (again) {
                                win.from = "";
                            }
                        }
                    }
                }
            }
            // Arrows: your own, and the best move.
            Canvas {
                id: arrows
                readonly property var all: {
                    const a = Object.keys(win.marks).filter(m => m.length === 4).map(m => [m, win.marks[m]]);
                    if (win.drawing && win.drawing.from !== win.drawing.to)
                        a.push([win.drawing.from + win.drawing.to, win.drawing.color]);
                    if (win.ratedNow && win.rated.best && !win.now.end)
                        a.push([win.rated.best.slice(0, 4), "#1FB6C8"]);
                    return a;
                }
                function middle(sq: string): point {
                    const x = "abcdefgh".indexOf(sq[0]), y = parseInt(sq[1]) - 1;
                    return Qt.point(((win.white ? x : 7 - x) + 0.5) * win.cell, ((win.white ? 7 - y : y) + 0.5) * win.cell);
                }
                x: 2
                y: 2
                z: 15
                width: win.cell * 8
                height: width
                visible: all.length > 0
                opacity: 0.85
                onAllChanged: requestPaint()
                onWidthChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d"), u = win.cell;
                    c.reset();
                    for (const [m, color] of all) {
                        const a = middle(m), b = middle(m.slice(2)), dx = b.x - a.x, dy = b.y - a.y;
                        // Knights go around the corner, everything else goes straight.
                        const knight = Math.abs(Math.abs(dx * dy) - 2 * u * u) < 1;
                        const k = !knight ? a : Math.abs(dx) > Math.abs(dy) ? Qt.point(b.x, a.y) : Qt.point(a.x, b.y);
                        const way = Math.atan2(b.y - k.y, b.x - k.x), out = Math.atan2(k.y - a.y, k.x - a.x), head = u * 0.4;
                        const go = knight ? out : way;
                        c.strokeStyle = c.fillStyle = color;
                        c.lineWidth = u * 0.19;
                        c.lineJoin = "miter";
                        c.beginPath();
                        c.moveTo(a.x + Math.cos(go) * u * 0.32, a.y + Math.sin(go) * u * 0.32);
                        if (knight)
                            c.lineTo(k.x, k.y);
                        c.lineTo(b.x - Math.cos(way) * head * 0.95, b.y - Math.sin(way) * head * 0.95);
                        c.stroke();
                        c.beginPath();
                        c.moveTo(b.x, b.y);
                        c.lineTo(b.x - Math.cos(way - 0.5) * head * 1.15, b.y - Math.sin(way - 0.5) * head * 1.15);
                        c.lineTo(b.x - Math.cos(way + 0.5) * head * 1.15, b.y - Math.sin(way + 0.5) * head * 1.15);
                        c.closePath();
                        c.fill();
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
        // Who is better: more white means white is.
        Rectangle {
            id: bar
            readonly property real score: win.now.end === "mate" ? (win.now.white ? -99 : 99) : win.now.end ? 0 : win.rated.mate ? (win.rated.mate > 0 ? 99 : -99) : (win.rated.score ?? 0) / 100
            // The same curve that turns points into winning chances elsewhere.
            readonly property real share: 1 / (1 + Math.exp(-score * 0.37))
            function toggle(): void {
                win.rating = !win.rating;
                win.rated = {};
                win.save();
            }
            visible: win.rating
            x: board.x - 26
            y: board.y
            width: 18
            height: board.height
            color: "#14272E"
            border.color: "#04161B"
            Accessible.name: "Evaluation " + score
            Rectangle {
                x: 1
                width: 16
                height: Math.round((parent.height - 2) * parent.share)
                y: win.white ? parent.height - 1 - height : 1
                color: "#F2F7F8"
                Behavior on height {
                    NumberAnimation {
                        duration: 250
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
                anchors.bottom: tools.top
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
            Column {
                id: tools
                x: 10
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 10
                width: parent.width - 20
                spacing: 6
                Label {
                    readonly property real points: (win.rated.score ?? 0) / 100
                    visible: win.rating
                    x: 4
                    text: win.now.end ? "" : !win.ratedNow ? "Counting..." : win.rated.mate ? "Mate in " + Math.abs(win.rated.mate) + " for " + (win.rated.mate > 0 ? "white" : "black") : (Math.abs(points) < 0.05 ? "0.0" : (points > 0 ? "+" : "") + points.toFixed(1)) + ", depth " + win.rated.depth
                }
                Press {
                    width: parent.width
                    back: Theme.raised
                    on: win.rating
                    text: win.rating ? "Hide evaluation" : "Show evaluation"
                    onPressed: bar.toggle()
                }
                Press {
                    visible: win.alone
                    width: parent.width
                    back: Theme.raised
                    text: win.white ? "Play as black" : "Play as white"
                    onPressed: {
                        win.white = !win.white;
                        win.fresh();
                    }
                }
            }
        }
        GameOver {
            id: end
            onAgain: win.fresh()
        }
    }
}
