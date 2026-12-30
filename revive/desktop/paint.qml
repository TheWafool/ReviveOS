// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-paint
import QtQuick
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Io

ShellRoot {
    App {
        id: win
        title: name + (changed ? " *" : "") + " - Paint"
        implicitWidth: 1080
        implicitHeight: 720
        minimumSize: Qt.size(760, 560)

        readonly property string home: Quickshell.env("HOME")
        readonly property string draft: home + "/.local/state/revive/paint.png"
        readonly property string scrap: (Quickshell.env("XDG_RUNTIME_DIR") || "/tmp") + "/revive-paint-" + Quickshell.processId
        property string file: ""
        readonly property string name: file ? file.split("/").pop() : "New picture"
        property bool changed: false
        // Changed since the last copy for a rainy day.
        property bool stale: false

        property string tool: "brush"
        property color front: "#1A1A1A"
        property color rear: "#FFFFFF"
        property int size: 5
        property bool filled: false
        property real zoom: 1
        readonly property var tools: [["pencil", "Pencil", "draw-freehand"], ["brush", "Brush", "draw-brush"], ["eraser", "Eraser", "draw-eraser"], ["fill", "Fill", "fill-color"], ["pick", "Pick a color", "color-picker"], ["text", "Text", "draw-text"], ["line", "Line", "draw-line"], ["box", "Rectangle", "draw-rectangle"], ["round", "Ellipse", "draw-ellipse"], ["select", "Select", "select-rectangular"]]

        // ---- Undo: squares of the picture as they were before each step ----
        property var steps: []
        property var undone: []
        property var step: null
        readonly property int tile: 128
        // At most about 48 MB of old squares.
        readonly property int most: 48e6

        function begin(): void {
            step = {
                w: base.width,
                h: base.height,
                parts: {}
            };
        }
        // Keeps the squares under this area, before anything is painted there.
        function guard(x: real, y: real, w: real, h: real): void {
            const x0 = Math.max(0, Math.floor(x / tile)), y0 = Math.max(0, Math.floor(y / tile));
            const x1 = Math.min(Math.ceil(base.width / tile) - 1, Math.floor((x + w) / tile)), y1 = Math.min(Math.ceil(base.height / tile) - 1, Math.floor((y + h) / tile));
            for (let j = y0; j <= y1; j++)
                for (let i = x0; i <= x1; i++)
                    if (!step.parts[i + "," + j])
                        step.parts[i + "," + j] = square(i, j);
        }
        function square(i: int, j: int): var {
            const x = i * tile, y = j * tile;
            return {
                x: x,
                y: y,
                data: base.ctx.getImageData(x, y, Math.min(tile, base.width - x), Math.min(tile, base.height - y))
            };
        }
        function weight(s: var): real {
            return s.whole ? s.w * s.h * 4 : Object.keys(s.parts).length * tile * tile * 4;
        }
        function commit(): void {
            if (!step)
                return;
            const list = [...steps, step];
            let sum = 0, from = list.length;
            while (from > 0 && (sum += weight(list[from - 1])) < most)
                from--;
            steps = list.slice(Math.min(from, list.length - 1));
            undone = [];
            step = null;
            changed = stale = true;
        }
        // Puts an old state back and returns the present one, for the other direction.
        function swap(s: var): var {
            const now = {
                w: base.width,
                h: base.height,
                parts: {}
            };
            if (s.whole) {
                now.whole = base.ctx.getImageData(0, 0, base.width, base.height);
                resize(s.w, s.h, ctx => ctx.drawImage(s.whole, 0, 0));
            } else {
                for (const k in s.parts) {
                    const p = s.parts[k];
                    now.parts[k] = square(p.x / tile, p.y / tile);
                    base.ctx.clearRect(p.x, p.y, tile, tile);
                    base.ctx.drawImage(p.data, p.x, p.y);
                }
                base.requestPaint();
            }
            changed = stale = true;
            return now;
        }
        function undo(): void {
            drop();
            if (steps.length === 0)
                return;
            const s = steps[steps.length - 1];
            steps = steps.slice(0, -1);
            undone = [...undone, swap(s)];
        }
        function redo(): void {
            drop();
            if (undone.length === 0)
                return;
            const s = undone[undone.length - 1];
            undone = undone.slice(0, -1);
            steps = [...steps, swap(s)];
        }

        // ---- The picture's size ----
        // A canvas forgets everything when its size changes, so `then` paints it again.
        function resize(w: int, h: int, then: var): void {
            if (w === base.width && h === base.height) {
                base.ctx.clearRect(0, 0, w, h);
                then(base.ctx);
                base.requestPaint();
                return;
            }
            base.after = then;
            base.width = w;
            base.height = h;
            base.requestPaint();
            hold();
        }
        function change(w: int, h: int, stretch: bool): void {
            w = Math.max(1, Math.min(8000, w));
            h = Math.max(1, Math.min(8000, h));
            if (w === base.width && h === base.height)
                return;
            const old = base.ctx.getImageData(0, 0, base.width, base.height), ow = base.width, oh = base.height;
            steps = [...steps, {
                    w: ow,
                    h: oh,
                    whole: old
                }];
            undone = [];
            changed = stale = true;
            const paper = String(rear);
            resize(w, h, ctx => {
                ctx.fillStyle = paper;
                ctx.fillRect(0, 0, w, h);
                if (stretch)
                    ctx.drawImage(old, 0, 0, w, h);
                else
                    ctx.drawImage(old, 0, 0);
            });
        }
        function blank(w: int, h: int): void {
            drop();
            steps = [];
            undone = [];
            file = "";
            changed = stale = false;
            resize(w, h, ctx => {
                ctx.fillStyle = "#ffffff";
                ctx.fillRect(0, 0, w, h);
            });
            fit();
        }
        function fit(): void {
            zoom = Math.min(1, (desk.width - 40) / base.width, (desk.height - 40) / base.height);
            paper.x = Math.max(20, (desk.width - base.width * zoom) / 2);
            paper.y = Math.max(20, (desk.height - base.height * zoom) / 2);
        }
        // Keeps a part of the picture in sight.
        function hold(): void {
            const w = base.width * zoom, h = base.height * zoom;
            paper.x = w + 40 <= desk.width ? Math.max(20, Math.min(desk.width - w - 20, paper.x)) : Math.max(desk.width - w - 20, Math.min(20, paper.x));
            paper.y = h + 40 <= desk.height ? Math.max(20, Math.min(desk.height - h - 20, paper.y)) : Math.max(desk.height - h - 20, Math.min(20, paper.y));
        }
        function magnify(to: real, x: real, y: real): void {
            to = Math.max(0.1, Math.min(16, to));
            const px = (x - paper.x) / zoom, py = (y - paper.y) / zoom;
            zoom = to;
            paper.x = x - px * to;
            paper.y = y - py * to;
            hold();
        }

        // ---- Files ----
        function open(path: string, draft: bool): void {
            fetch(["cp", "--", path], d => {
                drop();
                steps = [];
                undone = [];
                file = draft ? "" : path;
                changed = draft;
                stale = false;
                resize(d.width, d.height, ctx => ctx.drawImage(d, 0, 0));
                fit();
            }, () => {
                if (!draft)
                    ask.show("This picture cannot be opened", path, null, "All right", () => {});
            });
        }
        // Runs a command that writes a picture, given a new name each time, and hands over its
        // dots. The canvas remembers pictures by name and would show an old one again.
        property int count: 0
        property var got: null
        property var lost: null
        function fetch(command: var, then: var, fail: var): void {
            if (getter.running)
                return;
            got = then;
            lost = fail ?? null;
            getter.to = scrap + "-" + ++count + ".png";
            getter.command = [...command, getter.to];
            getter.running = true;
        }
        Process {
            id: getter
            property string to
            stdout: StdioCollector {
                id: said
            }
            onExited: code => {
                if (code === 0)
                    base.loadImage("file://" + to);
                else
                    win.lost?.();
            }
        }
        function paste(): void {
            fetch(["sh", "-c", 'wl-paste -t image/png > "$1" && test -s "$1"', "sh"], d => {
                if (d.width > base.width || d.height > base.height)
                    change(Math.max(d.width, base.width), Math.max(d.height, base.height), false);
                later.go(() => float_(Math.max(0, -paper.x / zoom), Math.max(0, -paper.y / zoom), d.width, d.height, ctx => ctx.drawImage(d, 0, 0)));
            });
        }
        function save(): void {
            drop();
            if (!file)
                return saveAs();
            if (!base.save(file, Qt.size(base.width, base.height)))
                return ask.show("This could not be saved", file, null, "All right", () => {});
            changed = stale = false;
            forget.running = true;
        }
        function saveAs(): void {
            drop();
            const dir = file ? file.replace(/\/[^/]*$/, "") : home + "/Pictures";
            ask.show("Save as", dir, file ? name : "Picture.png", "Save", to => {
                to = to.replace(/\//g, "-");
                if (!/\.(png|jpe?g|bmp)$/i.test(to))
                    to += ".png";
                checker.path = dir + "/" + to;
                checker.command = ["sh", "-c", 'mkdir -p "$1"; test -e "$2" && echo there', "sh", dir, checker.path];
                checker.running = true;
            });
        }
        // Asks first if there is work to lose.
        function leave(then: var): void {
            drop();
            if (!changed)
                return then();
            ask.show("Save this picture first?", "It has changes that are not saved.", null, "Save", () => {
                save();
                if (!changed)
                    then();
            }, ["Do not save", then]);
        }
        Process {
            id: checker
            property string path
            property bool there: false
            stdout: StdioCollector {
                onStreamFinished: {
                    const go = () => {
                        win.file = checker.path;
                        win.save();
                    };
                    if (text.includes("there") && checker.path !== win.file)
                        ask.show("Replace the file?", checker.path.split("/").pop() + " exists already.", null, "Replace", go);
                    else
                        go();
                }
            }
        }
        Process {
            id: forget
            command: ["rm", "-f", win.draft]
        }
        Process {
            id: copier
            command: ["sh", "-c", 'wl-copy -t image/png < "$1"', "sh", win.scrap + ".png"]
        }
        // For what has to wait until the canvas has its new size.
        Timer {
            id: later
            property var act
            function go(f: var): void {
                act = f;
                start();
            }
            interval: 60
            onTriggered: act()
        }
        Timer {
            interval: 20000
            running: win.stale && !desk.busy
            onTriggered: win.keepDraft()
        }
        function keepDraft(): void {
            if (stale && base.save(draft, Qt.size(base.width, base.height)))
                stale = false;
        }
        // A picture that was not saved is there again next time.
        onVisibleChanged: if (!visible) {
            drop();
            if (changed)
                keepDraft();
            Quickshell.execDetached(["sh", "-c", 'rm -f "$1"*.png', "sh", scrap]);
        }
        FileView {
            id: before
            path: win.draft
            printErrors: false
        }
        Component.onCompleted: {
            const given = (Quickshell.env("REVIVE_ARGS") ?? "").split("\n")[0];
            later.go(() => {
                blank(960, 600);
                if (given)
                    later.go(() => open(given.startsWith("file://") ? decodeURIComponent(given.slice(7)) : given, false));
                else if (before.loaded)
                    later.go(() => open(draft, true));
            });
        }

        // ---- A selected piece floats above the picture until it is put down ----
        function float_(x: real, y: real, w: int, h: int, then: var): void {
            drop();
            piece.x = Math.round(x);
            piece.y = Math.round(y);
            piece.width = w;
            piece.height = h;
            piece.after = then;
            piece.visible = true;
            piece.requestPaint();
            tool = "select";
        }
        function lift(x: int, y: int, w: int, h: int): void {
            if (w < 2 || h < 2)
                return;
            const d = base.ctx.getImageData(x, y, w, h);
            float_(x, y, w, h, ctx => ctx.drawImage(d, 0, 0));
            begin();
            guard(x, y, w, h);
            base.ctx.fillStyle = String(rear);
            base.ctx.fillRect(x, y, w, h);
            base.requestPaint();
            piece.cut = true;
        }
        // Puts the piece, or the text that is being written, into the picture.
        function drop(): void {
            if (words.visible)
                words.put();
            if (!piece.visible)
                return;
            if (!step)
                begin();
            const d = piece.getContext("2d").getImageData(0, 0, piece.width, piece.height);
            guard(piece.x, piece.y, piece.width, piece.height);
            base.ctx.drawImage(d, piece.x, piece.y);
            base.requestPaint();
            piece.visible = false;
            piece.cut = false;
            commit();
        }
        function copy(): void {
            if (piece.visible && piece.save(scrap + ".png", Qt.size(piece.width, piece.height)))
                copier.running = true;
            else if (!piece.visible && base.save(scrap + ".png", Qt.size(base.width, base.height)))
                copier.running = true;
        }
        function remove(): void {
            if (!piece.visible)
                return;
            piece.visible = false;
            if (piece.cut)
                commit();
            piece.cut = false;
        }

        Shortcut {
            sequences: [StandardKey.Undo]
            onActivated: win.undo()
        }
        Shortcut {
            sequences: ["Ctrl+Y", "Ctrl+Shift+Z"]
            onActivated: win.redo()
        }
        Shortcut {
            sequences: [StandardKey.Save]
            onActivated: win.save()
        }
        Shortcut {
            sequence: "Ctrl+Shift+S"
            onActivated: win.saveAs()
        }
        Shortcut {
            sequences: [StandardKey.Open]
            onActivated: win.leave(() => shelf.visible = true)
        }
        Shortcut {
            sequences: [StandardKey.New]
            onActivated: win.leave(() => win.blank(960, 600))
        }
        Shortcut {
            enabled: !words.visible && !ask.visible
            sequences: [StandardKey.Paste]
            onActivated: win.paste()
        }
        Shortcut {
            enabled: !words.visible && !ask.visible
            sequences: [StandardKey.Copy]
            onActivated: win.copy()
        }
        Shortcut {
            enabled: piece.visible
            sequences: [StandardKey.Cut]
            onActivated: {
                win.copy();
                win.remove();
            }
        }
        Shortcut {
            enabled: piece.visible
            sequences: [StandardKey.Delete, "Backspace"]
            onActivated: win.remove()
        }
        Shortcut {
            enabled: !ask.visible && !words.visible
            sequences: [StandardKey.SelectAll]
            onActivated: {
                win.drop();
                win.lift(0, 0, base.width, base.height);
            }
        }
        Shortcut {
            enabled: piece.visible
            sequence: "Escape"
            onActivated: win.drop()
        }

        // ---- Top: files, undo, size ----
        Rectangle {
            id: top
            width: parent.width
            height: 50
            z: 2
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#3F7F8B"
                }
                GradientStop {
                    position: 0.49
                    color: "#1E5A67"
                }
                GradientStop {
                    position: 0.51
                    color: "#134450"
                }
                GradientStop {
                    position: 1
                    color: "#174E5A"
                }
            }
            Row {
                x: 8
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Press {
                    icon: Quickshell.iconPath("document-new")
                    text: "New"
                    onPressed: win.leave(() => win.blank(960, 600))
                }
                Press {
                    icon: Quickshell.iconPath("document-open")
                    text: "Open"
                    onPressed: win.leave(() => shelf.visible = true)
                }
                Press {
                    icon: Quickshell.iconPath("document-save")
                    text: "Save"
                    onPressed: win.save()
                }
                Press {
                    text: "Save as"
                    onPressed: win.saveAs()
                }
                Item {
                    width: 12
                    height: 1
                }
                Round {
                    name: "edit-undo"
                    label: "Undo"
                    size: 36
                    enabled: win.steps.length > 0
                    opacity: enabled ? 1 : 0.4
                    onPressed: win.undo()
                }
                Round {
                    name: "edit-redo"
                    label: "Redo"
                    size: 36
                    enabled: win.undone.length > 0
                    opacity: enabled ? 1 : 0.4
                    onPressed: win.redo()
                }
                Item {
                    width: 12
                    height: 1
                }
                Press {
                    text: "Size..."
                    onPressed: {
                        win.drop();
                        ask.show("Size of the picture", "Width x height in dots. With % at the end the picture itself grows or shrinks, for example 50%.", base.width + " x " + base.height, "Change", to => {
                            const p = to.match(/^\s*(\d+)\s*%\s*$/), s = to.match(/(\d+)\D+(\d+)/);
                            if (p)
                                win.change(Math.round(base.width * p[1] / 100), Math.round(base.height * p[1] / 100), true);
                            else if (s)
                                win.change(+s[1], +s[2], false);
                        });
                    }
                }
            }
            Row {
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Round {
                    name: "zoom-out"
                    label: "Smaller"
                    size: 36
                    onPressed: win.magnify(win.zoom / 1.25, desk.width / 2, desk.height / 2)
                }
                Press {
                    width: 62
                    text: Math.round(win.zoom * 100) + "%"
                    onPressed: win.magnify(1, desk.width / 2, desk.height / 2)
                }
                Round {
                    name: "zoom-in"
                    label: "Larger"
                    size: 36
                    onPressed: win.magnify(win.zoom * 1.25, desk.width / 2, desk.height / 2)
                }
            }
        }

        // ---- Left: tools ----
        Rectangle {
            id: left
            y: top.height
            width: 108
            height: parent.height - y - colors.height
            z: 2
            color: "#14363F"
            Column {
                x: 8
                y: 10
                width: 92
                spacing: 10
                Grid {
                    columns: 2
                    spacing: 4
                    Repeater {
                        model: win.tools
                        Press {
                            required property var modelData
                            width: 44
                            implicitHeight: 42
                            on: win.tool === modelData[0]
                            back: Theme.raised
                            Accessible.name: modelData[1]
                            onPressed: {
                                win.drop();
                                win.tool = modelData[0];
                            }
                            Rectangle {
                                // The line icons are white; on lit glass they need a dark ground.
                                visible: parent.on
                                anchors.centerIn: parent
                                width: 30
                                height: 30
                                radius: 4
                                color: "#C0082A33"
                            }
                            Symbol {
                                anchors.centerIn: parent
                                name: parent.modelData[2]
                                size: 22
                            }
                        }
                    }
                }
                Label {
                    width: parent.width
                    text: win.tools.find(t => t[0] === win.tool)[1]
                    horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: Theme.small
                    color: Theme.mist
                }
                Column {
                    visible: !["fill", "pick", "select", "pencil"].includes(win.tool)
                    width: parent.width
                    spacing: 3
                    Repeater {
                        model: [2, 5, 10, 20, 40]
                        Rectangle {
                            id: thick
                            required property int modelData
                            width: parent.width
                            height: 26
                            radius: 4
                            color: win.size === modelData ? Theme.main : over.containsMouse ? Theme.hover : Theme.raised
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: "Width " + modelData
                            Rectangle {
                                visible: win.tool !== "text"
                                anchors.centerIn: parent
                                width: 70
                                height: Math.min(20, Math.max(2, thick.modelData / 2))
                                radius: height / 2
                                color: win.size === thick.modelData ? Theme.ink : Theme.white
                            }
                            Label {
                                visible: win.tool === "text"
                                anchors.centerIn: parent
                                text: win.points(thick.modelData)
                                color: win.size === thick.modelData ? Theme.ink : Theme.white
                            }
                            MouseArea {
                                id: over
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: win.size = thick.modelData
                            }
                        }
                    }
                }
                Press {
                    visible: ["box", "round"].includes(win.tool)
                    width: parent.width
                    text: win.filled ? "Filled" : "Outline"
                    back: Theme.raised
                    onPressed: win.filled = !win.filled
                }
            }
        }
        // Letters in dots for each line width.
        function points(s: int): int {
            return ({
                    2: 16,
                    5: 24,
                    10: 36,
                    20: 60,
                    40: 100
                })[s] ?? 24;
        }

        // ---- The table with the picture ----
        Rectangle {
            id: desk
            property bool busy: false
            anchors.fill: parent
            anchors.topMargin: top.height
            anchors.leftMargin: left.width
            anchors.bottomMargin: colors.height
            color: "#3B4E55"
            clip: true
            onWidthChanged: win.hold()
            onHeightChanged: win.hold()

            Item {
                id: paper
                width: base.width * win.zoom
                height: base.height * win.zoom
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: -1
                    color: "white"
                    border.color: "#021217"
                }
                Item {
                    scale: win.zoom
                    transformOrigin: Item.TopLeft
                    width: base.width
                    height: base.height
                    clip: true
                    Canvas {
                        id: base
                        property var after: null
                        readonly property var ctx: available ? getContext("2d") : null
                        width: 960
                        height: 600
                        smooth: win.zoom < 1
                        renderTarget: Canvas.Image
                        renderStrategy: Canvas.Immediate
                        onImageLoaded: {
                            const url = "file://" + getter.to;
                            if (!win.got || !isImageLoaded(url) && !isImageError(url))
                                return;
                            const then = win.got, bad = isImageError(url) || getContext("2d").createImageData(url).width < 1;
                            win.got = null;
                            if (bad)
                                win.lost?.();
                            else
                                then(getContext("2d").createImageData(url), said.text);
                            unloadImage(url);
                            Quickshell.execDetached(["rm", "-f", getter.to]);
                        }
                        onPaint: {
                            const c = getContext("2d");
                            if (after) {
                                const f = after;
                                after = null;
                                c.reset();
                                f(c);
                            }
                        }
                    }
                    Canvas {
                        id: piece
                        property var after: null
                        // It left a hole in the picture.
                        property bool cut: false
                        visible: false
                        smooth: win.zoom < 1
                        renderTarget: Canvas.Image
                        renderStrategy: Canvas.Immediate
                        onPaint: {
                            const c = getContext("2d");
                            if (after) {
                                const f = after;
                                after = null;
                                c.reset();
                                c.clearRect(0, 0, width, height);
                                f(c);
                            }
                        }
                    }
                }
                // Its edge has the same width at every size.
                Rectangle {
                    visible: piece.visible
                    x: piece.x * win.zoom - 1
                    y: piece.y * win.zoom - 1
                    width: piece.width * win.zoom + 2
                    height: piece.height * win.zoom + 2
                    color: "transparent"
                    border.color: "#0E7386"
                    border.width: 2
                }
                TextInput {
                    id: words
                    property color ink
                    visible: false
                    // Where the text goes, in dots of the picture.
                    property real px
                    property real py
                    x: px * win.zoom
                    y: py * win.zoom
                    width: Math.max(40, contentWidth + 20)
                    color: ink
                    font.family: Theme.font
                    font.weight: Font.Medium
                    font.pixelSize: Math.max(4, win.points(win.size) * win.zoom)
                    Accessible.name: "Text"
                    onAccepted: win.drop()
                    Keys.onEscapePressed: {
                        text = "";
                        win.drop();
                    }
                    function put(): void {
                        const t = text;
                        visible = false;
                        text = "";
                        if (!t)
                            return;
                        const s = win.points(win.size);
                        win.begin();
                        win.guard(px - 4, py - 4, contentWidth / win.zoom + s * t.length + 8, s * 1.6 + 8);
                        base.ctx.fillStyle = String(ink);
                        base.ctx.font = "500 " + s + "px " + Theme.font;
                        base.ctx.textBaseline = "alphabetic";
                        base.ctx.fillText(t, px, py + baselineOffset / win.zoom);
                        base.requestPaint();
                        win.commit();
                    }
                    Rectangle {
                        z: -1
                        anchors.fill: parent
                        anchors.margins: -4
                        color: "transparent"
                        border.color: "#0E7386"
                    }
                }
            }
            // Shapes while they are being pulled, in dots of the screen.
            Canvas {
                id: sketch
                property var shape: null
                visible: shape !== null
                anchors.fill: parent
                renderTarget: Canvas.Image
                renderStrategy: Canvas.Immediate
                onShapeChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d");
                    c.clearRect(0, 0, width, height);
                    if (!shape)
                        return;
                    c.save();
                    c.translate(paper.x, paper.y);
                    c.scale(win.zoom, win.zoom);
                    win.trace(c, shape);
                    c.restore();
                }
            }
            MouseArea {
                id: hand
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                hoverEnabled: true
                cursorShape: win.tool === "select" && over(mouseX, mouseY) ? Qt.SizeAllCursor : win.tool === "text" ? Qt.IBeamCursor : Qt.CrossCursor
                property point was
                property string doing: ""
                property color ink

                function at(x: real, y: real): point {
                    return Qt.point((x - paper.x) / win.zoom, (y - paper.y) / win.zoom);
                }
                function over(x: real, y: real): bool {
                    const p = at(x, y);
                    return piece.visible && p.x >= piece.x && p.y >= piece.y && p.x < piece.x + piece.width && p.y < piece.y + piece.height;
                }
                function dab(a: point, b: point): void {
                    const c = base.ctx, pencil = win.tool === "pencil", s = pencil ? 1 : win.tool === "eraser" ? win.size * 2 : win.size;
                    win.guard(Math.min(a.x, b.x) - s, Math.min(a.y, b.y) - s, Math.abs(a.x - b.x) + 2 * s, Math.abs(a.y - b.y) + 2 * s);
                    if (pencil) {
                        // Whole dots, for careful work.
                        c.fillStyle = String(ink);
                        const n = Math.max(1, Math.ceil(Math.max(Math.abs(b.x - a.x), Math.abs(b.y - a.y))));
                        for (let i = 0; i <= n; i++)
                            c.fillRect(Math.floor(a.x + (b.x - a.x) * i / n), Math.floor(a.y + (b.y - a.y) * i / n), 1, 1);
                    } else {
                        c.strokeStyle = String(ink);
                        c.lineWidth = s;
                        c.lineCap = "round";
                        c.lineJoin = "round";
                        c.beginPath();
                        c.moveTo(a.x, a.y);
                        c.lineTo(b.x + (a.x === b.x && a.y === b.y ? 0.01 : 0), b.y);
                        c.stroke();
                    }
                    base.requestPaint();
                }
                onPressed: e => {
                    const p = at(e.x, e.y);
                    // What is being filled must not change meanwhile.
                    if (getter.running)
                        return;
                    desk.forceActiveFocus();
                    if (e.button === Qt.MiddleButton) {
                        doing = "move";
                        was = Qt.point(e.x - paper.x, e.y - paper.y);
                        return;
                    }
                    const inside = p.x >= 0 && p.y >= 0 && p.x < base.width && p.y < base.height;
                    ink = win.tool === "eraser" ? win.rear : e.button === Qt.RightButton ? win.rear : win.front;
                    const x = Math.floor(p.x), y = Math.floor(p.y);
                    if (win.tool === "select") {
                        if (over(e.x, e.y)) {
                            doing = "carry";
                            was = Qt.point(p.x - piece.x, p.y - piece.y);
                            return;
                        }
                        win.drop();
                        doing = "frame";
                    } else if (win.tool === "text") {
                        const open = words.visible;
                        win.drop();
                        if (open || !inside)
                            return;
                        words.ink = ink;
                        words.px = p.x;
                        words.py = p.y - win.points(win.size) * 0.7;
                        words.visible = true;
                        words.forceActiveFocus();
                        return;
                    } else if (win.tool === "fill" || win.tool === "pick") {
                        if (!inside)
                            return;
                        if (win.tool === "pick") {
                            const d = base.ctx.getImageData(x, y, 1, 1).data, c = Qt.rgba(d[0] / 255, d[1] / 255, d[2] / 255, 1);
                            if (e.button === Qt.RightButton)
                                win.rear = c;
                            else
                                win.front = c;
                            return;
                        }
                        win.flood(x, y, ink);
                        return;
                    } else if (["line", "box", "round"].includes(win.tool))
                        doing = "shape";
                    else {
                        doing = "stroke";
                        win.begin();
                        dab(p, p);
                    }
                    was = p;
                    desk.busy = true;
                }
                onPositionChanged: e => {
                    const p = at(e.x, e.y);
                    if (doing === "move") {
                        paper.x = e.x - was.x;
                        paper.y = e.y - was.y;
                        win.hold();
                    } else if (doing === "carry") {
                        piece.x = Math.round(p.x - was.x);
                        piece.y = Math.round(p.y - was.y);
                    } else if (doing === "stroke") {
                        dab(was, p);
                        was = p;
                    } else if (doing) {
                        let dx = p.x - was.x, dy = p.y - was.y;
                        if (e.modifiers & Qt.ShiftModifier) {
                            // Square, circle, or a straight line.
                            const m = Math.max(Math.abs(dx), Math.abs(dy));
                            if (win.tool !== "line")
                                [dx, dy] = [Math.sign(dx) * m, Math.sign(dy) * m];
                            else if (Math.abs(dx) > 2 * Math.abs(dy))
                                dy = 0;
                            else if (Math.abs(dy) > 2 * Math.abs(dx))
                                dx = 0;
                            else
                                [dx, dy] = [Math.sign(dx) * m, Math.sign(dy) * m];
                        }
                        sketch.shape = {
                            kind: doing === "frame" ? "frame" : win.tool,
                            x: was.x,
                            y: was.y,
                            w: dx,
                            h: dy,
                            ink: String(ink),
                            size: win.size,
                            filled: win.filled
                        };
                    }
                }
                onReleased: {
                    const s = sketch.shape;
                    sketch.shape = null;
                    if (doing === "stroke")
                        win.commit();
                    else if (doing === "frame" && s) {
                        const x = Math.max(0, Math.round(Math.min(s.x, s.x + s.w))), y = Math.max(0, Math.round(Math.min(s.y, s.y + s.h)));
                        win.lift(x, y, Math.min(base.width, Math.round(Math.max(s.x, s.x + s.w))) - x, Math.min(base.height, Math.round(Math.max(s.y, s.y + s.h))) - y);
                    } else if (doing === "shape" && s) {
                        win.begin();
                        win.guard(Math.min(s.x, s.x + s.w) - s.size, Math.min(s.y, s.y + s.h) - s.size, Math.abs(s.w) + 2 * s.size, Math.abs(s.h) + 2 * s.size);
                        win.trace(base.ctx, s);
                        base.requestPaint();
                        win.commit();
                    }
                    doing = "";
                    desk.busy = false;
                }
                onWheel: e => {
                    if (e.modifiers & Qt.ControlModifier)
                        win.magnify(win.zoom * Math.pow(1.25, e.angleDelta.y / 120), e.x, e.y);
                    else {
                        const side = e.modifiers & Qt.ShiftModifier;
                        paper.x += side ? e.angleDelta.y / 2 : e.angleDelta.x / 2;
                        paper.y += side ? 0 : e.angleDelta.y / 2;
                        win.hold();
                    }
                }
            }
            // Bars to move a picture that is larger than the window.
            component Bar: Rectangle {
                id: slot
                property bool flat: false
                readonly property real room: (flat ? desk.width : desk.height) - 4
                readonly property real all: (flat ? paper.width : paper.height) + 40
                readonly property real start: 20 - (flat ? paper.x : paper.y)
                visible: all > room + 4
                color: "#50021217"
                radius: 5
                Rectangle {
                    x: slot.flat ? slot.start / slot.all * slot.room : 2
                    y: slot.flat ? 2 : slot.start / slot.all * slot.room
                    width: slot.flat ? slot.room * slot.room / slot.all : 8
                    height: slot.flat ? 8 : slot.room * slot.room / slot.all
                    radius: 4
                    color: grip.containsMouse || grip.pressed ? "#FFFFFF" : "#C0E8F0F2"
                    MouseArea {
                        id: grip
                        anchors.fill: parent
                        anchors.margins: -3
                        hoverEnabled: true
                        property real from
                        onPressed: e => from = slot.flat ? e.x : e.y
                        onPositionChanged: e => {
                            if (!pressed)
                                return;
                            const d = ((slot.flat ? e.x : e.y) - from) * slot.all / slot.room;
                            if (slot.flat)
                                paper.x -= d;
                            else
                                paper.y -= d;
                            win.hold();
                        }
                    }
                }
            }
            Bar {
                anchors.right: parent.right
                width: 12
                height: parent.height
            }
            Bar {
                flat: true
                anchors.bottom: parent.bottom
                height: 12
                width: parent.width
            }
        }
        // Done by our program, because it looks at every dot.
        function flood(x: int, y: int, ink: color): void {
            if (getter.running || !base.save(scrap + ".png", Qt.size(base.width, base.height)))
                return;
            fetch(["sh", "-c", 'exec revive paint-fill "$0" "$6" "$1" "$2" "$3" "$4" "$5"', scrap + ".png", x, y, ...[ink.r, ink.g, ink.b].map(v => Math.round(v * 255))].map(String), (d, where) => {
                const a = JSON.parse(where);
                begin();
                guard(a.x, a.y, a.w - 1, a.h - 1);
                base.ctx.drawImage(d, a.x, a.y);
                base.requestPaint();
                commit();
            });
        }
        function trace(c: var, s: var): void {
            c.beginPath();
            if (s.kind === "frame") {
                c.strokeStyle = "#0E7386";
                c.lineWidth = 1.5 / zoom;
                c.strokeRect(s.x, s.y, s.w, s.h);
                return;
            }
            c.strokeStyle = c.fillStyle = s.ink;
            c.lineWidth = s.size;
            c.lineCap = "round";
            c.lineJoin = "miter";
            const x = Math.min(s.x, s.x + s.w), y = Math.min(s.y, s.y + s.h), w = Math.abs(s.w), h = Math.abs(s.h);
            if (s.kind === "line") {
                c.moveTo(s.x, s.y);
                c.lineTo(s.x + s.w, s.y + s.h);
                c.stroke();
                return;
            }
            if (s.kind === "box")
                c.rect(x, y, w, h);
            else
                c.ellipse(x, y, w, h);
            if (s.filled)
                c.fill();
            else
                c.stroke();
        }

        // ---- Bottom: colors ----
        Rectangle {
            id: colors
            anchors.bottom: parent.bottom
            width: parent.width
            height: 78
            z: 2
            color: "#14363F"
            readonly property var all: ["#1A1A1A", "#7A7F83", "#8B1A22", "#E0322B", "#F2792B", "#F7D038", "#3E9B4F", "#1C9C96", "#2A78C4", "#3A3F9E", "#8A46A8", "#D6408C", "#7A4A24", "#FFFFFF", "#C4C9CC", "#C98A8A", "#F7A8A2", "#F9C08A", "#FBF0A6", "#A9DE9C", "#9FE3E0", "#A7D0F5", "#A9ACE4", "#D3A9E6", "#F5B3D3", "#D9B48A"]
            // The two colors in use: left and right mouse button.
            Item {
                x: 18
                y: 12
                width: 72
                height: 54
                Rectangle {
                    x: 26
                    y: 20
                    width: 40
                    height: 34
                    radius: 4
                    color: win.rear
                    border.color: "#021217"
                    border.width: 2
                }
                Rectangle {
                    width: 40
                    height: 34
                    radius: 4
                    color: win.front
                    border.color: "#F2F6F7"
                    border.width: 2
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: [win.front, win.rear] = [win.rear, win.front]
                }
            }
            Grid {
                x: 108
                anchors.verticalCenter: parent.verticalCenter
                columns: 13
                spacing: 4
                Repeater {
                    model: colors.all
                    Rectangle {
                        id: pot
                        required property string modelData
                        width: 28
                        height: 28
                        radius: 4
                        color: modelData
                        border.width: near.containsMouse || activeFocus ? 3 : 1
                        border.color: near.containsMouse || activeFocus ? Theme.light : "#021217"
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "Color " + modelData
                        Keys.onReturnPressed: win.front = modelData
                        Keys.onSpacePressed: win.front = modelData
                        MouseArea {
                            id: near
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            onClicked: e => {
                                if (e.button === Qt.RightButton)
                                    win.rear = pot.modelData;
                                else
                                    win.front = pot.modelData;
                            }
                        }
                    }
                }
            }
            Press {
                x: 540
                anchors.verticalCenter: parent.verticalCenter
                text: "Mix..."
                back: Theme.raised
                onPressed: mixer.visible = !mixer.visible
            }
            Label {
                anchors.right: parent.right
                anchors.rightMargin: 14
                height: parent.height
                color: Theme.mist
                text: {
                    const p = hand.at(hand.mouseX, hand.mouseY);
                    return (hand.containsMouse && p.x >= 0 && p.y >= 0 && p.x < base.width && p.y < base.height ? Math.floor(p.x) + ", " + Math.floor(p.y) + "   " : "") + base.width + " x " + base.height;
                }
            }
        }
        Rectangle {
            id: mixer
            visible: false
            z: 3
            x: 540
            y: parent.height - colors.height - height - 8
            width: 300
            height: 170
            radius: Theme.round
            color: "#16323A"
            border.color: Theme.edge
            function set(h: real, s: real, v: real): void {
                win.front = Qt.hsva(Math.min(0.999, h), s, v, 1);
            }
            property real hue: 0
            readonly property color now: win.front
            onNowChanged: if (now.hsvHue >= 0 && now.hsvSaturation > 0.01)
                hue = now.hsvHue
            MouseArea {
                anchors.fill: parent
            }
            Column {
                x: 16
                y: 14
                width: parent.width - 32
                spacing: 6
                Repeater {
                    model: ["Hue", "Strength", "Brightness"]
                    Item {
                        id: line
                        required property string modelData
                        required property int index
                        width: parent.width
                        height: 44
                        Label {
                            text: line.modelData
                            font.pixelSize: Theme.small
                            color: Theme.mist
                        }
                        Slide {
                            y: 18
                            width: parent.width
                            label: line.modelData
                            live: true
                            value: [mixer.hue, win.front.hsvSaturation, win.front.hsvValue][line.index]
                            onMoved: to => {
                                const c = [mixer.hue, win.front.hsvSaturation, win.front.hsvValue];
                                c[line.index] = to;
                                if (line.index === 0)
                                    mixer.hue = to;
                                mixer.set(c[0], c[1], c[2]);
                            }
                        }
                    }
                }
            }
        }

        // ---- Pictures to open ----
        Rectangle {
            id: shelf
            visible: false
            z: 4
            anchors.fill: parent
            color: Theme.paper
            Keys.onEscapePressed: visible = false
            onVisibleChanged: if (visible)
                forceActiveFocus()
            Label {
                x: 20
                height: 56
                text: "Your pictures"
                font.pixelSize: Theme.title
                font.weight: Font.DemiBold
            }
            Press {
                anchors.right: parent.right
                anchors.rightMargin: 16
                y: 10
                text: "Cancel"
                back: Theme.raised
                onPressed: shelf.visible = false
            }
            GridView {
                anchors.fill: parent
                anchors.margins: 16
                anchors.topMargin: 60
                anchors.bottomMargin: 44
                clip: true
                cellWidth: Math.floor(width / Math.max(2, Math.floor(width / 190)))
                cellHeight: 160
                boundsBehavior: Flickable.StopAtBounds
                model: FolderListModel {
                    id: pictures
                    folder: shelf.visible ? "file://" + win.home + "/Pictures" : ""
                    nameFilters: ["*.png", "*.jpg", "*.jpeg", "*.bmp", "*.gif", "*.webp"]
                    showDirs: false
                    sortField: FolderListModel.Time
                }
                delegate: Rectangle {
                    id: shot
                    required property string fileName
                    required property string filePath
                    required property url fileUrl
                    width: GridView.view.cellWidth
                    height: 160
                    radius: Theme.control
                    color: point.containsMouse ? Theme.hover : "transparent"
                    Image {
                        x: 10
                        y: 10
                        width: parent.width - 20
                        height: 116
                        source: shot.fileUrl
                        sourceSize: Qt.size(240, 0)
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                    }
                    Label {
                        x: 8
                        y: 132
                        width: parent.width - 16
                        horizontalAlignment: Text.AlignHCenter
                        text: shot.fileName
                    }
                    MouseArea {
                        id: point
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            shelf.visible = false;
                            win.open(shot.filePath, false);
                        }
                    }
                }
            }
            Label {
                x: 20
                anchors.bottom: parent.bottom
                height: 40
                color: Theme.mist
                text: pictures.count === 0 ? "There are no pictures in your Pictures folder. In Files, right-click any picture and choose Open with." : "For a picture somewhere else: right-click it in Files and choose Open with."
            }
        }
        Question {
            id: ask
            z: 5
            onShut: desk.forceActiveFocus()
        }
    }
}
