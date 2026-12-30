.pragma library
// Splits a chapter of the handbook into the blocks that help.qml draws.

function safe(s) {
    return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
// Bold, code and web links. Everything else stays as it is written.
function rich(s) {
    return safe(s).split("`").map((part, i) => i % 2 ? `<font face="Atkinson Hyperlegible Mono" color="#8BEAF4">${part.replace(/ /g, "&nbsp;")}</font>` : part.replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>").replace(/\[([^\]]+)\]\(([^)]+)\)/g, "$1")).join("");
}
function plain(s) {
    return s.replace(/`|\*\*/g, "");
}
function cells(line) {
    return line.replace(/\\\|/g, "\u0001").split("|").slice(1, -1).map(c => c.trim().replace(/\u0001/g, "|"));
}

// [{kind: "head"|"text"|"item"|"code"|"table", level, text, rows, mark}]
function blocks(text) {
    const out = [], lines = text.split("\n");
    let open = null;
    const add = b => {
        out.push(b);
        open = b;
    };
    for (let i = 0; i < lines.length; i++) {
        const l = lines[i], head = l.match(/^(#+) (.*)/), item = l.match(/^(\s*)(-|\d+\.) (.*)/);
        if (l.startsWith("```")) {
            const from = ++i;
            while (i < lines.length && !lines[i].startsWith("```"))
                i++;
            add({ kind: "code", text: lines.slice(from, i).join("\n") });
            open = null;
        } else if (l.trim() === "") {
            open = null;
        } else if (head) {
            add({ kind: "head", level: head[1].length, text: head[2] });
            open = null;
        } else if (l.startsWith("|")) {
            if (open && open.kind === "table") {
                if (!/^\|[-| :]+\|$/.test(l))
                    open.rows.push(cells(l));
            } else {
                add({ kind: "table", text: "", rows: [cells(l)] });
            }
        } else if (item) {
            add({ kind: "item", level: item[1].length > 1 ? 1 : 0, mark: item[2] === "-" ? "•" : item[2], text: item[3] });
        } else if (open && open.text !== "") {
            open.text += " " + l.trim();
        } else {
            add({ kind: "text", text: l.trim() });
        }
    }
    return out;
}

// Blocks that have the most of the words, each with the heading it is under.
function find(chapters, words) {
    const want = words.toLowerCase().split(/\s+/).filter(w => w !== "");
    const out = [];
    for (const [page, text] of chapters) {
        let head = "", top = 0;
        blocks(text).forEach((b, i) => {
            if (b.kind === "head") {
                head = b.text;
                top = i;
            }
            const all = b.kind === "table" ? b.rows.map(r => r.join(": ")) : [b.text];
            for (const line of all) {
                const here = plain(line).toLowerCase(), hay = head.toLowerCase() + " " + here;
                const hits = want.filter(w => hay.includes(w)).length;
                if (want.some(w => here.includes(w)))
                    out.push({ hits: hits, order: out.length, page: page, head: plain(head), text: plain(line).slice(0, 220), at: top, weight: b.kind === "head" ? 0 : 1 });
            }
        });
    }
    const best = Math.max(0, ...out.map(o => o.hits));
    return out.filter(o => o.hits === best).sort((a, b) => a.weight - b.weight || a.order - b.order).slice(0, 40);
}
