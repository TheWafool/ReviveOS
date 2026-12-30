.pragma library
// Solitaire, FreeCell and Spider. A game is { piles: [[card, ...], ...], moves, number, left },
// a card { id, s: suit, r: rank 1 to 13, up }. The table only asks these questions:
//   deal(level, random)          a new game
//   places                       where each pile is, in card sizes, and how it is laid out
//   take(g, pile, index)         may the cards from `index` on be picked up together?
//   drop(g, cards, from, to)     may they be put down there?
//   press(g)                     a click on the stock; false if nothing happens
//   after(g)                     what happens by itself after each move
//   ready(g)                     true when the rest is only putting cards away

var SUITS = ["s", "h", "d", "c"];

function red(c) { return c.s === "h" || c.s === "d"; }
function last(p) { return p[p.length - 1]; }
function copy(g) { return JSON.parse(JSON.stringify(g)); }

function deck(suits) {
    var out = [];
    suits.forEach(function (s) {
        for (var r = 1; r <= 13; r++)
            out.push({ id: out.length, s: s, r: r, up: false });
    });
    return out;
}
function shuffle(cards, random) {
    for (var i = cards.length - 1; i > 0; i--) {
        var j = Math.floor(random() * (i + 1)), t = cards[i];
        cards[i] = cards[j];
        cards[j] = t;
    }
    return cards;
}
function empty(n) {
    var out = [];
    while (out.length < n)
        out.push([]);
    return out;
}
function row(kind, count, x, y, more) {
    var out = [];
    for (var i = 0; i < count; i++)
        out.push(Object.assign({ kind: kind, x: x + i, y: y }, more));
    return out;
}
// Down by one, red on black and black on red.
function stripes(cards) {
    return cards.every(function (c, i) {
        return c.up && (i === 0 || (red(c) !== red(cards[i - 1]) && c.r === cards[i - 1].r - 1));
    });
}
function fitsHome(cards, pile) {
    return cards.length === 1 && (pile.length === 0 ? cards[0].r === 1 : last(pile).s === cards[0].s && cards[0].r === last(pile).r + 1);
}
function homes(game) {
    return game.places.map(function (p, i) { return p.kind === "home" ? i : -1; }).filter(function (i) { return i >= 0; });
}

var klondike = {
    key: "solitaire", name: "Solitaire", wide: 7, high: 3.1,
    levels: [{ key: "one", name: "Turn one" }, { key: "three", name: "Turn three" }],
    places: row("stock", 1, 0, 0).concat(row("waste", 1, 1, 0), row("home", 4, 3, 0), row("table", 7, 0, 1.12)),
    deal: function (level, random) {
        var g = { piles: empty(13), moves: 0, turn: level === "three" ? 3 : 1 }, d = shuffle(deck(SUITS), random);
        for (var i = 0; i < 7; i++)
            for (var k = 0; k <= i; k++) {
                var c = d.pop();
                c.up = k === i;
                g.piles[6 + i].push(c);
            }
        g.piles[0] = d;
        return g;
    },
    take: function (g, p, i) {
        var pile = g.piles[p];
        if (p === 0 || !pile[i] || !pile[i].up)
            return false;
        return p < 6 ? i === pile.length - 1 : true;
    },
    drop: function (g, cards, from, to) {
        var pile = g.piles[to];
        if (to >= 2 && to < 6)
            return fitsHome(cards, pile);
        return to >= 6 && (pile.length === 0 ? cards[0].r === 13 : last(pile).up && red(last(pile)) !== red(cards[0]) && cards[0].r === last(pile).r - 1);
    },
    press: function (g) {
        var stock = g.piles[0], waste = g.piles[1];
        if (stock.length + waste.length === 0)
            return false;
        if (stock.length === 0) {
            while (waste.length > 0) {
                var c = waste.pop();
                c.up = false;
                stock.push(c);
            }
        } else {
            for (var i = 0; i < g.turn && stock.length > 0; i++) {
                var t = stock.pop();
                t.up = true;
                waste.push(t);
            }
        }
        return true;
    },
    after: function (g) {
        for (var i = 6; i < 13; i++)
            if (g.piles[i].length > 0)
                last(g.piles[i]).up = true;
    },
    ready: function (g) {
        return g.piles[0].length + g.piles[1].length === 0 && g.piles.slice(6).every(function (p) { return p.every(function (c) { return c.up; }); });
    }
};

var freecell = {
    key: "freecell", name: "FreeCell", wide: 8, high: 3.3, levels: [],
    places: row("cell", 4, 0, 0).concat(row("home", 4, 4, 0), row("table", 8, 0, 1.12)),
    // The same numbered deals many FreeCell programs use, so that people can share a number.
    deal: function (level, random, number) {
        var n = number || 1 + Math.floor(random() * 32000), seed = n, order = [], g = { piles: empty(16), moves: 0, number: n };
        for (var i = 0; i < 52; i++)
            order.push(i);
        for (var k = 0; k < 52; k++) {
            seed = (seed * 214013 + 2531011) % 2147483648;
            var at = Math.floor(seed / 65536) % (52 - k), c = order[at];
            order[at] = order[51 - k];
            g.piles[8 + k % 8].push({ id: c, s: "cdhs"[c % 4], r: 1 + Math.floor(c / 4), up: true });
        }
        return g;
    },
    // How many cards can move together through the free places.
    room: function (g, to) {
        var cells = 0, columns = 0;
        for (var i = 0; i < 16; i++)
            if (g.piles[i].length === 0 && i !== to)
                i < 4 ? cells++ : i >= 8 && columns++;
        return (cells + 1) * Math.pow(2, columns);
    },
    take: function (g, p, i) {
        if (p >= 4 && p < 8)
            return false;
        return i < g.piles[p].length && stripes(g.piles[p].slice(i));
    },
    drop: function (g, cards, from, to) {
        var pile = g.piles[to];
        if (to < 4)
            return pile.length === 0 && cards.length === 1;
        if (to < 8)
            return fitsHome(cards, pile);
        return cards.length <= freecell.room(g, to) && (pile.length === 0 || stripes([last(pile), cards[0]]));
    },
    press: function () { return false; },
    after: function () {},
    ready: function (g) {
        return g.piles.slice(8).every(function (p) {
            return p.every(function (c, i) { return i === 0 || c.r <= p[i - 1].r; });
        });
    }
};

var spider = {
    key: "spider", name: "Spider", wide: 10, high: 3.3,
    levels: [{ key: "1", name: "One suit" }, { key: "2", name: "Two suits" }, { key: "4", name: "Four suits" }],
    places: row("stock", 1, 0, 0).concat(row("done", 8, 2, 0), row("table", 10, 0, 1.12)),
    deal: function (level, random) {
        var kinds = { 1: "ssssssss", 2: "sshhsshh", 4: "shdcshdc" }[level] || "ssssssss";
        var d = shuffle(deck(kinds.split("")), random), g = { piles: empty(19), moves: 0 };
        for (var i = 0; i < 54; i++)
            g.piles[9 + i % 10].push(d.pop());
        g.piles[0] = d;
        spider.after(g);
        return g;
    },
    // A run in one suit moves together.
    take: function (g, p, i) {
        if (p < 9 || i >= g.piles[p].length)
            return false;
        return g.piles[p].slice(i).every(function (c, k, all) { return c.up && (k === 0 || (c.s === all[0].s && c.r === all[k - 1].r - 1)); });
    },
    drop: function (g, cards, from, to) {
        return to >= 9 && (g.piles[to].length === 0 || last(g.piles[to]).r === cards[0].r + 1);
    },
    // One more card on every column. Not while one is empty.
    press: function (g) {
        if (g.piles[0].length === 0 || g.piles.slice(9).some(function (p) { return p.length === 0; }))
            return false;
        for (var i = 9; i < 19; i++) {
            var c = g.piles[0].pop();
            c.up = true;
            g.piles[i].push(c);
        }
        return true;
    },
    after: function (g) {
        for (var i = 9; i < 19; i++) {
            var p = g.piles[i], from = p.length - 13;
            // A whole run, king to ace, is done.
            if (from >= 0 && p[from].r === 13 && spider.take(g, i, from))
                for (var d = 1; d < 9; d++)
                    if (g.piles[d].length === 0) {
                        g.piles[d] = p.splice(from, 13);
                        break;
                    }
            if (p.length > 0)
                last(p).up = true;
        }
    },
    ready: function () { return false; }
};

var games = { solitaire: klondike, freecell: freecell, spider: spider };

function won(game, g) {
    return g.piles.every(function (p, i) { return p.length === 0 || game.places[i].kind === "home" || game.places[i].kind === "done"; });
}

// Moves cards if the rules allow it.
function move(game, g, from, index, to) {
    if (from === to || !game.take(g, from, index) || !game.drop(g, g.piles[from].slice(index), from, to))
        return false;
    g.piles[to] = g.piles[to].concat(g.piles[from].splice(index));
    g.moves++;
    game.after(g);
    return true;
}
function press(game, g) {
    if (!game.press(g))
        return false;
    g.moves++;
    game.after(g);
    return true;
}

// Where a double click sends cards: away for good first, then onto others, then a free place.
function best(game, g, from, index) {
    var cards = g.piles[from].slice(index), found = -1, most = 0;
    if (!game.take(g, from, index))
        return -1;
    game.places.forEach(function (p, i) {
        if (i === from || !game.drop(g, cards, from, i))
            return;
        var rate = p.kind === "home" ? 9 : p.kind === "cell" ? 1 : g.piles[i].length === 0 ? (index === 0 ? 0 : 2) : last(g.piles[i]).s === cards[0].s ? 6 : 5;
        if (rate > most) {
            most = rate;
            found = i;
        }
    });
    return found;
}

// The next card to put away, as [pile, index, home], or null.
function putAway(game, g) {
    var found = null;
    homes(game).forEach(function (h) {
        g.piles.forEach(function (p, i) {
            if (!found && p.length > 0 && game.places[i].kind !== "home" && game.take(g, i, p.length - 1) && game.drop(g, [last(p)], i, h))
                found = [i, p.length - 1, h];
        });
    });
    return found;
}

// A move worth trying, as [pile, index, to], [-1] for the stock, or null if there is none.
function hint(game, g) {
    var away = putAway(game, g), good = null, rest = null;
    if (away)
        return away;
    g.piles.forEach(function (p, i) {
        if (["table", "waste", "cell"].indexOf(game.places[i].kind) < 0)
            return;
        for (var k = 0; k < p.length; k++) {
            if (!game.take(g, i, k))
                continue;
            var to = best(game, g, i, k);
            if (to < 0 || game.places[to].kind === "cell")
                continue;
            // Moving a run from one card to an equal one leads nowhere.
            var under = p[k - 1], joined = under && under.up && under.r === p[k].r + 1 && (game === spider ? under.s === p[k].s : red(under) !== red(p[k]));
            var m = [i, k, to];
            if (!joined && !good && (k > 0 || game.places[i].kind !== "table" || g.piles[to].length > 0))
                good = m;
            rest = rest || (joined ? null : m);
            break;
        }
    });
    if (good)
        return good;
    var again = copy(g);
    if (game.press(again))
        return [-1];
    return rest;
}
