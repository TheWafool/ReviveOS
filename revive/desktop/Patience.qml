import QtQuick
import Quickshell
import "rules/patience.js" as Rules

// The table for Solitaire, FreeCell and Spider.
Game {
    id: win

    required property var rules
    property var state: rules.deal(level, Math.random)
    property var past: []
    property int seconds: 0
    property bool done: false
    // Cards in the hand: { pile, index, ids, dx, dy, x, y, keys }.
    property var hand: null
    // Shown by a hint: [pile, index, to].
    property var tip: null
    // For the keyboard: the pile, and how many cards from its end.
    property int column: -1
    property int depth: 0

    readonly property real gap: 0.12
    readonly property int cardWide: Math.max(40, Math.floor(Math.min((roomWide - 28) / (rules.wide + (rules.wide - 1) * gap), roomHigh / (rules.high * 1.4 + 0.2))))
    readonly property int cardHigh: Math.round(cardWide * 1.4)
    readonly property int left: Math.round((roomWide - cardWide * (rules.wide + (rules.wide - 1) * gap)) / 2)
    // The pictures are drawn again a moment after the size changed, not at every step.
    property int drawn: cardWide
    onCardWideChanged: again.restart()

    function placeX(p: int): real {
        return left + rules.places[p].x * cardWide * (1 + gap);
    }
    function placeY(p: int): real {
        return 14 + rules.places[p].y * (cardHigh + 6);
    }
    // Steps between the cards of a pile, smaller when there are many.
    function steps(p: int): var {
        const kind = rules.places[p].kind, pile = state.piles[p];
        if (kind === "waste")
            return [0, 0];
        if (kind !== "table")
            return [0, 0];
        const up = pile.filter(c => c.up).length, room = roomHigh - placeY(p) - cardHigh - 10;
        const want = up * 0.27 * cardHigh + (pile.length - up) * 0.11 * cardHigh, k = Math.min(1, room / Math.max(1, want));
        return [0.27 * cardHigh * k, 0.11 * cardHigh * k];
    }
    // Where every card is now: id -> { x, y, z, up, pile, index }.
    readonly property var spots: {
        const out = [];
        state.piles.forEach((pile, p) => {
            const x = placeX(p), kind = rules.places[p].kind, s = steps(p);
            let y = placeY(p);
            pile.forEach((c, i) => {
                // The last three cards of the waste lie side by side.
                const side = kind === "waste" ? Math.max(0, i - Math.max(0, pile.length - Math.min(3, state.turn))) * cardWide * 0.24 : 0;
                out[c.id] = {
                    x: x + side,
                    y: y,
                    z: i + (kind === "table" ? 0 : 200),
                    up: c.up,
                    pile: p,
                    index: i,
                    name: c.s + c.r
                };
                y += c.up ? s[0] : s[1];
            });
        });
        return out;
    }

    function begin(number = 0): void {
        state = rules.deal(level, Math.random, number);
        past = [];
        seconds = 0;
        done = false;
        hand = tip = null;
        column = -1;
        end.title = "";
        keep(null);
    }
    // Runs a change, and remembers what was before it if it did something.
    function change(what: var): bool {
        const before = JSON.stringify(state), next = JSON.parse(before);
        if (!what(next))
            return false;
        past = [...past.slice(-500), before];
        state = next;
        tip = null;
        keep({
            level: level,
            state: next,
            seconds: seconds
        });
        if (Rules.won(rules, next) && !done) {
            done = true;
            over(true, seconds);
            end.lines = ["Your time: " + time(seconds) + ", in " + next.moves + " moves", result.won + " of " + result.played + " games won, best time " + time(result.best)];
            won.restart();
        }
        return true;
    }
    function move(from: int, index: int, to: int): bool {
        return change(g => Rules.move(rules, g, from, index, to));
    }
    function stock(): void {
        change(g => Rules.press(rules, g));
    }
    function send(pile: int, index: int): void {
        const to = Rules.best(rules, state, pile, index);
        if (to >= 0)
            move(pile, index, to);
    }
    function back(): void {
        if (past.length === 0 || done)
            return;
        state = JSON.parse(past[past.length - 1]);
        past = past.slice(0, -1);
        hand = tip = null;
    }
    function hint(): void {
        tip = Rules.hint(rules, state) ?? [-2];
        tipOff.restart();
    }
    // The pile the cards in the hand are over, if they may go there.
    function under(): int {
        const cards = state.piles[hand.pile].slice(hand.index);
        let best = -1, most = cardWide * cardHigh * 0.08;
        for (let p = 0; p < rules.places.length; p++) {
            const pile = state.piles[p], s = pile.length > 0 ? spots[pile[pile.length - 1].id] : {
                x: placeX(p),
                y: placeY(p)
            };
            const area = Math.max(0, cardWide - Math.abs(s.x - hand.x)) * Math.max(0, cardHigh - Math.abs(s.y - hand.y));
            if (p !== hand.pile && area > most && rules.drop(state, cards, hand.pile, p)) {
                most = area;
                best = p;
            }
        }
        return best;
    }

    game: rules.key
    name: rules.name
    levels: rules.levels
    hasUndo: true
    canUndo: past.length > 0 && !done
    implicitWidth: 112 * rules.wide + 40
    implicitHeight: 640
    minimumSize: Qt.size(520, 420)
    status: [time(seconds), state.moves + (state.moves === 1 ? " move" : " moves"), ...(state.number ? ["Deal " + state.number] : []), tip && tip[0] === -2 ? "No move left. Undo or start a new game" : "H shows a hint"]
    onUndo: back()
    onFresh: {
        // At the start: the game that was open last. Later: a new one, and the old one counts.
        const old = kept;
        if (!shownOnce && old?.state?.piles?.length === rules.places.length && (levels.length === 0 || old.level === level)) {
            state = old.state;
            seconds = old.seconds ?? 0;
        } else {
            if (state.moves > 0 && !done)
                over(false);
            begin();
        }
        shownOnce = true;
    }
    property bool shownOnce: false

    onKey: e => {
        const n = rules.places.length;
        const pile = () => state.piles[column] ?? [];
        // How many cards of the pile can be picked up at most.
        const most = () => {
            let k = 0;
            while (k < pile().length && rules.take(state, column, pile().length - 1 - k))
                k++;
            return Math.max(1, k);
        };
        const side = step => {
            let c = column < 0 ? (step > 0 ? rules.places.findIndex(p => p.kind === "table") - 1 : 0) : column;
            column = (c + step + n) % n;
            depth = 0;
        };
        if (e.key === Qt.Key_H)
            hint();
        else if (e.key === Qt.Key_D)
            stock();
        else if (e.key === Qt.Key_Right || e.key === Qt.Key_Tab)
            side(1);
        else if (e.key === Qt.Key_Left || e.key === Qt.Key_Backtab)
            side(-1);
        else if (e.key === Qt.Key_Up && column >= 0)
            depth = Math.min(depth + 1, most() - 1);
        else if (e.key === Qt.Key_Down && column >= 0)
            depth = Math.max(0, depth - 1);
        else if (e.key === Qt.Key_Escape)
            hand = null;
        else if (e.key === Qt.Key_Return && column >= 0)
            send(column, pile().length - 1 - depth);
        else if (e.key === Qt.Key_Space && column >= 0) {
            const index = pile().length - 1 - depth;
            if (hand) {
                const h = hand;
                hand = null;
                move(h.pile, h.index, column);
            } else if (rules.places[column].kind === "stock")
                stock();
            else if (rules.take(state, column, index))
                hand = {
                    pile: column,
                    index: index,
                    keys: true
                };
        } else
            return;
        e.accepted = true;
    }

    Timer {
        id: again
        interval: 200
        onTriggered: win.drawn = win.cardWide
    }
    Timer {
        id: tipOff
        interval: 1800
        onTriggered: win.tip = null
    }
    Timer {
        id: won
        interval: 900
        onTriggered: end.title = "You won"
    }
    Timer {
        running: !win.done && win.state.moves > 0 && win.backingWindowVisible
        repeat: true
        interval: 1000
        onTriggered: win.seconds++
    }
    // When only putting away is left, it happens by itself.
    Timer {
        running: !win.done && !win.hand && win.rules.ready(win.state)
        repeat: true
        interval: 110
        onTriggered: {
            const m = Rules.putAway(win.rules, win.state);
            if (m)
                win.move(m[0], m[1], m[2]);
        }
    }

    // The table: cloth, lit from above.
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
    Repeater {
        model: win.rules.places.length
        Image {
            required property int index
            readonly property string kind: win.rules.places[index].kind
            readonly property bool chosen: win.column === index && (win.state.piles[index]?.length ?? 0) === 0
            x: win.placeX(index)
            y: win.placeY(index)
            width: win.cardWide
            height: win.cardHigh
            visible: kind !== "waste"
            source: "games/cards/place.svg"
            sourceSize: Qt.size(win.drawn, Math.round(win.drawn * 1.4))
            Rectangle {
                visible: parent.chosen || (win.tip !== null && (win.tip[2] === parent.index || (win.tip[0] === -1 && parent.index === 0)) && (win.state.piles[parent.index]?.length ?? 0) === 0)
                anchors.fill: parent
                radius: width * 0.07
                color: "transparent"
                border.width: 3
                border.color: "#FFE08A"
            }
            Label {
                visible: parent.kind === "stock" && win.state.turn !== undefined
                anchors.centerIn: parent
                text: "↻"
                color: "#90FFFFFF"
                font.pixelSize: parent.width * 0.5
            }
            MouseArea {
                anchors.fill: parent
                onClicked: if (parent.kind === "stock")
                    win.stock()
            }
        }
    }
    Repeater {
        model: win.spots.length
        Image {
            id: card
            required property int index
            readonly property var spot: win.spots[index]
            readonly property bool held: win.hand !== null && spot.pile === win.hand.pile && spot.index >= win.hand.index
            readonly property bool dragged: held && !win.hand.keys
            // Lit: chosen with the keys, or part of a hint.
            readonly property bool lit: (held && !dragged) || (win.column === spot.pile && spot.index >= (win.state.piles[spot.pile]?.length ?? 0) - 1 - win.depth) || (win.tip !== null && ((win.tip[0] === spot.pile && spot.index >= win.tip[1]) || (win.tip[2] === spot.pile && spot.index === win.state.piles[spot.pile].length - 1) || (win.tip[0] === -1 && spot.pile === 0)))
            x: dragged ? win.hand.x : spot.x
            y: dragged ? win.hand.y + (spot.index - win.hand.index) * Math.max(16, win.steps(spot.pile)[0]) : spot.y
            z: dragged ? 1000 + spot.index : travel.running ? 500 + spot.z : spot.z
            width: win.cardWide
            height: win.cardHigh
            // Only the top cards of closed piles can be seen, so only they are drawn.
            visible: win.rules.places[spot.pile].kind === "table" || spot.index >= win.state.piles[spot.pile].length - 4 || travel.running
            source: "games/cards/" + (spot.up ? spot.name : "back") + ".svg"
            sourceSize: Qt.size(win.drawn, Math.round(win.drawn * 1.4))
            Accessible.role: Accessible.Button
            Accessible.name: spot.up ? ["Ace", "2", "3", "4", "5", "6", "7", "8", "9", "10", "Jack", "Queen", "King"][parseInt(spot.name.slice(1)) - 1] + " of " + ({
                    s: "spades",
                    h: "hearts",
                    d: "diamonds",
                    c: "clubs"
                })[spot.name[0]] : "Closed card"

            Behavior on x {
                enabled: !card.dragged && win.ready
                NumberAnimation {
                    id: travel
                    duration: 140
                    easing.type: Easing.OutQuad
                }
            }
            Behavior on y {
                enabled: !card.dragged && win.ready
                NumberAnimation {
                    duration: 140
                    easing.type: Easing.OutQuad
                }
            }
            Rectangle {
                visible: card.lit
                anchors.fill: parent
                radius: width * 0.07
                color: "#30FFE08A"
                border.width: 3
                border.color: "#FFC93C"
            }
            MouseArea {
                property point from
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPressed: e => {
                    from = Qt.point(e.x, e.y);
                    win.column = -1;
                }
                onPositionChanged: e => {
                    if (!(pressedButtons & Qt.LeftButton))
                        return;
                    if (!win.hand) {
                        if (Math.abs(e.x - from.x) + Math.abs(e.y - from.y) < 6 || win.done || !win.rules.take(win.state, card.spot.pile, card.spot.index))
                            return;
                        win.hand = {
                            pile: card.spot.pile,
                            index: card.spot.index
                        };
                    }
                    const p = mapToItem(card.parent, e.x, e.y);
                    win.hand = {
                        pile: win.hand.pile,
                        index: win.hand.index,
                        x: p.x - from.x,
                        y: p.y - from.y
                    };
                }
                onReleased: {
                    if (!win.hand || win.hand.keys)
                        return;
                    const h = win.hand, to = win.under();
                    win.hand = null;
                    if (to >= 0)
                        win.move(h.pile, h.index, to);
                }
                onCanceled: win.hand = null
                onClicked: e => {
                    if (win.rules.places[card.spot.pile].kind === "stock")
                        win.stock();
                    else if (e.button === Qt.RightButton)
                        win.send(card.spot.pile, card.spot.index);
                }
                onDoubleClicked: if (win.rules.places[card.spot.pile].kind !== "stock")
                    win.send(card.spot.pile, card.spot.index)
                else
                    win.stock()
            }
        }
    }
    GameOver {
        id: end
        z: 3000
        onAgain: win.begin()
    }
}
