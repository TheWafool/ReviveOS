.pragma library
// Pinball: the table "Pulse". Units are those of the picture (400 x 760, y goes down), seconds,
// and units per second. step() moves everything on; what happened is in t.events.

var WIDE = 400, HIGH = 760, BALL = 9, GRAVITY = 640;
var LETTERS = "PULSE";

function mirror(x) { return 372 - x; }

// Walls: from, to, how much speed is kept, and extras.
var WALLS = (function () {
    var w = [];
    function line(points, bounce, more) {
        for (var i = 1; i < points.length; i++)
            w.push(Object.assign({ x1: points[i - 1][0], y1: points[i - 1][1], x2: points[i][0], y2: points[i][1], bounce: bounce }, more));
    }
    var arch = [];
    for (var a = 180; a <= 360; a += 7.5)
        arch.push([200 + 184 * Math.cos(a * Math.PI / 180), 200 + 184 * Math.sin(a * Math.PI / 180)]);
    line([[16, 760], [16, 200]].concat(arch, [[384, 760]]), 0.45);
    line([[356, 760], [356, 232]], 0.45);
    // Lets balls out of the start lane, but not back in.
    w.push({ x1: 356, y1: 232, x2: 368, y2: 124, bounce: 0.4, gate: true });
    [function (x) { return x; }, mirror].forEach(function (m) {
        // Between the outer and the inner lane, then down to the flipper.
        line([[m(46), 545], [m(46), 640], [m(114), 686]], 0.3);
        // The slings throw the ball back.
        line([[m(76), 540], [m(76), 608], [m(112), 636]], 0.4);
        w.push({ x1: m(76), y1: 540, x2: m(112), y2: 636, bounce: 0.6, kick: 330, name: "sling" });
        // Small guides over the outer lanes.
        line([[m(16), 470], [m(26), 500]], 0.4);
    });
    [139, 174, 209, 244].forEach(function (x) { line([[x, 92], [x, 124]], 0.35); });
    return w;
})();

var BUMPERS = [{ x: 128, y: 232, r: 25 }, { x: 244, y: 232, r: 25 }, { x: 186, y: 312, r: 25 }];
var POSTS = [[46, 545], [326, 545], [76, 540], [296, 540], [139, 92], [174, 92], [209, 92], [244, 92], [139, 124], [174, 124], [209, 124], [244, 124]];
// Letters on the two sides.
var TARGETS = [[17, 352], [17, 390], [17, 428], [355, 372], [355, 410]].map(function (p, i) {
    return { x: p[0], y1: p[1], y2: p[1] + 32, letter: LETTERS[i] };
});
var LANES = [156.5, 191.5, 226.5].map(function (x) { return { x: x, y: 108 }; });
var HOLE = { x: 312, y: 306, r: 13 };
var FLIPPERS = [{ x: 118, y: 690, side: 1 }, { x: 254, y: 690, side: -1 }];
var LONG = 58, THICK = 6.5, REST = 0.5, UP = -0.52;

function start() {
    return {
        score: 0, balls: 3, times: 1, letters: [false, false, false, false, false], lanes: [false, false, false],
        lit: false, extra: false, given: false, saved: 0, nudged: 0, tilt: false, over: false,
        ball: lane(), flip: [REST, REST], held: 0, power: 0, events: [], hits: BUMPERS.map(function () { return 0; }), age: 0, still: 0, free: 0
    };
}
function lane() { return { x: 370, y: 715, vx: 0, vy: 0 }; }
function waiting(t) { return t.ball.x > 356 && t.ball.y > 690 && Math.abs(t.ball.vy) < 30; }

function add(t, points, what, x, y) {
    if (t.tilt)
        return;
    t.score += points * t.times;
    t.events.push({ what: what, points: points * t.times, x: x, y: y });
}

// No two kicks are the same, or the ball could take the same way forever.
function uneven(t) { return 0.9 + 0.25 * Math.abs(Math.sin(t.age * 91.7 + t.score)); }

// Pushes the ball out of something at (x, y) and turns its speed around.
function bounce(b, x, y, r, keep, kick, sx, sy) {
    var dx = b.x - x, dy = b.y - y, d = Math.sqrt(dx * dx + dy * dy);
    if (d >= r + BALL || d === 0)
        return 0;
    var nx = dx / d, ny = dy / d, into = (b.vx - (sx || 0)) * nx + (b.vy - (sy || 0)) * ny;
    b.x = x + nx * (r + BALL);
    b.y = y + ny * (r + BALL);
    if (into >= 0)
        return 0;
    // Very slow touches do not bounce, so that the ball can roll and rest.
    var back = -into > 45 ? keep : 0;
    b.vx -= (1 + back) * into * nx;
    b.vy -= (1 + back) * into * ny;
    if (kick && -into > 40) {
        b.vx += kick * nx;
        b.vy += kick * ny;
    }
    return -into;
}
function near(b, x1, y1, x2, y2) {
    var dx = x2 - x1, dy = y2 - y1, k = ((b.x - x1) * dx + (b.y - y1) * dy) / (dx * dx + dy * dy);
    k = Math.max(0, Math.min(1, k));
    return [x1 + k * dx, y1 + k * dy];
}

// input: { left, right, pull }
function tick(t, dt, input) {
    var b = t.ball, i;
    // Flippers go up fast and fall back slower.
    var turn = [0, 0];
    for (i = 0; i < 2; i++) {
        var want = !t.tilt && !t.over && (i ? input.right : input.left) ? UP : REST, before = t.flip[i];
        t.flip[i] = want < before ? Math.max(want, before - 19 * dt) : Math.min(want, before + 11 * dt);
        turn[i] = (t.flip[i] - before) / dt;
    }
    if (t.over)
        return;
    if (t.held > 0) {
        t.held -= dt;
        if (t.held <= 0) {
            b.vx = -210 - 60 * Math.sin(t.age * 7);
            b.vy = 120;
            // Long enough to get away from the hole.
            t.free = 0.5;
        }
        return;
    }
    if (input.pull && waiting(t))
        t.power = Math.min(1, t.power + dt * 0.9);
    else if (t.power > 0) {
        if (waiting(t)) {
            b.vy = -(560 + 720 * t.power);
            t.saved = Math.max(t.saved, 12);
            t.events.push({ what: "shot" });
        }
        t.power = 0;
    }
    if (!waiting(t))
        t.saved = Math.max(0, t.saved - dt);

    b.vy += GRAVITY * dt;
    b.vx *= 1 - 0.09 * dt;
    b.vy *= 1 - 0.09 * dt;
    var speed = Math.sqrt(b.vx * b.vx + b.vy * b.vy);
    if (speed > 1500) {
        b.vx *= 1500 / speed;
        b.vy *= 1500 / speed;
    }
    b.x += b.vx * dt;
    b.y += b.vy * dt;

    // The plunger holds the ball.
    if (b.x > 356 && b.y > 715) {
        b.y = 715;
        b.vy = b.vy > 60 ? -b.vy * 0.25 : 0;
    }
    WALLS.forEach(function (w) {
        if (w.gate && (b.x > w.x1 + (w.x2 - w.x1) * (b.y - w.y1) / (w.y2 - w.y1) || b.vx < 0))
            return;
        var p = near(b, w.x1, w.y1, w.x2, w.y2);
        var hit = bounce(b, p[0], p[1], 0, w.bounce, t.tilt ? 0 : w.kick && w.kick * uneven(t), 0, 0);
        if (hit > 40 && w.name === "sling")
            add(t, 20, "sling", p[0], p[1]);
    });
    POSTS.forEach(function (p) { bounce(b, p[0], p[1], 3, 0.5); });
    BUMPERS.forEach(function (p, k) {
        t.hits[k] = Math.max(0, t.hits[k] - dt);
        if (bounce(b, p.x, p.y, p.r, 0.5, t.tilt ? 0 : 300 * uneven(t)) > 0 && t.hits[k] < 0.1) {
            t.hits[k] = 0.18;
            add(t, 100, "bumper", p.x, p.y);
        }
    });
    TARGETS.forEach(function (g, k) {
        var side = g.x < 100 ? 1 : -1;
        if (b.y > g.y1 - 4 && b.y < g.y2 + 4 && (b.x - g.x) * side < BALL + 4 && !t.letters[k] && !t.tilt) {
            t.letters[k] = true;
            b.vx = Math.max(90, Math.abs(b.vx)) * side;
            add(t, 500, "letter", g.x, g.y1 + 16);
            if (t.letters.every(Boolean)) {
                t.letters = t.letters.map(function () { return false; });
                t.lit = true;
                add(t, 5000, "word", 186, 420);
            }
        }
    });
    LANES.forEach(function (l, k) {
        if (Math.abs(b.x - l.x) < 13 && Math.abs(b.y - l.y) < 10 && !t.lanes[k] && !t.tilt) {
            t.lanes[k] = true;
            add(t, 300, "lane", l.x, l.y);
            if (t.lanes.every(Boolean)) {
                t.lanes = [false, false, false];
                t.times = Math.min(5, t.times + 1);
                add(t, 1000, "times", 191, 108);
            }
        }
    });
    t.free = Math.max(0, t.free - dt);
    var hx = b.x - HOLE.x, hy = b.y - HOLE.y;
    if (hx * hx + hy * hy < HOLE.r * HOLE.r && speed < 900 && !t.tilt && t.free === 0) {
        b.x = HOLE.x;
        b.y = HOLE.y;
        b.vx = b.vy = 0;
        t.held = 1.1;
        if (t.lit) {
            t.lit = false;
            add(t, 25000, "shock", HOLE.x, HOLE.y);
            if (!t.given) {
                t.given = t.extra = true;
                t.events.push({ what: "extra" });
            }
        } else {
            add(t, 1500, "hole", HOLE.x, HOLE.y);
        }
    }
    FLIPPERS.forEach(function (f, k) {
        var a = t.flip[k], cx = Math.cos(a) * f.side, cy = Math.sin(a);
        var p = near(b, f.x, f.y, f.x + cx * LONG, f.y + cy * LONG);
        // How fast the flipper itself moves at that place.
        var sx = -(p[1] - f.y) * turn[k] * f.side, sy = (p[0] - f.x) * turn[k] * f.side;
        bounce(b, p[0], p[1], THICK, 0.35, 0, sx, sy);
    });

    // A ball that lies still somewhere it should not is pushed on.
    t.still = speed < 12 && !waiting(t) && !input.left && !input.right ? t.still + dt : 0;
    if (t.still > 2.5) {
        b.vx = b.x < 186 ? 160 : -160;
        b.vy = -200;
        t.still = 0;
    }
    if (b.y > HIGH + 20)
        lost(t);
}
function lost(t) {
    t.ball = lane();
    t.power = 0;
    if (t.saved > 0 && !t.tilt) {
        t.saved = 0;
        t.events.push({ what: "saved" });
        return;
    }
    t.tilt = false;
    t.nudged = 0;
    if (t.extra) {
        t.extra = false;
        t.events.push({ what: "again" });
        return;
    }
    t.balls--;
    t.times = 1;
    t.lanes = [false, false, false];
    t.events.push({ what: "lost" });
    if (t.balls === 0)
        t.over = true;
}
// Pushes the table. Too much of it switches the flippers off until the ball is gone.
function nudge(t, dx, dy) {
    if (t.over || t.tilt || waiting(t))
        return;
    t.ball.vx += dx * 90;
    t.ball.vy += dy * 110;
    t.nudged += 1;
    if (t.nudged > 3.2) {
        t.tilt = true;
        t.events.push({ what: "tilt" });
    }
}
// The flipper buttons also move the lit lanes at the top.
function shift(t, right) {
    var l = t.lanes;
    t.lanes = right ? [l[2], l[0], l[1]] : [l[1], l[2], l[0]];
}
function step(t, seconds, input) {
    var dt = 1 / 600;
    t.age += seconds;
    t.nudged = Math.max(0, t.nudged - seconds * 0.5);
    t.events = [];
    // After a pause the game goes on where it was, instead of jumping.
    for (var left = Math.min(seconds, 0.05); left > 0; left -= dt)
        tick(t, Math.min(dt, left), input);
}
