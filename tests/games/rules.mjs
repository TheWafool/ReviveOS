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
