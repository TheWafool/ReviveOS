.pragma library
// Fills an area of one color. `data` holds red, green, blue and see-through for every pixel.
// Calls span(x, y, width) for every row piece to color, and returns the area it touched.
// `near`: how different a pixel may be. Soft edges of lines are filled too, so no pale rim stays.
function fill(data, w, h, x, y, near, span) {
    const at = (y * w + x) * 4, r = data[at], g = data[at + 1], b = data[at + 2], a = data[at + 3];
    const seen = new Uint8Array(w * h);
    const same = i => {
        if (seen[i])
            return false;
        const k = i * 4;
        return Math.abs(data[k] - r) <= near && Math.abs(data[k + 1] - g) <= near && Math.abs(data[k + 2] - b) <= near && Math.abs(data[k + 3] - a) <= near;
    };
    const todo = [x, y];
    let x0 = x, x1 = x, y0 = y, y1 = y;
    while (todo.length > 0) {
        const py = todo.pop(), px = todo.pop(), row = py * w;
        if (!same(row + px))
            continue;
        let l = px, e = px;
        while (l > 0 && same(row + l - 1))
            l--;
        while (e < w - 1 && same(row + e + 1))
            e++;
        for (let i = l; i <= e; i++)
            seen[row + i] = 1;
        span(l, py, e - l + 1);
        x0 = Math.min(x0, l);
        x1 = Math.max(x1, e);
        y0 = Math.min(y0, py);
        y1 = Math.max(y1, py);
        for (const ny of [py - 1, py + 1]) {
            if (ny < 0 || ny >= h)
                continue;
            // One start for each piece of the next row is enough.
            let open = false;
            for (let i = l; i <= e; i++) {
                const s = same(ny * w + i);
                if (s && !open)
                    todo.push(i, ny);
                open = s;
            }
        }
    }
    return { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 };
}
