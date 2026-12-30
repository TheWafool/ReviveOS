.pragma library
// Blackjack: six decks, the dealer stands on every 17, blackjack pays 3 to 2, up to four hands
// by splitting, split aces get one card each. Play chips only.

var PURSE = 1000;

function shoe(random) {
    var c = [];
    for (var d = 0; d < 6; d++)
        "shcd".split("").forEach(function (s) {
            for (var r = 1; r <= 13; r++)
                c.push({ s: s, r: r });
        });
    for (var i = c.length - 1; i > 0; i--) {
        var k = Math.floor(random() * (i + 1)), t = c[i];
        c[i] = c[k];
        c[k] = t;
    }
    return c;
}
// Points, and whether an ace still counts as 11.
function count(cards) {
    var n = 0, aces = 0;
    cards.forEach(function (c) {
        n += Math.min(10, c.r);
        aces += c.r === 1;
    });
    var soft = aces > 0 && n + 10 <= 21;
    return { n: soft ? n + 10 : n, soft: soft };
}
function start(random) {
    return { chips: PURSE, most: PURSE, shoe: shoe(random), phase: "bet", bet: 0, hands: [], at: 0, dealer: [], last: 0 };
}
function blackjack(cards) { return cards.length === 2 && count(cards).n === 21; }

function deal(g, bet, random) {
    if (g.phase !== "bet" || !(bet > 0) || bet > g.chips)
        return false;
    if (g.shoe.length < 78)
        g.shoe = shoe(random);
    g.bet = bet;
    g.chips -= bet;
    g.hands = [{ cards: [g.shoe.pop()], bet: bet, done: false, split: false, result: "", back: 0 }];
    g.dealer = [g.shoe.pop()];
    g.hands[0].cards.push(g.shoe.pop());
    g.dealer.push(g.shoe.pop());
    g.at = 0;
    g.phase = "play";
    // Nothing is left to decide if one side already has 21.
    if (blackjack(g.hands[0].cards) || blackjack(g.dealer)) {
        g.hands[0].done = true;
        g.phase = "dealer";
    }
    return true;
}
function acts(g) {
    if (g.phase !== "play")
        return [];
    var h = g.hands[g.at], out = ["hit", "stand"];
    if (h.cards.length === 2 && g.chips >= h.bet) {
        out.push("double");
        if (Math.min(10, h.cards[0].r) === Math.min(10, h.cards[1].r) && g.hands.length < 4)
            out.push("split");
    }
    return out;
}
function act(g, what) {
    if (acts(g).indexOf(what) < 0)
        return false;
    var h = g.hands[g.at];
    if (what === "stand") {
        h.done = true;
    } else if (what === "split") {
        g.chips -= h.bet;
        var other = { cards: [h.cards.pop(), g.shoe.pop()], bet: h.bet, done: false, split: true, result: "", back: 0 };
        h.cards.push(g.shoe.pop());
        h.split = true;
        g.hands.splice(g.at + 1, 0, other);
        if (h.cards[0].r === 1)
            h.done = other.done = true;
    } else {
        if (what === "double") {
            g.chips -= h.bet;
            h.bet *= 2;
            h.done = true;
        }
        h.cards.push(g.shoe.pop());
    }
    g.hands.forEach(function (x) {
        if (count(x.cards).n >= 21)
            x.done = true;
    });
    while (g.at < g.hands.length && g.hands[g.at].done)
        g.at++;
    if (g.at >= g.hands.length)
        g.phase = "dealer";
    return true;
}
// One step of the dealer: true while more is to come.
function dealer(g) {
    if (g.phase !== "dealer")
        return false;
    var open = g.hands.some(function (h) { return count(h.cards).n <= 21 && !(blackjack(h.cards) && !h.split); });
    if (open && !blackjack(g.dealer) && count(g.dealer).n < 17) {
        g.dealer.push(g.shoe.pop());
        return true;
    }
    var d = count(g.dealer).n, before = g.chips;
    g.hands.forEach(function (h) {
        var n = count(h.cards).n, mine = blackjack(h.cards) && !h.split, theirs = blackjack(g.dealer);
        if (n > 21)
            h.result = "Too many";
        else if (mine && !theirs)
            h.result = "Blackjack";
        else if (theirs && !mine)
            h.result = "Lost";
        else
            h.result = d > 21 || n > d ? "Won" : n < d ? "Lost" : "Draw";
        h.back = h.result === "Blackjack" ? Math.floor(h.bet * 2.5) : h.result === "Won" ? h.bet * 2 : h.result === "Draw" ? h.bet : 0;
        g.chips += h.back;
    });
    g.last = g.chips - before - g.hands.reduce(function (n, h) { return n + h.bet; }, 0);
    g.most = Math.max(g.most, g.chips);
    g.phase = "paid";
    return false;
}
function next(g) {
    g.phase = "bet";
    g.hands = [];
    g.dealer = [];
}
