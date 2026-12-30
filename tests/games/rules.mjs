// node tests/games/rules.mjs: plays the rules of every game without a screen.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const dir = new URL("../../revive/desktop/rules/", import.meta.url);
export const load = f => { const t = readFileSync(new URL(f, dir), "utf8").replace(".pragma library", ""); const names = [...t.matchAll(/^(?:function|var) (\w+)/gm)].map(m => m[1]); return new Function(t + `; return {${names}}`)(); };
export const seeded = s => () => ((s = Math.imul(s ^ (s >>> 15), 2246822507) + 0x9e3779b9 | 0) >>> 0) / 2 ** 32;

{ // Minesweeper
    const R = load("mines.js");
    for (const l of R.levels) for (let s = 1; s < 60; s++) {
        const r = seeded(s), g = R.start(l), first = Math.floor(r() * g.cells.length);
        const opened = R.open(g, first, r);
        assert(opened.length > 1 && !g.end || g.end === "won", "the first click opens an area");
        assert.equal(g.cells.filter(c => c.mine).length, l.mines);
        g.cells.forEach((c, i) => assert.equal(c.near, R.around(g, i).filter(j => g.cells[j].mine).length));
        // Flags protect, a wrong count opens nothing, and opening all the rest wins.
        const m = g.cells.findIndex(c => c.mine); R.flag(g, m); assert.deepEqual(R.open(g, m), []); assert.equal(R.left(g), l.mines - 1);
        const lose = structuredClone(g); R.flag(lose, m); R.open(lose, m); assert.equal(lose.end, "lost"); assert.deepEqual(R.open(lose, 0), []);
        g.cells.forEach((c, i) => { if (!c.mine) R.open(g, i); }); assert.equal(g.end, "won");
    }
    const g = R.start(R.levels[0]); R.open(g, 40, seeded(5)); g.cells.forEach((c, i) => { if (c.mine) R.flag(g, i); });
    let more = true; while (more && !g.end) more = g.cells.some((c, i) => R.openAround(g, i).length > 0); assert.equal(g.end, "won", "opening around numbers");
    console.log("Minesweeper: fine");
}

{ // Solitaire, FreeCell, Spider: 40 games of each kind, played by following the hints
    const R = load("patience.js");
    const whole = g => g.piles.flat().map(c => c.id).sort((a, b) => a - b);
    assert.deepEqual(R.freecell.deal("", null, 1).piles.slice(8).map(p => p.at(0)).map(c => c.r + c.s), ["11d", "2d", "9h", "11c", "5d", "7h", "7c", "5h"], "deal number 1 is the known one");
    for (const game of Object.values(R.games)) for (const level of game.levels.length ? game.levels : [{ key: "" }]) {
        let won = 0;
        for (let s = 1; s <= 40; s++) {
            const g = game.deal(level.key, seeded(s)), all = whole(g), r = seeded(s + 9000), seen = new Set();
            assert.equal(new Set(all).size, all.length); assert.equal(all.length, game.key === "spider" ? 104 : 52);
            for (let n = 0; n < 700 && !R.won(game, g); n++) {
                let m = R.hint(game, g); const k = JSON.stringify(g.piles.map(p => p.map(c => c.id)));
                if (seen.has(k) || !m) { // been here: any allowed move
                    const any = []; g.piles.forEach((p, i) => p.forEach((c, j) => { if (game.take(g, i, j)) game.places.forEach((_, t) => { if (t !== i && game.drop(g, p.slice(j), i, t)) any.push([i, j, t]); }); }));
                    if (!any.length && !m) break; m = any.length ? any[Math.floor(r() * any.length)] : m;
                }
                seen.add(k);
                assert(m[0] === -1 ? R.press(game, g) : R.move(game, g, ...m), "a hint is a legal move");
                assert.deepEqual(whole(g), all, "no card is lost");
            }
            won += R.won(game, g);
        }
        console.log(`${game.name} ${level.name ?? ""}: fine, ${won} of 40 won by hints alone`);
    }
    // What must not be allowed
    const K = R.klondike, g = K.deal("one", seeded(3)); assert(!K.take(g, 0, 0)); assert(!K.take(g, 12, 0), "a covered card");
    const F = R.freecell, f = F.deal("", null, 5); assert(!F.drop(f, f.piles[8].slice(-2), 8, 0), "two cards in one cell"); f.piles[0] = [f.piles[9].pop()]; assert(!F.drop(f, [f.piles[8].at(-1)], 8, 0), "a full cell");
}

{ // Hearts: 200 whole games between four computer players
    const R = load("hearts.js"); let rounds = 0, moons = 0; const wins = [0, 0, 0, 0], sum = [0, 0];
    for (let s = 1; s <= 200; s++) {
        const r = seeded(s); let g = R.start(r);
        while (g.phase !== "over") {
            if (g.phase === "scored") g = R.round(g, r);
            if (g.phase === "pass") R.swap(g, s % 2 ? R.give(g.hands[0]) : g.hands[0].slice(0, 3));
            assert(g.hands.every(h => h.length === 13)); assert.equal(new Set(g.hands.flat().map(c => c.id)).size, 52);
            while (g.phase === "play") {
                const can = R.allowed(g, g.turn); assert(can.length > 0);
                // Every second game, player 0 plays at random: the others should beat that clearly.
                const c = g.turn === 0 && s % 2 === 0 ? can[Math.floor(r() * can.length)] : R.think(g, g.turn);
                assert(R.play(g, c), "a computer player follows the rules"); if (g.trick.length === 4) R.collect(g);
            }
            const p = g.points.reduce((a, b) => a + b); assert(p === 26 || p === 78); moons += p === 78; rounds++;
        }
        const low = Math.min(...g.total); if (s % 2) wins[g.total.indexOf(low)]++; else sum[g.total[0] === low ? 1 : 0]++;
    }
    assert(sum[1] < 20, "playing at random should rarely win");
    console.log(`Hearts: fine, ${rounds} rounds, all points taken ${moons} times, wins ${wins}, a random player won ${sum[1]} of 100`);
}

{ // Pinball: 60 games by a simple player, checking that the ball never leaves the table or gets stuck
    const R = load("pinball.js"), scores = []; let seconds = 0; const all = {};
    for (let s = 1; s <= 60; s++) {
        const r = seeded(s), t = R.start(); let time = 0, wait = 0, pull = r(), quiet = 0, before = 0;
        while (!t.over && time < 1500) {
            const b = t.ball, low = b.y > 655 && b.y < 712 && b.vy > -50 && b.x < 356, input = { left: low && b.x < 186 && b.x > 120 && r() < 0.8, right: low && b.x >= 186 && b.x < 252 && r() < 0.8, pull: false };
            if (R.waiting(t)) { wait += 1 / 60; input.pull = wait < 0.1 + pull; } else { wait = 0; pull = r(); }
            R.step(t, 1 / 60, input); time += 1 / 60; t.events.forEach(e => all[e.what] = (all[e.what] ?? 0) + 1);
            assert(Number.isFinite(t.ball.x + t.ball.y)); assert(t.ball.x > 8 && t.ball.x < 392 && t.ball.y > 8, `outside: ${t.ball.x} ${t.ball.y}`);
            quiet = t.score === before && !R.waiting(t) ? quiet + 1 / 60 : 0; before = t.score; assert(quiet < 60, `stuck at ${t.ball.x} ${t.ball.y}`);
        }
        assert(t.over, "every game ends"); scores.push(t.score); seconds += time;
    }
    for (const w of ["bumper", "sling", "letter", "word", "lane", "times", "hole", "shock", "extra", "saved", "lost"]) assert(all[w] > 0, `${w} never happens`);
    scores.sort((a, b) => a - b); console.log(`Pinball: fine, ${Math.round(seconds / 60)} s for each game, middle score ${scores[30]}, best ${scores.at(-1)}`, JSON.stringify(all));
}
