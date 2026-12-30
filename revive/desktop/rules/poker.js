.pragma library
// Texas Hold'em without a limit: you and four computer players, 1,000 play chips each. Whoever
// has all of them wins. The blinds grow, so that every game ends.

var NAMES = ["You", "Ruth", "Omar", "Ines", "Kofi"];
var CHIPS = 1000;
var KINDS = ["High card", "One pair", "Two pairs", "Three of a kind", "Straight", "Flush", "Full house", "Four of a kind", "Straight flush"];
// How careful and how bold each one plays.
var NATURE = [null, { care: 0.06, bold: 0.35 }, { care: -0.03, bold: 0.5 }, { care: 0.02, bold: 0.75 }, { care: 0.0, bold: 0.45 }];

// A number for the best five of these cards: higher wins, equal shares.
function value(cards) {
    var count = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], suits = { s: 0, h: 0, c: 0, d: 0 }, i, r;
    for (i = 0; i < cards.length; i++) {
        r = cards[i].r === 1 ? 14 : cards[i].r;
        count[r]++;
        suits[cards[i].s] |= 1 << r;
    }
    function straight(bits) {
        if (bits & 1 << 14)
            bits |= 2;
        for (var top = 14; top >= 5; top--)
            if ((bits >> top - 4 & 31) === 31)
                return top;
        return 0;
    }
    function score(kind, parts) {
        var n = kind;
        for (var k = 0; k < 5; k++)
            n = n * 15 + (parts[k] || 0);
        return n;
    }
    var flush = null, all = 0;
    for (var s in suits) {
        all |= suits[s];
        var bits = suits[s], n = 0;
        for (i = 2; i <= 14; i++)
            n += bits >> i & 1;
        if (n >= 5)
            flush = bits;
    }
    if (flush) {
        var top = straight(flush);
        if (top)
            return score(8, [top]);
    }
    var by = [[], [], [], [], []];
    for (r = 14; r >= 2; r--)
        if (count[r])
            by[count[r]].push(r);
    function rest(not, want) {
        var out = [];
        for (var q = 14; q >= 2 && out.length < want; q--)
            if (count[q] && not.indexOf(q) < 0)
                out.push(q);
        return out;
    }
    if (by[4].length)
        return score(7, [by[4][0]].concat(rest([by[4][0]], 1)));
    if (by[3].length && (by[3].length > 1 || by[2].length))
        return score(6, [by[3][0], Math.max(by[3][1] || 0, by[2][0] || 0)]);
    if (flush) {
        var f = [];
        for (r = 14; r >= 2 && f.length < 5; r--)
            if (flush >> r & 1)
                f.push(r);
        return score(5, f);
    }
    var line = straight(all);
    if (line)
        return score(4, [line]);
    if (by[3].length)
        return score(3, [by[3][0]].concat(rest([by[3][0]], 2)));
    if (by[2].length > 1)
        return score(2, [by[2][0], by[2][1]].concat(rest([by[2][0], by[2][1]], 1)));
    if (by[2].length)
        return score(1, [by[2][0]].concat(rest([by[2][0]], 3)));
    return score(0, rest([], 5));
}
function kind(v) { return KINDS[Math.floor(v / 759375)]; }

function deck() {
    var c = [];
    "shcd".split("").forEach(function (s) {
        for (var r = 1; r <= 13; r++)
            c.push({ s: s, r: r });
    });
    return c;
}
function mix(c, random) {
    for (var i = c.length - 1; i > 0; i--) {
        var k = Math.floor(random() * (i + 1)), t = c[i];
        c[i] = c[k];
        c[k] = t;
    }
    return c;
}

function start(random) {
    var g = {
        seats: NAMES.map(function () { return { chips: CHIPS, cards: [], bet: 0, put: 0, folded: false, out: false, place: 0, said: "", won: 0 }; }),
        dealer: Math.floor(random() * NAMES.length), number: 0, phase: "done", table: [], deck: [], turn: -1, high: 0, step: 0, blind: 20
    };
    return deal(g, random);
}
function living(g) { return g.seats.filter(function (s) { return !s.out; }).length; }
function after(g, p, ok) {
    for (var i = 1; i <= g.seats.length; i++) {
        var q = (p + i) % g.seats.length;
        if (ok(g.seats[q]))
            return q;
    }
    return -1;
}
function playing(s) { return !s.out && !s.folded; }
function free(s) { return playing(s) && s.chips > 0; }

function pay(s, n) {
    n = Math.min(n, s.chips);
    s.chips -= n;
    s.bet += n;
    s.put += n;
}
function deal(g, random) {
    g.number++;
    // The blinds double about every eight hands.
    g.blind = 20 * Math.pow(2, Math.floor((g.number - 1) / 8));
    g.deck = mix(deck(), random);
    g.table = [];
    g.seats.forEach(function (s) {
        s.bet = s.put = s.won = 0;
        s.said = "";
        s.folded = s.out;
        s.cards = s.out ? [] : [g.deck.pop(), g.deck.pop()];
        s.may = s.must = !s.out;
    });
    var here = function (s) { return !s.out; };
    g.dealer = after(g, g.dealer, here);
    // With two players the dealer pays the small blind.
    var small = living(g) === 2 ? g.dealer : after(g, g.dealer, here), big = after(g, small, here);
    pay(g.seats[small], g.blind / 2);
    pay(g.seats[big], g.blind);
    g.high = g.step = g.blind;
    g.phase = "bet";
    g.shown = false;
    g.turn = big;
    go(g);
    return g;
}
function pot(g) { return g.seats.reduce(function (n, s) { return n + s.put; }, 0); }

// What the player whose turn it is may do.
function options(g) {
    var s = g.seats[g.turn], most = s.bet + s.chips, call = Math.min(g.high - s.bet, s.chips);
    // Raising needs somebody left who can answer.
    var others = g.seats.some(function (o, i) { return i !== g.turn && free(o); });
    return { call: call, raise: s.may && others && most > g.high, min: Math.min(g.high + g.step, most), max: most };
}
// kind: "fold", "call" (also a check) or "raise" up to a total bet of `to`.
function act(g, what, to) {
    if (g.phase !== "bet")
        return false;
    var s = g.seats[g.turn], o = options(g);
    if (what === "fold") {
        s.folded = true;
        s.said = "Folds";
    } else if (what === "call") {
        pay(s, o.call);
        s.said = s.chips === 0 && o.call > 0 ? "All in" : o.call > 0 ? "Calls" : "Checks";
    } else if (what === "raise" && o.raise) {
        to = Math.max(o.min, Math.min(o.max, Math.round(to)));
        var by = to - g.high, first = g.high === 0;
        pay(s, to - s.bet);
        s.said = s.chips === 0 ? "All in" : (first ? "Bets " : "Raises to ") + to;
        // Going all in with less than a full raise does not let the others raise again.
        var full = by >= g.step;
        if (full)
            g.step = by;
        g.high = to;
        g.seats.forEach(function (x) {
            if (x !== s && free(x)) {
                x.must = true;
                if (full)
                    x.may = true;
            }
        });
    } else {
        return false;
    }
    s.must = s.may = false;
    go(g);
    return true;
}
// Finds who is next, or turns the next cards.
function go(g) {
    if (g.seats.filter(playing).length === 1)
        return finish(g);
    var can = g.seats.filter(free);
    var next = after(g, g.turn, function (s) { return free(s) && s.must; });
    // The last one with chips has nothing to decide once the bets are equal.
    if (next >= 0 && !(can.length === 1 && g.seats[next].bet >= g.high)) {
        g.turn = next;
        return;
    }
    g.turn = -1;
    g.phase = g.table.length === 5 ? "bet" : "turn";
    if (g.table.length === 5)
        finish(g);
}
// Turns the next cards: called by the window, so that they can be seen one after the other.
function turn(g) {
    if (g.phase !== "turn")
        return false;
    for (var n = g.table.length === 0 ? 3 : 1; n > 0; n--)
        g.table.push(g.deck.pop());
    g.high = 0;
    g.step = g.blind;
    g.seats.forEach(function (s) {
        s.bet = 0;
        s.may = s.must = free(s);
        if (free(s))
            s.said = "";
    });
    g.phase = "bet";
    g.turn = g.dealer;
    go(g);
    return true;
}
// Pays the pot. Whoever put in less can only win that much from each of the others.
function finish(g) {
    var left = g.seats.map(function (s) { return s.put; }), inside = g.seats.filter(playing);
    g.turn = -1;
    g.shown = inside.length > 1;
    g.seats.forEach(function (s) { s.value = playing(s) && g.shown ? value(s.cards.concat(g.table)) : 0; });
    for (;;) {
        var open = left.filter(function (n) { return n > 0; });
        if (!open.length)
            break;
        var level = Math.min.apply(null, open), sum = 0, who = [];
        g.seats.forEach(function (s, i) {
            if (left[i] > 0) {
                left[i] -= level;
                sum += level;
                if (playing(s))
                    who.push(i);
            }
        });
        // Only folded players put in this much: it goes to those who stayed.
        if (!who.length)
            g.seats.forEach(function (s, i) { if (playing(s)) who.push(i); });
        var best = Math.max.apply(null, who.map(function (i) { return g.seats[i].value; }));
        var win = who.filter(function (i) { return g.seats[i].value === best; });
        // Chips that cannot be shared go to the first after the dealer.
        win.sort(function (a, b) { return (a - g.dealer - 1 + 10) % 5 - (b - g.dealer - 1 + 10) % 5; });
        win.forEach(function (i, k) { g.seats[i].won += Math.floor(sum / win.length) + (k < sum % win.length ? 1 : 0); });
    }
    var gone = living(g);
    g.seats.forEach(function (s) {
        s.chips += s.won;
        if (g.shown && playing(s))
            s.said = kind(s.value);
    });
    g.seats.forEach(function (s) {
        if (!s.out && s.chips === 0) {
            s.out = true;
            s.place = gone;
            s.said = "Is out";
        }
    });
    g.phase = living(g) === 1 || g.seats[0].out ? "over" : "done";
    if (living(g) === 1)
        g.seats.forEach(function (s) { if (!s.out) s.place = 1; });
}

// How often these cards win against `others` unknown hands. Only looks at what the player sees.
function chance(cards, table, others, random, tries) {
    var known = cards.concat(table), left = deck().filter(function (c) {
        return !known.some(function (k) { return k.s === c.s && k.r === c.r; });
    }), won = 0;
    for (var t = 0; t < tries; t++) {
        // Only as many cards are mixed as are needed.
        var need = 5 - table.length + 2 * others;
        for (var i = 0; i < need; i++) {
            var k = i + Math.floor(random() * (left.length - i)), x = left[i];
            left[i] = left[k];
            left[k] = x;
        }
        var all = table.concat(left.slice(0, 5 - table.length)), at = 5 - table.length, mine = value(cards.concat(all)), same = 1;
        for (var o = 0; o < others && same; o++) {
            var v = value([left[at + 2 * o], left[at + 2 * o + 1]].concat(all));
            same = v > mine ? 0 : v === mine ? same + 1 : same;
        }
        if (same)
            won += 1 / same;
    }
    return won / tries;
}
function think(g, random) {
    var p = g.turn, s = g.seats[p], o = options(g), n = NATURE[p] || NATURE[4], all = pot(g);
    var others = g.seats.filter(function (x, i) { return i !== p && playing(x); }).length;
    var win = chance(s.cards, g.table, others, random, 140), fair = 1 / (others + 1), early = g.table.length === 0;
    var luck = random();
    function raise(share) {
        var to = g.high + Math.max(g.step, (all + o.call) * share);
        // Not much would be left: then everything.
        if (to > o.max * 0.7)
            to = win > fair * 1.6 ? o.max : 0;
        return to && o.raise ? ["raise", Math.round(to / 10) * 10] : ["call"];
    }
    if (o.call === 0) {
        if (win > fair * 1.3 && luck < 0.45 + n.bold * 0.7)
            return raise(0.45 + random() * 0.4);
        // Sometimes a bet with nothing, best against few.
        if (others < 3 && !early && luck < n.bold * 0.3)
            return raise(0.5);
        return ["call"];
    }
    var price = o.call / (all + o.call), weight = o.call / (s.chips + s.bet);
    // Who bets a lot usually has something, so the own chance is worth less than it looks.
    var need = price * (early && weight < 0.1 ? 0.68 : 1) + n.care + (early ? 0.02 : 0.07) + weight * 0.2;
    if (win > Math.max(need + 0.1, fair * 1.5) && luck < 0.25 + n.bold * 0.7)
        return raise(0.6 + random() * 0.4);
    if (win > need)
        return ["call"];
    if (others === 1 && weight < 0.15 && luck < n.bold * 0.06)
        return raise(0.7);
    return ["fold"];
}
