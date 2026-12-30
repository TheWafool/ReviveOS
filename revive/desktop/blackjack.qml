// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-blackjack
import QtQuick
import Quickshell
import "rules/blackjack.js" as Rules

ShellRoot {
    Game {
        id: win

        property var state: Rules.start(Math.random)
        property int turn: 0
        property int bet: 0
        property bool shownOnce: false
        readonly property string phase: turn >= 0 ? state.phase : ""
        readonly property var can: turn >= 0 ? Rules.acts(state) : []
        readonly property int cardWide: Math.max(48, Math.min(92, roomHigh / 6.4))

        function moved(): void {
            // A new object, because QML does not see changes inside the old one.
            state = JSON.parse(JSON.stringify(state));
            turn++;
            keep(state);
        }
        function act(what: string): void {
            if (Rules.act(state, what))
                moved();
        }
        function add(n: int): void {
            if (phase === "paid")
                clear();
            if (phase === "bet" && bet + n <= state.chips)
                bet += n;
        }
        function clear(): void {
            Rules.next(state);
            bet = Math.min(state.bet, state.chips);
            moved();
        }
        function deal(): void {
            if (phase === "paid")
                clear();
            if (Rules.deal(state, bet, Math.random))
                moved();
        }

        game: "blackjack"
        name: "Blackjack"
        implicitWidth: 820
        implicitHeight: 640
        minimumSize: Qt.size(600, 460)
        status: [(turn >= 0 ? state.chips : 0) + " play chips", "Most so far: " + (turn >= 0 ? state.most : 0), "The dealer stands on 17"]
        onFresh: {
            const old = kept;
            end.title = "";
            state = !shownOnce && old?.shoe ? old : Rules.start(Math.random);
            shownOnce = true;
            bet = Math.min(state.bet || 25, state.chips);
            moved();
        }
        onKey: e => {
            const k = e.text.toLowerCase(), what = ({
                    h: "hit",
                    s: "stand",
                    d: "double",
                    p: "split"
                })[k];
            if (what)
                act(what);
            else if (e.key === Qt.Key_Return || e.key === Qt.Key_Space)
                deal();
            else if (e.key === Qt.Key_Up)
                add(25);
            else if (e.key === Qt.Key_Down && phase !== "play" && phase !== "dealer")
                bet = Math.max(5, bet - 25);
            else
                return;
            e.accepted = true;
        }

        // The dealer turns one card after the other.
        Timer {
            running: win.phase === "dealer"
            repeat: true
            interval: 650
            onTriggered: {
                Rules.dealer(win.state);
                win.moved();
                if (win.state.phase === "paid" && win.state.chips < 5) {
                    win.over(false);
                    end.title = "Out of chips";
                    end.lines = ["The most you had: " + win.state.most, "They are only play chips. Take another 1,000"];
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
        // The dealer.
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 14
            spacing: 6
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                readonly property bool open: win.phase === "dealer" || win.phase === "paid"
                text: "Dealer" + (win.turn >= 0 && win.state.dealer.length ? ": " + (open ? Rules.count(win.state.dealer).n : Rules.count(win.state.dealer.slice(0, 1)).n) : "")
                font.weight: Font.DemiBold
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                Repeater {
                    model: win.turn >= 0 ? win.state.dealer : []
                    Card {
                        required property var modelData
                        required property int index
                        wide: win.cardWide
                        card: index === 1 && win.phase === "play" ? null : modelData
                    }
                }
                Item {
                    width: 1
                    height: win.cardWide * 1.4
                }
            }
        }
        // Your hands.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh * 0.4
            spacing: 34
            Repeater {
                model: win.turn >= 0 ? win.state.hands : []
                Column {
                    id: hand
                    required property var modelData
                    required property int index
                    readonly property bool now: win.phase === "play" && win.state.at === index
                    readonly property int step: win.state.hands.length > 2 ? win.cardWide * 0.32 : win.cardWide * 0.5
                    spacing: 6
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: hand.modelData.result ? hand.modelData.result + (hand.modelData.back ? ", " + hand.modelData.back + " back" : "") : ""
                        font.pixelSize: 18
                        font.weight: Font.Bold
                        color: hand.modelData.back > hand.modelData.bet ? "#FFE08A" : Theme.white
                    }
                    Item {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: win.cardWide + (hand.modelData.cards.length - 1) * hand.step
                        height: Math.round(win.cardWide * 1.4)
                        Repeater {
                            model: hand.modelData.cards
                            Card {
                                required property var modelData
                                required property int index
                                x: index * hand.step
                                wide: win.cardWide
                                card: modelData
                            }
                        }
                    }
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Math.max(win.cardWide, about.implicitWidth + 20)
                        height: 28
                        radius: 14
                        color: hand.now ? "#FFC93C" : "#50000000"
                        Label {
                            id: about
                            anchors.centerIn: parent
                            readonly property var n: Rules.count(hand.modelData.cards)
                            text: (n.soft && n.n < 21 ? n.n - 10 + " or " : "") + n.n + ", bet " + hand.modelData.bet
                            color: hand.now ? "#12262D" : Theme.white
                            font.weight: Font.DemiBold
                        }
                    }
                }
            }
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh * 0.5
            visible: win.phase === "bet"
            text: "Choose your bet"
            font.pixelSize: 20
            font.weight: Font.DemiBold
        }
        // Playing.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh - 74
            visible: win.phase === "play" || win.phase === "dealer"
            spacing: 10
            Repeater {
                model: [["hit", "Hit (H)"], ["stand", "Stand (S)"], ["double", "Double (D)"], ["split", "Split (P)"]]
                Press {
                    required property var modelData
                    height: 44
                    back: "#48000000"
                    text: modelData[1]
                    enabled: win.can.includes(modelData[0])
                    opacity: enabled ? 1 : 0.45
                    onPressed: win.act(modelData[0])
                }
            }
        }
        // Betting.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: win.roomHigh - 78
            visible: win.phase === "bet" || win.phase === "paid"
            spacing: 12
            Repeater {
                model: [5, 25, 100, 500]
                Chip {
                    required property int modelData
                    worth: modelData
                    on: win.turn >= 0 && win.bet + modelData <= win.state.chips
                    onPressed: win.add(modelData)
                }
            }
            Press {
                anchors.verticalCenter: parent.verticalCenter
                height: 44
                back: "#48000000"
                text: "Clear"
                onPressed: {
                    if (win.phase === "paid")
                        win.clear();
                    win.bet = 0;
                }
            }
            Press {
                anchors.verticalCenter: parent.verticalCenter
                height: 44
                on: win.bet > 0 && win.turn >= 0 && win.bet <= win.state.chips
                back: "#48000000"
                text: win.bet > 0 ? "Deal for " + win.bet : "Deal"
                onPressed: win.deal()
            }
        }
        GameOver {
            id: end
            onAgain: win.fresh()
        }
    }
}
