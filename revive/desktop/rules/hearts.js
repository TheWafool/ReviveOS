.pragma library
// Hearts for one person (player 0) and three computer players. No points is best.
// A game is { hands, taken, trick, lead, turn, broken, pass, points, total, phase }.
// Phases: "pass" (choose three cards), "play", "scored" (a round is over), "over".

var NAMES = ["You", "Ruth", "Omar", "Ines"];
var LIMIT = 100;

function points(c) { return c.s === "h" ? 1 : c.s === "s" && c.r === 12 ? 13 : 0; }
// Aces are high.
function high(c) { return c.r === 1 ? 14 : c.r; }
function same(a, b) { return a.s === b.s && a.r === b.r; }
function sort(hand) {
    return hand.sort(function (a, b) { return "cdsh".indexOf(a.s) - "cdsh".indexOf(b.s) || high(a) - high(b); });
}

function start(random) {
    return round({ total: [0, 0, 0, 0], number: 0 }, random);
}
function round(g, random) {
    var d = [];
    ["s", "h", "d", "c"].forEach(function (s) {
        for (var r = 1; r <= 13; r++)
            d.push({ id: d.length, s: s, r: r });
    });
    for (var i = 51; i > 0; i--) {
        var j = Math.floor(random() * (i + 1)), t = d[i];
        d[i] = d[j];
        d[j] = t;
    }
    var n = {
        hands: [0, 1, 2, 3].map(function (p) { return sort(d.slice(p * 13, p * 13 + 13)); }),
        taken: [[], [], [], []], trick: [], lead: 0, turn: 0, broken: false,
        // Three cards go left, right, across, and every fourth time nowhere.
        pass: [1, 3, 2, 0][g.number % 4], number: g.number + 1, points: [0, 0, 0, 0], total: g.total.slice(), phase: "pass", got: []
    };
    if (n.pass === 0)
        begin(n);
    return n;
}
function begin(g) {
    g.phase = "play";
    g.lead = g.turn = g.hands.findIndex(function (h) { return h.some(function (c) { return c.s === "c" && c.r === 2; }); });
}

// The three cards a computer player gives away: what is most dangerous.
function give(hand) {
    var count = {};
    hand.forEach(function (c) { count[c.s] = (count[c.s] || 0) + 1; });
    var danger = function (c) {
        if (c.s === "s")
            return c.r === 12 ? (count.s < 5 ? 60 : 5) : high(c) > 12 ? (count.s < 5 ? 50 : 4) : -5;
        return high(c) + (c.s === "h" ? 6 : 0) + (count[c.s] <= 3 ? 8 : 0);
    };
    return hand.slice().sort(function (a, b) { return danger(b) - danger(a); }).slice(0, 3);
}
function swap(g, mine) {
    var out = g.hands.map(function (h, p) { return p === 0 ? mine : give(h); });
    out.forEach(function (cards, p) {
        g.hands[p] = g.hands[p].filter(function (c) { return !cards.some(function (x) { return same(x, c); }); });
    });
    out.forEach(function (cards, p) {
        var to = (p + g.pass) % 4;
        g.hands[to] = sort(g.hands[to].concat(cards));
        if (to === 0)
            g.got = cards.map(function (c) { return c.id; });
    });
    begin(g);
}

// What a player may put down now.
function allowed(g, p) {
    var hand = g.hands[p], first = hand.length === 13;
    if (g.trick.length === 0) {
        if (first)
            return hand.filter(function (c) { return c.s === "c" && c.r === 2; });
        var plain = hand.filter(function (c) { return c.s !== "h"; });
        return g.broken || plain.length === 0 ? hand : plain;
    }
    var follow = hand.filter(function (c) { return c.s === g.trick[0].s; });
    if (follow.length > 0)
        return follow;
    // No points in the first trick, if there is another choice.
    var clean = hand.filter(function (c) { return points(c) === 0; });
    return first && clean.length > 0 ? clean : hand;
}

function play(g, card) {
    var p = g.turn, ok = allowed(g, p).some(function (c) { return same(c, card); });
    if (g.phase !== "play" || g.trick.length === 4 || !ok)
        return false;
    g.hands[p] = g.hands[p].filter(function (c) { return !same(c, card); });
    g.trick.push(Object.assign({ by: p }, card));
    if (card.s === "h")
        g.broken = true;
    g.turn = (p + 1) % 4;
    return true;
}
// Who wins the cards on the table.
function winner(g) {
    return g.trick.reduce(function (a, b) { return b.s === a.s && high(b) > high(a) ? b : a; }).by;
}
// Takes the full trick away. After the last one the round is counted.
function collect(g) {
    var w = winner(g);
    g.taken[w] = g.taken[w].concat(g.trick);
    g.trick = [];
    g.lead = g.turn = w;
    if (g.hands[0].length > 0)
        return;
    g.points = g.taken.map(function (t) { return t.reduce(function (n, c) { return n + points(c); }, 0); });
    // All 26 points: everybody else gets them instead.
    var all = g.points.indexOf(26);
    if (all >= 0)
        g.points = g.points.map(function (_, p) { return p === all ? 0 : 26; });
    g.moon = all;
    g.total = g.total.map(function (n, p) { return n + g.points[p]; });
    var low = Math.min.apply(null, g.total);
    // Goes on while the lowest is shared, so that there is one winner.
    var alone = g.total.filter(function (n) { return n === low; }).length === 1;
    g.phase = Math.max.apply(null, g.total) >= LIMIT && alone ? "over" : "scored";
}

// What a computer player puts down. It only uses what a person at the table would know.
function think(g, p) {
    var can = allowed(g, p), hand = g.hands[p];
    if (can.length === 1)
        return can[0];
    var up = can.slice().sort(function (a, b) { return high(a) - high(b); }), top = up[up.length - 1];
    var seen = g.taken[0].concat(g.taken[1], g.taken[2], g.taken[3], g.trick);
    var queenOut = seen.some(function (c) { return c.s === "s" && c.r === 12; });
    var queenMine = hand.some(function (c) { return c.s === "s" && c.r === 12; });
    // Somebody who has all points so far may be after all 26: then taking a heart is worth it.
    var got = g.taken.map(function (t) { return t.reduce(function (n, c) { return n + points(c); }, 0); });
    var sum = got[0] + got[1] + got[2] + got[3];
    var hunter = sum >= 14 ? got.indexOf(sum) : -1;
    if (g.trick.length === 0) {
        var score = function (c) {
            var gone = seen.filter(function (x) { return x.s === c.s; }).length + hand.filter(function (x) { return x.s === c.s; }).length;
            var above = 14 - high(c) - seen.concat(hand).filter(function (x) { return x.s === c.s && high(x) > high(c); }).length;
            var v = above * 3 - gone * 1.2 - high(c) * 0.4;
            // Low spades drive the queen out.
            if (c.s === "s")
                v += queenOut ? 0 : queenMine ? -12 : high(c) < 12 ? 7 : -40;
            return v - (above === 0 && gone > 8 ? 10 : 0);
        };
        return can.slice().sort(function (a, b) { return score(b) - score(a); })[0];
    }
    var led = g.trick[0].s, best = g.trick.reduce(function (a, b) { return b.s === led && high(b) > high(a) ? b : a; });
    var worth = g.trick.reduce(function (n, c) { return n + points(c); }, 0), last = g.trick.length === 3;
    if (can[0].s !== led) {
        // Free to throw anything away: the queen, high spades while she is out there, hearts, high cards.
        var throwing = function (c) {
            if (c.s === "s" && c.r === 12)
                return hunter === best.by ? -50 : 100;
            if (c.s === "h" && hunter >= 0 && hunter === best.by)
                return -20;
            return (c.s === "s" && high(c) > 12 && !queenOut ? 60 : 0) + (c.s === "h" ? 20 : 0) + high(c);
        };
        return can.slice().sort(function (a, b) { return throwing(b) - throwing(a); })[0];
    }
    var under = up.filter(function (c) { return high(c) < high(best); });
    if (hunter >= 0 && hunter !== p && worth > 0 && worth < 5 && high(top) > high(best))
        return top;
    if (led === "s") {
        var q = can.find(function (c) { return c.r === 12; });
        if (q && high(best) > 12)
            return q;
        under = under.filter(function (c) { return c.r !== 12; });
        if (under.length === 0) {
            var safe = up.filter(function (c) { return c.r !== 12; });
            if (safe.length > 0)
                return last && worth === 0 ? safe[safe.length - 1] : safe[0];
        }
    }
    if (last && worth === 0 && !(top.s === "s" && top.r === 12))
        return top;
    // Just below what is there, else as low as possible.
    return under.length > 0 ? under[under.length - 1] : last ? up.filter(function (c) { return points(c) < 13; }).pop() || top : up[0];
}
