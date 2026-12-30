.pragma library
// Minesweeper. A cell is { mine, near, open, flag }.

var levels = [
    { key: "easy", name: "Easy", wide: 9, high: 9, mines: 10 },
    { key: "medium", name: "Medium", wide: 16, high: 16, mines: 40 },
    { key: "hard", name: "Hard", wide: 30, high: 16, mines: 99 }
];

function start(level) {
    var cells = [];
    for (var i = 0; i < level.wide * level.high; i++)
        cells.push({ mine: false, near: 0, open: false, flag: false });
    return { wide: level.wide, high: level.high, mines: level.mines, cells: cells, laid: false, end: "" };
}

function around(g, i) {
    var x = i % g.wide, y = (i - x) / g.wide, out = [];
    for (var dy = -1; dy <= 1; dy++)
        for (var dx = -1; dx <= 1; dx++) {
            var a = x + dx, b = y + dy;
            if ((dx || dy) && a >= 0 && a < g.wide && b >= 0 && b < g.high)
                out.push(b * g.wide + a);
        }
    return out;
}

// The mines are laid after the first click, so that it always opens an area.
function lay(g, first, random) {
    var safe = around(g, first).concat(first);
    var free = [];
    for (var i = 0; i < g.cells.length; i++)
        if (safe.indexOf(i) < 0)
            free.push(i);
    for (var n = 0; n < g.mines; n++) {
        var k = n + Math.floor(random() * (free.length - n));
        var t = free[n];
        free[n] = free[k];
        free[k] = t;
        g.cells[free[n]].mine = true;
    }
    for (var c = 0; c < g.cells.length; c++)
        g.cells[c].near = around(g, c).filter(function (j) { return g.cells[j].mine; }).length;
    g.laid = true;
}

// Opens a cell, and everything around it while there is no mine near. Returns what changed.
function open(g, i, random) {
    if (g.end || g.cells[i].flag || g.cells[i].open)
        return [];
    if (!g.laid)
        lay(g, i, random || Math.random);
    var todo = [i], done = [];
    while (todo.length > 0) {
        var at = todo.pop(), c = g.cells[at];
        if (c.open || c.flag)
            continue;
        c.open = true;
        done.push(at);
        if (c.mine)
            g.end = "lost";
        else if (c.near === 0)
            todo = todo.concat(around(g, at));
    }
    if (!g.end && g.cells.every(function (c) { return c.open || c.mine; }))
        g.end = "won";
    return done;
}

// On an open number with all its flags set: opens the rest around it.
function openAround(g, i, random) {
    var c = g.cells[i], near = around(g, i);
    if (g.end || !c.open || c.near === 0 || near.filter(function (j) { return g.cells[j].flag; }).length !== c.near)
        return [];
    var done = [];
    near.forEach(function (j) { done = done.concat(open(g, j, random)); });
    return done;
}

function flag(g, i) {
    if (g.end || g.cells[i].open)
        return;
    g.cells[i].flag = !g.cells[i].flag;
}

function left(g) {
    return g.mines - g.cells.filter(function (c) { return c.flag; }).length;
}
