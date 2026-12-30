// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-hearts
import QtQuick
import Quickshell
import "rules/hearts.js" as Rules

ShellRoot {
    Game {
        id: win

        property var state: Rules.start(Math.random)
        // Changes with every move, so that everything looks again.
        property int turn: 0
        property var chosen: []
        property int at: -1
        property bool shownOnce: false
        readonly property int cardWide: Math.max(52, Math.min(96, Math.floor(Math.min(roomWide / 8.6, roomHigh / 5.6))))
        readonly property int cardHigh: Math.round(cardWide * 1.4)
        readonly property var hand: turn >= 0 ? state.hands[0] : []
        readonly property bool passing: turn >= 0 && state.phase === "pass"
        readonly property bool mine: turn >= 0 && state.phase === "play" && state.turn === 0 && state.trick.length < 4
        readonly property var can: mine ? Rules.allowed(state, 0) : []

        function moved(): void {
            // A new object, because QML does not see changes inside the old one.
            state = JSON.parse(JSON.stringify(state));
            turn++;
            at = -1;
            keep(state);
            if (state.phase === "scored" || state.phase === "over")
                counted.restart();
        }
        function press(c: var): void {
            if (passing) {
                const i = chosen.indexOf(c.id);
                if (i >= 0)
                    chosen = chosen.filter(x => x !== c.id);
                else if (chosen.length < 3)
                    chosen = [...chosen, c.id];
            } else if (mine) {
                state.got = [];
                if (Rules.play(state, c))
                    moved();
            }
        }
        function pass(): void {
            if (chosen.length !== 3)
                return;
            Rules.swap(state, hand.filter(c => chosen.includes(c.id)));
            chosen = [];
            moved();
        }
        function next(): void {
            end.title = "";
            state = state.phase === "over" ? Rules.start(Math.random) : Rules.round(state, Math.random);
            moved();
        }

        game: "hearts"
        name: "Hearts"
        implicitWidth: 820
        implicitHeight: 640
        minimumSize: Qt.size(560, 460)
        status: Rules.NAMES.map((n, p) => n + " " + (turn >= 0 ? state.total[p] : 0))
        onFresh: {
            const old = kept;
            end.title = "";
            chosen = [];
            state = !shownOnce && old?.hands?.length === 4 ? old : Rules.start(Math.random);
            shownOnce = true;
            moved();
        }
        onKey: e => {
            if (e.key === Qt.Key_Left)
                at = at < 0 ? hand.length - 1 : Math.max(0, at - 1);
            else if (e.key === Qt.Key_Right)
                at = Math.min(hand.length - 1, at + 1);
            else if ((e.key === Qt.Key_Space || e.key === Qt.Key_Return) && at >= 0)
                press(hand[at]);
            else if (e.key === Qt.Key_P)
                pass();
            else
                return;
            e.accepted = true;
        }

        // The others think for a moment, and a full trick can be seen before it goes.
        Timer {
            running: win.turn >= 0 && win.state.phase === "play" && (win.state.trick.length === 4 || win.state.turn !== 0) && end.title === ""
            repeat: true
            interval: win.state.trick.length === 4 ? 1100 : 480
            onTriggered: {
                if (win.state.trick.length === 4)
                    Rules.collect(win.state);
                else
                    Rules.play(win.state, Rules.think(win.state, win.state.turn));
                win.moved();
            }
        }
        Timer {
            id: counted
            interval: 500
            onTriggered: {
                const s = win.state, table = Rules.NAMES.map((n, p) => n + ": " + s.total[p] + " (+" + s.points[p] + ")");
                if (s.phase === "over") {
                    const first = s.total.indexOf(Math.min(...s.total));
                    win.over(first === 0, s.total[0]);
                    end.title = first === 0 ? "You won" : Rules.NAMES[first] + " won";
                    end.button = "Play again";
                    end.lines = [...table, win.result.won + " of " + win.result.played + " games won"];
                } else {
                    end.title = s.moon >= 0 ? (s.moon === 0 ? "You took" : Rules.NAMES[s.moon] + " took") + " all 26 points" : "Round " + s.number;
                    end.button = "Next round";
                    end.lines = [...(s.moon >= 0 ? ["So everybody else gets them"] : []), ...table];
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#1A7466"
                }
                GradientStop {
                    position: 1
                    color: "#0A463F"
                }
            }
        }
        // The other three, with the backs of their cards.
        Repeater {
            model: [1, 2, 3]
            Item {
                id: seat
                required property int modelData
                readonly property int count: win.turn >= 0 ? win.state.hands[modelData].length : 0
                readonly property int points: win.turn >= 0 ? win.state.taken[modelData].reduce((n, c) => n + Rules.points(c), 0) : 0
                readonly property int back: Math.round(win.cardWide * 0.62)
                readonly property bool flat: modelData === 2
                width: flat ? back + 12 * 14 : back
                height: flat ? back * 1.4 : back * 1.4 + 12 * 11
                x: modelData === 1 ? 14 : modelData === 3 ? win.roomWide - width - 14 : (win.roomWide - width) / 2
                y: flat ? 34 : (win.roomHigh - win.cardHigh - height) / 2 - 6
                Repeater {
                    model: seat.count
                    Image {
                        required property int index
                        x: seat.flat ? index * 14 + (13 - seat.count) * 7 : 0
                        y: seat.flat ? 0 : index * 11 + (13 - seat.count) * 5.5
                        width: seat.back
                        height: Math.round(seat.back * 1.4)
                        source: "games/cards/back.svg"
                        sourceSize: Qt.size(seat.back, Math.round(seat.back * 1.4))
                    }
                }
                Label {
                    y: -26
                    x: seat.modelData === 3 ? parent.width - width : seat.flat ? (parent.width - width) / 2 : 0
                    height: 22
                    text: Rules.NAMES[seat.modelData] + (seat.points > 0 ? ", " + seat.points : "")
                    font.weight: win.turn >= 0 && win.state.phase === "play" && win.state.turn === seat.modelData ? Font.Bold : Font.Medium
                    color: win.turn >= 0 && win.state.phase === "play" && win.state.turn === seat.modelData ? "#FFE08A" : Theme.white
                }
            }
        }
        // The cards on the table.
        Repeater {
            model: win.turn >= 0 ? win.state.trick : []
            Image {
                required property var modelData
                readonly property var off: [[0, 0.62], [-0.85, 0], [0, -0.62], [0.85, 0]][modelData.by]
                x: (win.roomWide - width) / 2 + off[0] * width
                // Halfway between the player across and your own cards.
                y: (34 + win.cardWide * 0.87 + win.roomHigh - win.cardHigh - 28 - height) / 2 + off[1] * height * 0.52
                width: win.cardWide
                height: win.cardHigh
                source: "games/cards/" + modelData.s + modelData.r + ".svg"
                sourceSize: Qt.size(width, height)
                Rectangle {
                    visible: win.turn >= 0 && win.state.trick.length === 4 && Rules.winner(win.state) === parent.modelData.by
                    anchors.fill: parent
                    radius: width * 0.07
                    color: "transparent"
                    border.width: 3
                    border.color: "#FFC93C"
                }
            }
        }
        // What to do.
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.passing ? win.roomHigh * 0.38 : win.roomHigh - win.cardHigh - 58
            spacing: 12
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: text !== ""
                text: win.passing ? "Choose three cards for " + Rules.NAMES[win.state.pass] : win.mine && win.state.hands[0].length === 13 && win.state.trick.length === 0 ? "You have the two of clubs. It comes first" : win.mine && win.state.trick.length === 0 ? "You start" : ""
                font.pixelSize: win.passing ? 18 : Theme.text
                font.weight: Font.DemiBold
            }
            Press {
                visible: win.passing
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Pass " + ["", "left", "across", "right"][win.state.pass]
                on: win.chosen.length === 3
                back: "#30000000"
                opacity: win.chosen.length === 3 ? 1 : 0.6
                onPressed: win.pass()
            }
        }
        // Your cards.
        Repeater {
            model: win.hand
            Image {
                id: card
                required property var modelData
                required property int index
                readonly property bool fits: win.passing || win.can.some(c => c.id === modelData.id)
                readonly property bool up: win.chosen.includes(modelData.id) || win.at === index || (mouse.containsMouse && fits)
                readonly property real step: Math.min(win.cardWide * 0.62, (win.roomWide - 40 - win.cardWide) / Math.max(1, win.hand.length - 1))
                x: (win.roomWide - win.cardWide - step * (win.hand.length - 1)) / 2 + index * step
                y: win.roomHigh - height - 12 - (up ? 16 : 0)
                width: win.cardWide
                height: win.cardHigh
                source: "games/cards/" + modelData.s + modelData.r + ".svg"
                sourceSize: Qt.size(width, height)
                Accessible.role: Accessible.Button
                Accessible.name: modelData.s + modelData.r
                // Not allowed now, or just received.
                Rectangle {
                    visible: (win.mine && !card.fits) || (win.turn >= 0 && (win.state.got ?? []).includes(card.modelData.id)) || win.at === card.index
                    anchors.fill: parent
                    radius: width * 0.07
                    color: win.mine && !card.fits ? "#70092A26" : "#28FFC93C"
                    border.width: win.mine && !card.fits ? 0 : 3
                    border.color: "#FFC93C"
                }
                MouseArea {
                    id: mouse
                    anchors.fill: parent
                    // Stays under the mouse while the card goes up.
                    anchors.bottomMargin: card.up ? -16 : 0
                    hoverEnabled: true
                    onClicked: win.press(card.modelData)
                }
            }
        }
        GameOver {
            id: end
            onAgain: win.next()
        }
    }
}
