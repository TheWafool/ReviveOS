// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-poker
import QtQuick
import Quickshell
import "rules/poker.js" as Rules

ShellRoot {
    Game {
        id: win

        property var state: Rules.start(Math.random)
        property int turn: 0
        property int to: 0
        property bool shownOnce: false
        readonly property string phase: turn >= 0 ? state.phase : ""
        readonly property bool mine: phase === "bet" && turn >= 0 && state.turn === 0
        readonly property var can: mine ? Rules.options(state) : ({
                call: 0,
                raise: false,
                min: 0,
                max: 0
            })
        readonly property int cardWide: Math.max(44, Math.min(78, Math.min(roomHigh / 7.2, roomWide / 11)))

        function moved(): void {
            // A new object, because QML does not see changes inside the old one.
            state = JSON.parse(JSON.stringify(state));
            turn++;
            keep(state);
            to = mine ? can.min : 0;
        }
        function act(what: string, n = 0): void {
            if (mine && (what !== "raise" || can.raise) && Rules.act(state, what, n))
                moved();
        }
        function part(share: real): int {
            const all = Rules.pot(state) + can.call;
            return Math.max(can.min, Math.min(can.max, Math.round((state.high + all * share) / 10) * 10));
        }
        function next(): void {
            if (phase !== "done")
                return;
            Rules.deal(state, Math.random);
            moved();
        }

        game: "poker"
        name: "Poker"
        implicitWidth: 900
        implicitHeight: 680
        minimumSize: Qt.size(640, 500)
        status: ["Texas Hold'em, play chips only", "Hand " + (turn >= 0 ? state.number : 1), "Blinds " + (turn >= 0 ? state.blind / 2 + " and " + state.blind : "")]
        onFresh: {
            const old = kept;
            end.title = "";
            state = !shownOnce && old?.seats?.length === 5 && old.phase !== "over" ? old : Rules.start(Math.random);
            shownOnce = true;
            moved();
        }
        onKey: e => {
            const k = e.text.toLowerCase();
            if (k === "f")
                act("fold");
            else if (k === "c")
                act("call");
            else if (k === "r")
                act("raise", to);
            else if (k === "a")
                act("raise", can.max);
            else if (e.key === Qt.Key_Up && can.raise)
                to = Math.min(can.max, to + state.blind);
            else if (e.key === Qt.Key_Down && can.raise)
                to = Math.max(can.min, to - state.blind);
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Space)
                next();
            else
                return;
            e.accepted = true;
        }

        Timer {
            readonly property bool others: win.phase === "bet" && win.turn >= 0 && win.state.turn > 0
            running: (others || win.phase === "turn") && end.title === ""
            repeat: true
            // Quicker once you are out of the hand.
            interval: win.turn >= 0 && win.state.seats[0].folded ? 350 : 850
            onTriggered: {
                if (win.state.phase === "turn")
                    Rules.turn(win.state);
                else
                    Rules.act(win.state, ...Rules.think(win.state, Math.random));
                win.moved();
                if (win.state.phase === "over")
                    last.restart();
            }
        }
        Timer {
            id: last
            interval: 2200
            onTriggered: {
                const place = win.state.seats[0].place;
                win.over(place === 1);
                end.title = place === 1 ? "You won all the chips" : "You are out";
                end.lines = [...(place === 1 ? [] : ["Place " + place + " of 5"]), "After " + win.state.number + " hands", win.result.won + " of " + win.result.played + " games won"];
            }
        }

        // The table.
        Rectangle {
            anchors.fill: parent
            color: "#0B2A32"
        }
        Rectangle {
            x: win.roomWide * 0.09
            y: win.roomHigh * 0.13
            width: win.roomWide * 0.82
            height: win.roomHigh * 0.56
            radius: height / 2
            color: "#5B3A24"
            border.color: "#1C0F07"
            Rectangle {
                anchors.fill: parent
                anchors.margins: 12
                radius: height / 2
                border.width: 2
                border.color: "#0B3B35"
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: "#1D7F70"
                    }
                    GradientStop {
                        position: 1
                        color: "#0D5047"
                    }
                }
            }
        }
        // The five cards everybody shares.
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh * 0.41 - win.cardWide * 0.7 - 30
            spacing: 8
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: "Pot " + (win.turn >= 0 ? Rules.pot(win.state) : 0)
                font.pixelSize: 18
                font.weight: Font.Bold
            }
            Row {
                spacing: 7
                Repeater {
                    model: 5
                    Item {
                        id: place
                        required property int index
                        readonly property var card: win.turn >= 0 ? win.state.table[index] ?? null : null
                        width: win.cardWide
                        height: Math.round(win.cardWide * 1.4)
                        Rectangle {
                            visible: !place.card
                            anchors.fill: parent
                            radius: 5
                            color: "#20000000"
                            border.color: "#40FFFFFF"
                        }
                        Card {
                            visible: !!place.card
                            wide: win.cardWide
                            card: place.card
                        }
                    }
                }
            }
        }
        // The players: you at the bottom, the others around the table.
        Repeater {
            model: 5
            Item {
                id: seat
                required property int index
                readonly property var who: win.turn >= 0 ? win.state.seats[index] : null
                readonly property bool own: index === 0
                readonly property bool open: own || (win.turn >= 0 && win.state.shown && !who.folded)
                readonly property bool now: win.turn >= 0 && win.state.turn === index && win.phase === "bet"
                readonly property int small: own ? win.cardWide : Math.round(win.cardWide * 0.74)
                readonly property var spot: [[0.5, 0], [0.105, 0.44], [0.29, 0.02], [0.71, 0.02], [0.895, 0.44]][index]
                width: 148
                height: small * 1.4 + 50
                x: Math.max(6, Math.min(win.roomWide - width - 6, win.roomWide * spot[0] - width / 2))
                y: own ? win.roomHigh * 0.69 - small * 1.4 + 18 : win.roomHigh * spot[1]
                opacity: who.out || who.folded ? 0.45 : 1
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: seat.own ? 5 : -seat.small * 0.35
                    visible: !seat.who.out && !(seat.who.folded && !seat.own)
                    Repeater {
                        model: seat.who.cards
                        Card {
                            required property var modelData
                            wide: seat.small
                            card: seat.open ? modelData : null
                        }
                    }
                }
                Rectangle {
                    y: seat.small * 1.4 - 8
                    width: parent.width
                    height: 52
                    radius: 8
                    color: seat.who.won > 0 && (win.phase === "done" || win.phase === "over") ? "#8A5A12" : "#F0143038"
                    border.width: seat.now ? 3 : 1
                    border.color: seat.now ? "#FFC93C" : "#4F8591"
                    Label {
                        x: 10
                        y: 5
                        height: 21
                        text: Rules.NAMES[seat.index]
                        font.weight: Font.DemiBold
                    }
                    Label {
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        y: 5
                        height: 21
                        text: seat.who.chips
                        font.weight: Font.DemiBold
                        color: "#FFE08A"
                    }
                    Label {
                        x: 10
                        y: 26
                        width: parent.width - 20
                        height: 21
                        elide: Text.ElideRight
                        color: Theme.mist
                        text: seat.who.won > 0 && win.phase !== "bet" ? "Wins " + seat.who.won + (seat.who.said && win.state.shown ? ", " + seat.who.said.toLowerCase() : "") : seat.who.said
                        font.pixelSize: 13
                    }
                    // The dealer's button.
                    Rectangle {
                        visible: win.turn >= 0 && win.state.dealer === seat.index
                        x: parent.width - 14
                        y: -12
                        width: 24
                        height: 24
                        radius: 12
                        color: "#F5F8F8"
                        border.color: "#12262D"
                        Label {
                            anchors.centerIn: parent
                            text: "D"
                            color: "#12262D"
                            font.weight: Font.Bold
                            font.pixelSize: 13
                        }
                    }
                }
                // What was bet in this round.
                Rectangle {
                    visible: seat.who.bet > 0
                    readonly property bool side: seat.index === 1 || seat.index === 4
                    x: seat.index === 1 ? parent.width + 8 : seat.index === 4 ? -width - 8 : seat.own ? parent.width + 12 : (parent.width - width) / 2
                    y: side || seat.own ? seat.small * 1.4 + 4 : parent.height + 4
                    width: stake.implicitWidth + 20
                    height: 24
                    radius: 12
                    color: "#C23B3B"
                    border.width: 2
                    border.color: "#F3F8F9"
                    Label {
                        id: stake
                        anchors.centerIn: parent
                        text: seat.who.bet
                        font.weight: Font.Bold
                        font.pixelSize: 13
                    }
                }
            }
        }
        // What you can do.
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh - height - 10
            spacing: 8
            Row {
                id: amounts
                anchors.horizontalCenter: parent.horizontalCenter
                visible: win.mine && win.can.raise
                spacing: 8
                Repeater {
                    model: [["Half the pot", 0.5], ["The pot", 1], ["All in", 99]]
                    Press {
                        required property var modelData
                        height: 32
                        text: modelData[0]
                        back: "#48000000"
                        onPressed: win.to = win.part(modelData[1])
                    }
                }
                // Drag for any amount.
                Rectangle {
                    id: slide
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property real share: win.can.max > win.can.min ? (win.to - win.can.min) / (win.can.max - win.can.min) : 1
                    width: Math.min(220, win.roomWide * 0.26)
                    height: 8
                    radius: 4
                    color: "#60000000"
                    border.color: "#4F8591"
                    Rectangle {
                        width: parent.width * slide.share
                        height: parent.height
                        radius: 4
                        color: "#1FB6C8"
                    }
                    Rectangle {
                        x: (parent.width - width) * slide.share
                        y: -6
                        width: 20
                        height: 20
                        radius: 10
                        color: "#F3F8F9"
                        border.color: "#12262D"
                    }
                    MouseArea {
                        anchors.fill: parent
                        anchors.margins: -12
                        function set(x: real): void {
                            const share = Math.max(0, Math.min(1, (x - 22) / (slide.width - 20)));
                            win.to = share === 1 ? win.can.max : Math.round((win.can.min + share * (win.can.max - win.can.min)) / 10) * 10;
                        }
                        onPressed: e => set(e.x)
                        onPositionChanged: e => set(e.x)
                    }
                }
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: win.mine
                spacing: 10
                Press {
                    height: 44
                    back: "#48000000"
                    text: "Fold (F)"
                    onPressed: win.act("fold")
                }
                Press {
                    height: 44
                    back: "#48000000"
                    text: win.can.call > 0 ? "Call " + win.can.call + " (C)" : "Check (C)"
                    onPressed: win.act("call")
                }
                Press {
                    height: 44
                    visible: win.can.raise
                    on: true
                    text: (win.turn >= 0 && win.state.high > 0 ? "Raise to " : "Bet ") + win.to + " (R)"
                    onPressed: win.act("raise", win.to)
                }
            }
            Press {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: win.phase === "done"
                height: 44
                on: true
                text: "Next hand"
                onPressed: win.next()
            }
        }
        GameOver {
            id: end
            onAgain: win.fresh()
        }
    }
}
