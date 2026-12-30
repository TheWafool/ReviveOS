.pragma library
// Reads what is typed into the calculator and works it out. No program code can run this way.

const WORDS = {
    sqrt: Math.sqrt, sin: Math.sin, cos: Math.cos, tan: Math.tan, asin: Math.asin, acos: Math.acos, atan: Math.atan,
    ln: Math.log, log: Math.log10, abs: Math.abs, round: Math.round, exp: Math.exp
};
const ANGLES = { sin: 1, cos: 1, tan: 1 }, BACK = { asin: 1, acos: 1, atan: 1 };

function parts(text) {
    const out = [];
    let s = text.toLowerCase().replace(/[×·]/g, "*").replace(/[÷:]/g, "/").replace(/[−–]/g, "-").replace(/π/g, "pi").replace(/√/g, "sqrt").replace(/(\d),(?=\d{3}(\D|$))/g, "$1").replace(/,/g, ".");
    while ((s = s.replace(/^\s+/, ""))) {
        const m = /^(\d+\.?\d*(?:e[+-]?\d+)?|\.\d+(?:e[+-]?\d+)?|[a-z]+|\*\*|[-+*/^()%!])/.exec(s);
        if (!m)
            throw "I do not know " + s[0];
        out.push(m[0] === "**" ? "^" : m[0]);
        s = s.slice(m[0].length);
    }
    return out;
}

// `last` is what "ans" means, `degrees` how angles are read.
function work(text, last, degrees) {
    const t = parts(text);
    let i = 0;
    const turn = degrees ? Math.PI / 180 : 1;
    // An open bracket at the end is closed by itself.
    const close = () => {
        if (i < t.length && t[i++] !== ")")
            throw "A bracket is missing";
    };
    function single() {
        const p = t[i++];
        if (p === undefined)
            throw "Something is missing at the end";
        if (/^[\d.]/.test(p))
            return parseFloat(p);
        if (p === "(") {
            const v = sum();
            close();
            return v.v;
        }
        if (p === "pi")
            return Math.PI;
        if (p === "e")
            return Math.E;
        if (p === "ans")
            return last || 0;
        if (Object.prototype.hasOwnProperty.call(WORDS, p)) {
            let v;
            if (t[i] === "(") {
                i++;
                v = sum().v;
                close();
            } else
                v = power();
            // sin(180°) is 0, not 0.0000000000000001.
            const r = WORDS[p](ANGLES[p] ? v * turn : v);
            return ANGLES[p] ? Math.round(r * 1e15) / 1e15 : BACK[p] ? r / turn : r;
        }
        throw /^[a-z]/.test(p) ? "I do not know " + p : "Something is missing before " + p;
    }
    function after() {
        let v = single();
        while (t[i] === "!") {
            i++;
            if (v < 0 || v > 170 || v !== Math.floor(v))
                throw "! needs a whole number up to 170";
            let f = 1;
            for (let k = 2; k <= v; k++)
                f *= k;
            v = f;
        }
        return v;
    }
    function power() {
        const v = after();
        if (t[i] !== "^")
            return v;
        i++;
        return Math.pow(v, signed().v);
    }
    // `percent` stays known until the next sign: 200 + 10% is 220.
    function signed() {
        if (t[i] === "-") {
            i++;
            const r = signed();
            return { v: -r.v, percent: r.percent };
        }
        if (t[i] === "+") {
            i++;
            return signed();
        }
        const v = power();
        if (t[i] === "%") {
            i++;
            return { v: v / 100, percent: true };
        }
        return { v: v, percent: false };
    }
    function product() {
        let a = signed();
        for (;;) {
            const p = t[i];
            if (p === "*" || p === "/") {
                i++;
                const b = signed();
                if (p === "/" && b.v === 0)
                    throw "Nothing can be divided by 0";
                a = { v: p === "*" ? a.v * b.v : a.v / b.v, percent: false };
            } else if (p !== undefined && /^[a-z(\d.]/.test(p))
                // 2(3+4) and 2pi
                a = { v: a.v * signed().v, percent: false };
            else
                return a;
        }
    }
    function sum() {
        let a = product();
        while (t[i] === "+" || t[i] === "-") {
            const way = t[i++] === "+" ? 1 : -1, b = product();
            a = { v: a.v + way * (b.percent ? a.v * b.v : b.v), percent: false };
        }
        return a;
    }
    const v = sum().v;
    if (i < t.length)
        throw t[i] === ")" ? "A bracket is missing" : "I do not understand " + t[i];
    if (!isFinite(v))
        throw isNaN(v) ? "This has no answer" : "This is too large";
    return v;
}

// 15 digits are exact, the rest is noise: 0.1 + 0.2 is 0.3. `plain` is for typing on.
function show(v, plain) {
    const n = Number(v.toPrecision(14));
    if (n !== 0 && (Math.abs(n) >= 1e15 || Math.abs(n) < 1e-9))
        return n.toExponential().replace("e+", "e");
    const [a, b] = (Math.abs(n) < 1e-6 ? n.toFixed(20).replace(/0+$/, "") : String(n)).split(".");
    return (plain ? a : a.replace(/\B(?=(\d{3})+$)/g, ",")) + (b ? "." + b : "");
}
