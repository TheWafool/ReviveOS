// calc.mjs: checks the calculator's arithmetic. Run with node.
import { readFileSync } from "node:fs";
const src = readFileSync(new URL("../../revive/desktop/rules/calc.js", import.meta.url), "utf8").replace(".pragma library", "");
const { work, show } = new Function(src + "; return { work, show };")();
let bad = 0;
const is = (t, want, deg = true) => { let got; try { got = show(work(t, 7, deg)); } catch (e) { got = "! " + e; } if (got !== want) { bad++; console.log(`${t}: ${got}, should be ${want}`); } };
is("1+2*3", "7"); is("(1+2)*3", "9"); is("2^3^2", "512"); is("-2^2", "-4"); is("2^-1", "0.5"); is("0.1+0.2", "0.3"); is("10/4", "2.5");
is("200+10%", "220"); is("200-10%", "180"); is("200*10%", "20"); is("50%", "0.5"); is("1,234,567*2", "2,469,134"); is("1,5*2", "3"); is("2(3+4)", "14"); is("2pi", "6.2831853071796");
is("sin(30)", "0.5"); is("sin 180", "0"); is("cos(pi)", "-1", false); is("asin(1)", "90"); is("sqrt(16)+1", "5"); is("√2^2", "1.4142135623731^2".length ? "2" : ""); is("ans*2", "14"); is("5!", "120"); is("3!^2", "36");
is("2*(3+4", "14"); is("1/0", "! Nothing can be divided by 0"); is("sqrt(-1)", "! This has no answer"); is("2+", "! Something is missing at the end"); is("foo(2)", "! I do not know foo"); is("constructor(1)", "! I do not know constructor"); is("2)", "! A bracket is missing"); is("", "! Something is missing at the end"); is("171!", "! ! needs a whole number up to 170"); is("9e200*9e200", "! This is too large"); is("1/3", "0.33333333333333"); is("1e15*10", "1e16"); is("1/1024/1024/1024/1024", "9.0949470177293e-13"); is("8÷2×3−1", "11"); is("--3", "3"); is("5-3-1", "1"); is("100/10/2", "5"); is("0.000001*3", "0.000003"); is("0.0000001*3", "0.0000003"); is("-1234.5", "-1,234.5"); is("2e3", "2,000");
// against JavaScript's own arithmetic
let r = 5; const rnd = n => (r = (r * 48271) % 2147483647) % n;
for (let k = 0; k < 20000; k++) { let e = ""; const n = 2 + rnd(6); let open = 0; for (let i = 0; i < n; i++) { if (rnd(4) === 0) { e += "("; open++; } e += (rnd(5) === 0 ? "-" : "") + (1 + rnd(99)) + (rnd(3) ? "" : "." + (1 + rnd(9))); if (open && rnd(3) === 0) { e += ")"; open--; } if (i < n - 1) e += "+-*/"[rnd(4)]; } e += ")".repeat(open); let w; try { w = work(e, 0, true); } catch (x) { w = NaN; } const v = (0, eval)(e.replace(/--/g, "- -")); if (!(Math.abs(w - v) <= Math.abs(v) * 1e-12 || !isFinite(v) || Math.abs(v) < 1e-9)) { bad++; if (bad < 9) console.log(e, w, v); } }
console.log(bad ? bad + " wrong" : "calculator: all right"); process.exit(bad ? 1 : 0);
