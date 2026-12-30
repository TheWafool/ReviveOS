// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-files
import QtQuick
import Quickshell
import Quickshell.Io
import Qt.labs.folderlistmodel

ShellRoot {
    App {
        id: win
        readonly property string home: Quickshell.env("HOME")
        readonly property string bin: home + "/.local/share/Trash/files"
        readonly property bool binned: dir === bin || dir.startsWith(bin + "/")

        property string dir: {
            const wish = (Quickshell.env("REVIVE_ARGS") ?? "").split("\n")[0].replace(/^file:\/\//, "");
            return wish.startsWith("/") ? decodeURIComponent(wish.replace(/(.)\/$/, "$1")) : home;
        }
        property var past: []
        property var ahead: []
        property var drives: []
        property bool list: false
        property bool hidden: false
        // What a search found stands in for the folder.
        property bool seeking: false
        property var picked: []
        property var cut: []
        // The last things done, newest last: [what it was, function that takes it back].
        property var undo: []
        property int from: 0
        property string wrong: ""

        title: name(dir)
        implicitWidth: 960
        implicitHeight: 620
        page: dir
        pages: [[home, "Home", "user-home"], [home + "/Desktop", "Desktop", "user-desktop"], [home + "/Documents", "Documents", "folder-documents"], [home + "/Downloads", "Downloads", "folder-downloads"], [home + "/Music", "Music", "folder-music"], [home + "/Pictures", "Pictures", "folder-pictures"], [home + "/Videos", "Videos", "folder-videos"], [bin, "Trash", "user-trash"], ...drives.map(d => [d.at || d.dev, d.name, d.out ? "drive-removable-media" : "drive-harddisk"])]
        onPageChanged: {
            const d = drives.find(d => page === d.dev);
            if (d)
                mount.go(d);
            else if (page !== dir && page.startsWith("/"))
                go(page);
        }

        function name(path: string): string {
            return pages.find(p => p[0] === path)?.[1] ?? (path.split("/").pop() || "This PC");
        }
        function go(to: string): void {
            if (to !== dir) {
                past = [...past, dir];
                ahead = [];
                dir = to;
            }
            page = to;
            settle();
        }
        function settle(): void {
            search.text = "";
            seeking = false;
            picked = [];
            grid.currentIndex = -1;
            grid.contentY = 0;
            grid.forceActiveFocus();
        }
        function step(back: bool): void {
            const l = back ? past : ahead;
            if (l.length === 0)
                return;
            const to = l[l.length - 1];
            if (back) {
                ahead = [...ahead, dir];
                past = l.slice(0, -1);
            } else {
                past = [...past, dir];
                ahead = l.slice(0, -1);
            }
            dir = to;
            page = to;
            settle();
        }
        function up(): void {
            if (dir !== "/" && dir !== bin)
                go(dir.replace(/\/[^/]+$/, "") || "/");
        }

        // The folder's entries, or the found ones.
        readonly property var model: seeking ? found : files
        function at(i: int): var {
            if (i < 0 || i >= model.count)
                return null;
            return seeking ? found.get(i) : {
                filePath: files.get(i, "filePath"),
                fileName: files.get(i, "fileName"),
                fileSuffix: files.get(i, "fileSuffix"),
                fileIsDir: files.get(i, "fileIsDir"),
                fileSize: files.get(i, "fileSize")
            };
        }
        function chosen(): var {
            const s = new Set(picked), out = [];
            for (let i = 0; i < model.count; i++) {
                const f = at(i);
                if (s.has(f.filePath))
                    out.push(f);
            }
            return out;
        }
        function range(a: int, b: int): var {
            const out = [];
            for (let i = Math.min(a, b); i <= Math.max(a, b); i++)
                out.push(at(i).filePath);
            return out;
        }
        function pick(i: int, keys: int): void {
            const f = at(i);
            if (!f)
                return;
            if (keys & Qt.ShiftModifier)
                picked = range(from, i);
            else if (keys & Qt.ControlModifier)
                picked = picked.includes(f.filePath) ? picked.filter(p => p !== f.filePath) : [...picked, f.filePath];
            else
                picked = [f.filePath];
            if (!(keys & Qt.ShiftModifier))
                from = i;
            grid.currentIndex = i;
        }
        function open(f: var): void {
            if (!f)
                return;
            if (f.fileIsDir)
                go(f.filePath);
            else if (!binned)
                Quickshell.execDetached(["revive", "desk", "open", "xdgopen", "xdg-open", f.filePath]);
        }

        function links(paths: var): string {
            return paths.map(p => "file://" + p.split("/").map(encodeURIComponent).join("/")).join("\r\n") + "\r\n";
        }
        function paths(text: string): var {
            return text.split(/\r?\n/).filter(l => l.startsWith("file://")).map(l => decodeURIComponent(l.slice(7)));
        }
        function copy(take: bool): void {
            if (picked.length === 0)
                return;
            cut = take ? picked : [];
            Quickshell.execDetached(["sh", "-c", "printf %s \"$1\" | wl-copy --type text/uri-list", "sh", links(picked)]);
        }
        function paste(): void {
            clip.running = true;
        }
        function bring(list: var, to: string, take: bool): void {
            list = list.filter(p => p !== to);
            if (list.length === 0)
                return;
            const home = list[0].replace(/\/[^/]+$/, "") || "/";
            job.start(take ? "Moving" : "Copying", [take ? "move" : "copy", to, ...list], made => {
                if (to === dir)
                    picked = made;
                if (take)
                    note("moving", () => job.start("Moving back", ["move", home, ...made]));
                else
                    note("copying", () => job.start("Undoing", ["trash", ...made]));
            });
        }
        function trash(): void {
            if (picked.length === 0)
                return;
            if (binned)
                return ask.show("Delete " + count(picked.length) + " forever?", "This cannot be undone.", null, "Delete", () => job.start("Deleting", ["delete", ...picked]));
            job.start("Moving to the trash", ["trash", ...picked], made => note("deleting", () => job.start("Restoring", ["restore", ...made])));
            picked = [];
        }
        function rename(): void {
            const f = chosen()[0];
            if (!f || picked.length !== 1)
                return;
            ask.show("Rename", "", f.fileName, "Rename", to => {
                if (to !== f.fileName)
                    job.start("Renaming", ["rename", f.filePath, to], made => {
                        picked = made;
                        note("renaming", () => job.start("Undoing", ["rename", made[0], f.fileName]));
                    });
            });
        }
        function folder(): void {
            ask.show("New folder", "", "New folder", "Create", to => {
                if (to.includes("/"))
                    wrong = "A name cannot have a / in it.";
                else
                    job.start("Creating", ["folder", dir + "/" + to], made => picked = made);
            });
        }
        function note(what: string, back: var): void {
            undo = [...undo.slice(-19), [what, back]];
        }
        function back(): void {
            const last = undo[undo.length - 1];
            if (!last)
                return;
            undo = undo.slice(0, -1);
            last[1]();
        }
        function count(n: int): string {
            return n === 1 ? "1 item" : n + " items";
        }
        function bytes(n: real): string {
            if (n < 1000)
                return n + " B";
            const u = ["KB", "MB", "GB", "TB"];
            let i = -1;
            while (n >= 1000 && i < 3) {
                n /= 1000;
                i++;
            }
            return (n < 10 ? n.toFixed(1) : Math.round(n)) + " " + u[i];
        }
        function icon(f: var): string {
            if (!f)
                return "";
            if (!f.fileIsDir)
                return System.picture(f.filePath, f.fileSuffix ?? "", false);
            const own = pages.find(p => p[0] === f.filePath && p[2].startsWith("folder"));
            return Quickshell.iconPath(own ? own[2] : f.filePath === home + "/Desktop" ? "user-desktop" : "folder", "folder");
        }

        function options(): void {
            const one = chosen()[0], many = picked.length;
            let l = [];
            if (binned) {
                if (many > 0)
                    l = [["Restore", () => job.start("Restoring", ["restore", ...picked])], ["Delete forever", () => trash()]];
                if (model.count > 0 && dir === bin)
                    l.push(["Empty the trash", () => ask.show("Empty the trash?", "Everything in it is deleted forever.", null, "Empty", () => job.start("Emptying the trash", ["delete", ...range(0, files.count - 1)]))]);
            } else if (many > 0) {
                if (many === 1) {
                    l.push(["Open", () => open(one)]);
                    if (!one.fileIsDir)
                        l.push(["Open with...", () => withApp.show(one.filePath)]);
                    if (seeking)
                        l.push(["Show in its folder", () => {
                                go(one.filePath.replace(/\/[^/]+$/, "") || "/");
                                picked = [one.filePath];
                            }]);
                }
                l.push(["Cut", () => copy(true)], ["Copy", () => copy(false)]);
                if (many === 1)
                    l.push(["Rename", () => rename()]);
                l.push(["Move to trash", () => trash()]);
            } else {
                l = [["New folder", () => folder()], ["Paste", () => paste()], ["Select all", () => picked = range(0, model.count - 1)], ["Open a terminal here", () => Quickshell.execDetached({
                            command: ["revive", "desk", "open", "revive-terminal", "revive", "app", "terminal"],
                            workingDirectory: dir
                        })]];
            }
            if (undo.length > 0 && !binned)
                l.push(["Undo " + undo[undo.length - 1][0], () => back()]);
            l.push([hidden ? "Hide hidden files" : "Show hidden files", () => hidden = !hidden]);
            menu.show(spot, l);
        }

        FolderListModel {
            id: files
            folder: win.links([win.dir]).trim()
            showDirsFirst: true
            showHidden: win.hidden
            sortCaseSensitive: false
            sortField: FolderListModel.Name
        }
        ListModel {
            id: found
        }
        // Tells when a drive comes or goes.
        FolderListModel {
            folder: "file:///dev/disk/by-uuid"
            onCountChanged: lsblk.running = true
        }
        Process {
            id: lsblk
            command: ["revive", "files", "drives"]
            running: true
            stdout: StdioCollector {
                onStreamFinished: win.drives = JSON.parse(text || "[]")
            }
        }
        Process {
            id: mount
            property var drive
            function go(d: var): void {
                drive = d;
                command = ["udisksctl", "mount", "-b", d.dev];
                running = true;
            }
            stdout: StdioCollector {
                onStreamFinished: {
                    const at = text.match(/ at (\/.*?)\.?\s*$/)?.[1];
                    if (at)
                        win.go(at);
                    lsblk.running = true;
                }
            }
            stderr: StdioCollector {
                onStreamFinished: if (text.trim()) {
                    win.wrong = "This drive could not be opened. " + text.trim().split(": ").pop();
                    win.page = win.dir;
                }
            }
        }
        Process {
            id: eject
            property string at
            stderr: StdioCollector {
                onStreamFinished: if (text.trim())
                    win.wrong = "The drive is still in use. Close what is open from it, then try again."
            }
            onExited: code => {
                lsblk.running = true;
                if (code === 0) {
                    if (win.dir.startsWith(at))
                        win.go(win.home);
                    win.wrong = "";
                }
            }
        }
        Process {
            id: clip
            command: ["wl-paste", "--no-newline", "--type", "text/uri-list"]
            stdout: StdioCollector {
                onStreamFinished: {
                    const l = win.paths(text);
                    const take = l.length > 0 && l.join() === win.cut.join();
                    win.bring(l, win.dir, take);
                    if (take)
                        win.cut = [];
                }
            }
        }
        Process {
            id: seek
            stdout: SplitParser {
                onRead: t => found.append(JSON.parse(t))
            }
        }
        Timer {
            id: pause
            interval: 300
            onTriggered: {
                seek.running = false;
                found.clear();
                win.picked = [];
                win.seeking = search.text.trim() !== "";
                if (win.seeking) {
                    seek.command = ["revive", "files", "find", win.dir, search.text];
                    seek.running = true;
                }
            }
        }
        // One change at a time. More of them wait.
        Process {
            id: job
            property string what
            property real part: -1
            property string item
            property var after
            property var made: []
            property string trouble
            property var queue: []
            function start(name: string, args: var, then = null): void {
                if (running) {
                    queue = [...queue, [name, args, then]];
                    return;
                }
                what = name;
                part = -1;
                item = "";
                made = [];
                trouble = "";
                after = then;
                win.wrong = "";
                command = ["revive", "files", ...args];
                running = true;
            }
            stdout: SplitParser {
                onRead: t => {
                    const v = JSON.parse(t);
                    if (v.made)
                        job.made = [...job.made, ...v.made];
                    else {
                        job.part = v.at;
                        job.item = v.name;
                    }
                }
            }
            stderr: SplitParser {
                onRead: t => job.trouble = t.replace(/\x1b\[[0-9;]*m/g, "").replace(/^xx /, "")
            }
            onExited: code => {
                if (code !== 0)
                    win.wrong = trouble || "That did not work.";
                else if (after && made.length > 0)
                    after(made);
                const next = queue[0];
                queue = queue.slice(1);
                if (next)
                    start(...next);
            }
        }

        component Tool: Press {
            property string symbol
            icon: symbol ? Quickshell.iconPath(symbol) : ""
            implicitWidth: 36
            opacity: enabled ? 1 : 0.35
        }

        Item {
            id: top
            width: parent.width
            height: 54
            Row {
                id: left
                x: 12
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Tool {
                    symbol: "go-previous"
                    enabled: win.past.length > 0
                    Accessible.name: "Back"
                    onPressed: win.step(true)
                }
                Tool {
                    symbol: "go-next"
                    enabled: win.ahead.length > 0
                    Accessible.name: "Forward"
                    onPressed: win.step(false)
                }
                Tool {
                    symbol: "go-up"
                    enabled: win.dir !== "/" && win.dir !== win.bin
                    Accessible.name: "Up"
                    onPressed: win.up()
                }
            }
            // Where we are: each folder on the way is a button.
            Rectangle {
                id: way
                x: left.x + left.width + 8
                width: right.x - x - 10
                height: 38
                anchors.verticalCenter: parent.verticalCenter
                radius: 4
                color: Theme.sunken
                border.color: Theme.edge
                clip: true
                MouseArea {
                    anchors.fill: parent
                    onClicked: address.edit()
                }
                Row {
                    visible: !address.visible
                    // The end of a long way counts most.
                    x: Math.min(4, way.width - width - 8)
                    anchors.verticalCenter: parent.verticalCenter
                    Repeater {
                        model: {
                            const base = [win.bin, win.home, ...win.drives.map(d => d.at).filter(a => a)].find(b => win.dir === b || win.dir.startsWith(b + "/")) ?? "";
                            const out = [[base || "/", base ? win.name(base) : "This PC"]];
                            let at = base;
                            for (const p of win.dir.slice(base.length).split("/").filter(p => p)) {
                                at += "/" + p;
                                out.push([at, p]);
                            }
                            return out;
                        }
                        Row {
                            id: crumb
                            required property var modelData
                            required property int index
                            Label {
                                visible: crumb.index > 0
                                height: 30
                                text: "›"
                                color: Theme.mist
                                font.pixelSize: 17
                            }
                            Press {
                                implicitHeight: 30
                                implicitWidth: Math.min(200, word.implicitWidth + 18)
                                text: crumb.modelData[1]
                                onPressed: win.go(crumb.modelData[0])
                                TextMetrics {
                                    id: size
                                    text: crumb.modelData[1]
                                    font.family: Theme.font
                                    font.pixelSize: Theme.text
                                    font.weight: Font.Medium
                                }
                                Item {
                                    id: word
                                    implicitWidth: size.width + 4
                                }
                                DropArea {
                                    anchors.fill: parent
                                    keys: ["text/uri-list"]
                                    onDropped: d => win.bring(win.paths(d.text || d.urls.join("\n")), crumb.modelData[0], d.source !== null && !(d.modifiers & Qt.ControlModifier))
                                }
                            }
                        }
                    }
                }
                Field {
                    id: address
                    visible: false
                    anchors.fill: parent
                    hint: "Folder"
                    function edit(): void {
                        text = win.dir;
                        visible = true;
                        grab();
                    }
                    onEntered: {
                        visible = false;
                        const to = text.trim().replace(/^~/, win.home).replace(/(.)\/+$/, "$1");
                        if (to.startsWith("/"))
                            win.go(to);
                    }
                    onEscaped: {
                        visible = false;
                        grid.forceActiveFocus();
                    }
                }
            }
            Row {
                id: right
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                Field {
                    id: search
                    width: Math.min(210, win.width * 0.2)
                    hint: "Search here"
                    onTyped: pause.restart()
                    onEscaped: win.settle()
                    onEntered: {
                        win.pick(0, 0);
                        grid.forceActiveFocus();
                    }
                }
                Tool {
                    symbol: win.list ? "view-list-icons" : "view-list-details"
                    Accessible.name: win.list ? "Show as icons" : "Show as a list"
                    onPressed: win.list = !win.list
                }
                Tool {
                    symbol: "application-menu"
                    Accessible.name: "More"
                    onPressed: {
                        const p = mapToItem(ground, 0, height);
                        spot.x = p.x - 184;
                        spot.y = p.y;
                        win.options();
                    }
                }
            }
        }

        Rectangle {
            id: ground
            anchors.fill: parent
            anchors.topMargin: top.height
            anchors.bottomMargin: foot.height
            color: Theme.paper
            clip: true

            Item {
                id: spot
                width: 1
                height: 1
            }
            Menu {
                id: menu
                up: false
            }
            DropArea {
                anchors.fill: parent
                enabled: !win.binned && !win.seeking
                keys: ["text/uri-list"]
                onDropped: d => {
                    if (d.source === null)
                        win.bring(win.paths(d.urls.join("\n")), win.dir, false);
                }
            }

            // Titles of the list's columns, which also sort.
            Row {
                id: head
                visible: win.list && !win.seeking
                x: 12
                height: visible ? 32 : 0
                component Title: Rectangle {
                    property string text
                    property int field
                    readonly property bool on: files.sortField === field
                    height: 32
                    color: hover.hovered ? Theme.hover : "transparent"
                    HoverHandler {
                        id: hover
                    }
                    Label {
                        x: 8
                        height: parent.height
                        text: parent.text + (parent.on ? (files.sortReversed ? "  ↓" : "  ↑") : "")
                        color: Theme.mist
                        font.pixelSize: Theme.small
                        font.weight: Font.Medium
                    }
                    TapHandler {
                        onTapped: {
                            files.sortReversed = parent.on && !files.sortReversed;
                            files.sortField = parent.field;
                        }
                    }
                }
                Title {
                    text: "Name"
                    field: FolderListModel.Name
                    width: grid.width - 300
                }
                Title {
                    text: "Changed"
                    field: FolderListModel.Time
                    width: 180
                }
                Title {
                    text: "Size"
                    field: FolderListModel.Size
                    width: 110
                }
            }

            Label {
                anchors.centerIn: parent
                visible: win.model.count === 0 && !seek.running && files.status !== FolderListModel.Loading
                text: win.seeking ? "Nothing found" : win.binned ? "The trash is empty" : "This folder is empty"
                color: Theme.mist
                font.pixelSize: 16
            }

            GridView {
                id: grid
                anchors.fill: parent
                anchors.topMargin: head.height + (win.list ? 0 : 10)
                anchors.leftMargin: 12
                anchors.rightMargin: 14
                clip: true
                focus: true
                // The mouse draws a frame here instead of pushing the list.
                interactive: false
                keyNavigationEnabled: false
                currentIndex: -1
                model: win.model
                readonly property int across: win.list ? 1 : Math.max(1, Math.floor(width / 116))
                cellWidth: win.list ? width : Math.floor(width / across)
                cellHeight: win.list ? 36 : 122
                cacheBuffer: 300

                function scroll(by: real): void {
                    contentY = Math.max(0, Math.min(Math.max(0, contentHeight - height), contentY + by));
                }
                function walk(by: int, keys: int): void {
                    const i = currentIndex < 0 ? 0 : Math.max(0, Math.min(count - 1, currentIndex + by));
                    win.pick(i, keys & Qt.ShiftModifier);
                    positionViewAtIndex(i, GridView.Contain);
                }
                property string typed
                Timer {
                    id: forget
                    interval: 900
                    onTriggered: grid.typed = ""
                }
                Keys.onPressed: e => {
                    const ctrl = e.modifiers & Qt.ControlModifier, alt = e.modifiers & Qt.AltModifier;
                    e.accepted = true;
                    if (alt && e.key === Qt.Key_Left)
                        win.step(true);
                    else if (alt && e.key === Qt.Key_Right)
                        win.step(false);
                    else if ((alt && e.key === Qt.Key_Up) || e.key === Qt.Key_Backspace)
                        win.up();
                    else if (e.key === Qt.Key_Left)
                        walk(-1, e.modifiers);
                    else if (e.key === Qt.Key_Right)
                        walk(1, e.modifiers);
                    else if (e.key === Qt.Key_Up)
                        walk(-across, e.modifiers);
                    else if (e.key === Qt.Key_Down)
                        walk(across, e.modifiers);
                    else if (e.key === Qt.Key_Home)
                        walk(-count, e.modifiers);
                    else if (e.key === Qt.Key_End)
                        walk(count, e.modifiers);
                    else if (e.key === Qt.Key_PageUp)
                        walk(-across * Math.floor(height / cellHeight), e.modifiers);
                    else if (e.key === Qt.Key_PageDown)
                        walk(across * Math.floor(height / cellHeight), e.modifiers);
                    else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter)
                        win.open(win.chosen()[0]);
                    else if (e.key === Qt.Key_Space)
                        look.show(win.chosen()[0]);
                    else if (e.key === Qt.Key_Delete)
                        win.trash();
                    else if (e.key === Qt.Key_F2)
                        win.rename();
                    else if (e.key === Qt.Key_Escape)
                        win.seeking ? win.settle() : win.picked = [];
                    else if (ctrl && e.key === Qt.Key_N)
                        win.folder();
                    else if (ctrl && e.key === Qt.Key_A)
                        win.picked = win.range(0, count - 1);
                    else if (ctrl && e.key === Qt.Key_C)
                        win.copy(false);
                    else if (ctrl && e.key === Qt.Key_X)
                        win.copy(true);
                    else if (ctrl && e.key === Qt.Key_V)
                        win.binned || win.paste();
                    else if (ctrl && e.key === Qt.Key_Z)
                        win.back();
                    else if (ctrl && e.key === Qt.Key_H)
                        win.hidden = !win.hidden;
                    else if (ctrl && e.key === Qt.Key_F)
                        search.grab();
                    else if (ctrl && e.key === Qt.Key_L)
                        address.edit();
                    else if (ctrl && e.key === Qt.Key_W)
                        Qt.quit();
                    else if (!ctrl && !alt && e.text > " ") {
                        // Typing jumps to the first name that starts like this.
                        typed += e.text.toLowerCase();
                        forget.restart();
                        for (let i = 0; i < count; i++)
                            if (win.at(i).fileName.toLowerCase().startsWith(typed)) {
                                win.pick(i, 0);
                                positionViewAtIndex(i, GridView.Contain);
                                break;
                            }
                    } else
                        e.accepted = false;
                }

                delegate: Item {
                    id: file
                    required property int index
                    required property string fileName
                    required property string filePath
                    required property string fileSuffix
                    required property bool fileIsDir
                    required property real fileSize
                    required property var fileModified
                    readonly property bool on: win.picked.includes(filePath)
                    width: grid.cellWidth
                    height: grid.cellHeight
                    opacity: win.cut.includes(filePath) ? 0.5 : fileName.startsWith(".") ? 0.7 : 1

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: win.list ? 1 : 3
                        radius: Theme.control
                        color: file.on ? "#505ADDEA" : into.containsDrag ? "#805ADDEA" : hover.hovered ? Theme.raised : "transparent"
                        border.width: file.on || (grid.activeFocus && grid.currentIndex === file.index) ? 1 : 0
                        border.color: "#8BEAF4"
                    }
                    HoverHandler {
                        id: hover
                    }
                    Image {
                        id: face
                        readonly property int size: win.list ? 22 : 60
                        x: win.list ? 10 : (parent.width - size) / 2
                        y: win.list ? 7 : 12
                        width: size
                        height: size
                        sourceSize: Qt.size(size * 2, size * 2)
                        fillMode: Image.PreserveAspectFit
                        asynchronous: true
                        source: win.icon(file)
                    }
                    Label {
                        x: win.list ? 42 : 8
                        y: win.list ? 0 : 76
                        width: win.list ? parent.width - 300 - 42 : parent.width - 16
                        height: win.list ? parent.height : 38
                        horizontalAlignment: win.list ? Text.AlignLeft : Text.AlignHCenter
                        verticalAlignment: win.list ? Text.AlignVCenter : Text.AlignTop
                        wrapMode: win.list ? Text.NoWrap : Text.Wrap
                        maximumLineCount: win.list ? 1 : 2
                        elide: win.list ? Text.ElideMiddle : Text.ElideRight
                        text: file.fileName
                        font.pixelSize: 13
                    }
                    Label {
                        visible: win.list
                        x: parent.width - 292
                        width: 170
                        height: parent.height
                        color: Theme.mist
                        font.pixelSize: 13
                        text: visible ? Qt.formatDateTime(new Date(file.fileModified), "MMM d, yyyy  h:mm AP") : ""
                    }
                    Label {
                        visible: win.list
                        x: parent.width - 112
                        width: 100
                        height: parent.height
                        color: Theme.mist
                        font.pixelSize: 13
                        text: file.fileIsDir ? "Folder" : win.bytes(file.fileSize)
                    }

                    DropArea {
                        id: into
                        anchors.fill: parent
                        enabled: file.fileIsDir && !win.binned && !file.on
                        keys: ["text/uri-list"]
                        onDropped: d => win.bring(win.paths(d.urls.join("\n")), file.filePath, d.source !== null)
                    }
                    Item {
                        id: load
                        width: 1
                        height: 1
                        Drag.dragType: Drag.Automatic
                        Drag.active: hold.drag.active
                        Drag.supportedActions: Qt.CopyAction | Qt.MoveAction
                        Drag.mimeData: hold.drag.active ? {
                            "text/uri-list": win.links(win.picked)
                        } : {}
                    }
                    MouseArea {
                        id: hold
                        // Only the picture and the name, so a frame can start beside them.
                        x: win.list ? 0 : Math.max(0, parent.width / 2 - 46)
                        width: win.list ? parent.width - 300 : 92
                        height: parent.height
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        drag.target: load
                        drag.threshold: 10
                        onPressed: e => {
                            grid.forceActiveFocus();
                            if (!file.on || e.modifiers)
                                win.pick(file.index, e.modifiers);
                            grid.currentIndex = file.index;
                            face.grabToImage(r => load.Drag.imageSource = r.url);
                        }
                        onClicked: e => {
                            if (e.button === Qt.RightButton) {
                                const p = mapToItem(ground, e.x, e.y);
                                spot.x = p.x;
                                spot.y = p.y;
                                win.options();
                            } else if (!e.modifiers)
                                win.pick(file.index, 0);
                        }
                        onDoubleClicked: e => {
                            if (e.button === Qt.LeftButton)
                                win.open(win.at(file.index));
                        }
                    }
                }

                // Beside the files: a frame that selects, and the folder's own menu.
                MouseArea {
                    id: frame
                    z: -1
                    parent: grid
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    property real ax
                    property real ay
                    property bool wide: false
                    onPressed: e => {
                        grid.forceActiveFocus();
                        if (!(e.modifiers & Qt.ControlModifier))
                            win.picked = [];
                        ax = e.x;
                        ay = e.y + grid.contentY;
                        wide = false;
                    }
                    onPositionChanged: e => {
                        if (!(pressedButtons & Qt.LeftButton) || (!wide && Math.abs(e.x - ax) + Math.abs(e.y + grid.contentY - ay) < 8))
                            return;
                        wide = true;
                        if (e.y < 20)
                            grid.scroll(-14);
                        else if (e.y > height - 20)
                            grid.scroll(14);
                        const by = e.y + grid.contentY;
                        band.x = Math.min(ax, e.x);
                        band.width = Math.abs(ax - e.x);
                        band.y = Math.min(ay, by) - grid.contentY;
                        band.height = Math.abs(ay - by);
                        const out = [], w = grid.cellWidth, h = grid.cellHeight, t = Math.min(ay, by), l = band.x;
                        for (let r = Math.max(0, Math.floor(t / h)); r <= Math.floor(Math.max(ay, by) / h); r++)
                            for (let c = Math.floor(l / w); c <= Math.min(grid.across - 1, Math.floor((l + band.width) / w)); c++) {
                                const f = win.at(r * grid.across + c);
                                if (f)
                                    out.push(f.filePath);
                            }
                        win.picked = out;
                    }
                    onReleased: e => {
                        if (e.button === Qt.RightButton) {
                            const p = mapToItem(ground, e.x, e.y);
                            spot.x = p.x;
                            spot.y = p.y;
                            win.options();
                        }
                        wide = false;
                    }
                }
                WheelHandler {
                    onWheel: e => grid.scroll(-e.angleDelta.y)
                }
            }
            Rectangle {
                id: band
                parent: grid
                visible: frame.wide
                color: "#305ADDEA"
                border.color: Theme.light
            }
            // Where in the list we are.
            Rectangle {
                visible: grid.contentHeight > grid.height
                anchors.right: parent.right
                anchors.rightMargin: 3
                width: 8
                radius: 4
                color: grip.containsMouse || grip.pressed ? Theme.mist : "#50FFFFFF"
                height: Math.max(36, grid.height * grid.height / Math.max(1, grid.contentHeight))
                y: grid.y + (grid.height - height) * grid.contentY / Math.max(1, grid.contentHeight - grid.height)
                MouseArea {
                    id: grip
                    anchors.fill: parent
                    anchors.margins: -3
                    hoverEnabled: true
                    property real held
                    onPressed: e => held = e.y
                    onPositionChanged: e => {
                        if (pressed)
                            grid.scroll((e.y - held) * grid.contentHeight / grid.height);
                    }
                }
            }
        }

        // The bottom line: what is chosen, what is being done, what went wrong.
        Item {
            id: foot
            anchors.bottom: parent.bottom
            width: parent.width
            height: 40
            readonly property var drive: win.drives.find(d => d.at && win.dir.startsWith(d.at) && d.out) ?? null
            Label {
                x: 16
                height: parent.height
                width: parent.width - 32 - (tail.visible ? tail.width + 10 : 0)
                color: win.wrong ? Theme.amber : Theme.mist
                text: {
                    if (win.wrong)
                        return win.wrong;
                    if (job.running)
                        return job.what + (job.item ? " " + job.item : "") + (job.part >= 0 ? ", " + Math.round(job.part * 100) + "%" : "...");
                    if (seek.running)
                        return "Searching...";
                    if (win.picked.length === 0)
                        return win.count(win.model.count);
                    const l = win.chosen(), bytes = l.filter(f => !f.fileIsDir).reduce((a, f) => a + f.fileSize, 0);
                    return win.count(l.length) + " selected" + (bytes > 0 ? ", " + win.bytes(bytes) : "");
                }
            }
            Row {
                id: tail
                visible: children.some(c => c.visible)
                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                spacing: 6
                Press {
                    visible: job.running && job.part >= 0
                    implicitHeight: 30
                    text: "Stop"
                    back: Theme.raised
                    onPressed: {
                        job.trouble = "Stopped. What was already done stays.";
                        job.queue = [];
                        job.signal(2);
                    }
                }
                Press {
                    visible: foot.drive !== null
                    implicitHeight: 30
                    text: "Eject"
                    back: Theme.raised
                    onPressed: {
                        eject.at = foot.drive.at;
                        eject.command = ["udisksctl", "unmount", "-b", foot.drive.dev];
                        eject.running = true;
                    }
                }
                Press {
                    visible: win.wrong !== ""
                    implicitHeight: 30
                    text: "Close"
                    back: Theme.raised
                    onPressed: win.wrong = ""
                }
            }
            Rectangle {
                visible: job.running && job.part >= 0
                width: parent.width * job.part
                height: 3
                color: Theme.main
            }
        }

        // Asks for a name, or whether to go on.
        Rectangle {
            id: ask
            property string title
            property string about
            property bool naming
            property string yes
            property var then
            function show(name: string, text: string, value: var, button: string, act: var): void {
                title = name;
                about = text;
                naming = value !== null;
                yes = button;
                then = act;
                visible = true;
                if (naming) {
                    answer.text = value;
                    answer.grab();
                } else
                    fine.forceActiveFocus();
            }
            function shut(): void {
                visible = false;
                grid.forceActiveFocus();
            }
            function done(): void {
                const t = answer.text.trim();
                if (naming && !t)
                    return;
                shut();
                then(t);
            }
            visible: false
            z: 4
            anchors.fill: parent
            color: "#A0060C0E"
            MouseArea {
                anchors.fill: parent
                onClicked: ask.shut()
            }
            Rectangle {
                anchors.centerIn: parent
                width: 400
                height: box.height + 40
                radius: Theme.round
                color: "#16323A"
                border.color: Theme.edge
                MouseArea {
                    anchors.fill: parent
                }
                Column {
                    id: box
                    x: 20
                    y: 20
                    width: parent.width - 40
                    spacing: 12
                    Label {
                        width: parent.width
                        text: ask.title
                        font.pixelSize: Theme.title
                        font.weight: Font.DemiBold
                    }
                    Label {
                        visible: text !== ""
                        width: parent.width
                        wrapMode: Text.Wrap
                        text: ask.about
                        color: Theme.mist
                    }
                    Field {
                        id: answer
                        visible: ask.naming
                        width: parent.width
                        hint: "Name"
                        onEntered: ask.done()
                        onEscaped: ask.shut()
                    }
                    Row {
                        anchors.right: parent.right
                        spacing: 8
                        Press {
                            text: "Cancel"
                            back: Theme.raised
                            onPressed: ask.shut()
                        }
                        Press {
                            id: fine
                            text: ask.yes
                            on: true
                            onPressed: ask.done()
                            Keys.onEscapePressed: ask.shut()
                        }
                    }
                }
            }
        }

        // Every app, the ones made for this kind of file first.
        Rectangle {
            id: withApp
            property string path
            property var fit: []
            function show(file: string): void {
                path = file;
                fit = [];
                visible = true;
                forceActiveFocus();
                which.command = ["sh", "-c", "gio mime \"$(xdg-mime query filetype \"$1\")\"", "sh", file];
                which.running = true;
            }
            visible: false
            z: 4
            anchors.fill: parent
            color: "#A0060C0E"
            Keys.onEscapePressed: {
                visible = false;
                grid.forceActiveFocus();
            }
            Process {
                id: which
                stdout: StdioCollector {
                    onStreamFinished: withApp.fit = [...new Set((text.match(/[\w.-]+\.desktop/g) ?? []).map(i => i.slice(0, -8)))]
                }
            }
            MouseArea {
                anchors.fill: parent
                onClicked: withApp.visible = false
            }
            Rectangle {
                anchors.centerIn: parent
                width: 420
                height: Math.min(parent.height - 40, 460)
                radius: Theme.round
                color: "#16323A"
                border.color: Theme.edge
                MouseArea {
                    anchors.fill: parent
                }
                Label {
                    x: 20
                    y: 16
                    text: "Open with"
                    font.pixelSize: Theme.title
                    font.weight: Font.DemiBold
                }
                ListView {
                    anchors.fill: parent
                    anchors.margins: 14
                    anchors.topMargin: 52
                    clip: true
                    spacing: 4
                    boundsBehavior: Flickable.StopAtBounds
                    model: withApp.visible ? [...System.apps].sort((a, b) => withApp.fit.includes(b.id) - withApp.fit.includes(a.id)) : []
                    delegate: Line {
                        required property var modelData
                        icon: modelData.icon
                        name: System.title(modelData)
                        on: withApp.fit.includes(modelData.id)
                        onPressed: {
                            withApp.visible = false;
                            Quickshell.execDetached(["revive", "desk", "open", modelData.id, ...modelData.command, withApp.path]);
                        }
                    }
                }
            }
        }

        // A quick look at a picture or a text, with the space bar.
        Rectangle {
            id: look
            property var file
            readonly property bool picture: ["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp"].includes((file?.fileSuffix ?? "").toLowerCase())
            function show(f: var): void {
                if (!f || f.fileIsDir)
                    return;
                file = f;
                words.text = "";
                visible = true;
                forceActiveFocus();
                if (!picture) {
                    read.command = ["head", "-c", "20000", f.filePath];
                    read.running = true;
                }
            }
            visible: false
            z: 4
            anchors.fill: parent
            color: "#F0081418"
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) {
                    grid.walk(e.key === Qt.Key_Left ? -1 : 1, 0);
                    show(win.chosen()[0]);
                } else {
                    visible = false;
                    grid.forceActiveFocus();
                }
            }
            Process {
                id: read
                stdout: StdioCollector {
                    onStreamFinished: words.text = /[\x00-\x08\ufffd]/.test(text.slice(0, 2000)) ? "No preview for this kind of file." : text
                }
            }
            Image {
                visible: look.picture
                anchors.fill: parent
                anchors.margins: 24
                anchors.bottomMargin: 48
                source: look.visible && look.picture ? win.links([look.file.filePath]).trim() : ""
                sourceSize.width: 1920
                asynchronous: true
                autoTransform: true
                fillMode: Image.PreserveAspectFit
            }
            Label {
                id: words
                visible: !look.picture
                anchors.fill: parent
                anchors.margins: 28
                anchors.bottomMargin: 48
                verticalAlignment: Text.AlignTop
                wrapMode: Text.Wrap
                font.family: Theme.mono
                font.pixelSize: 14
            }
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                height: 44
                text: look.file?.fileName ?? ""
                color: Theme.mist
            }
            MouseArea {
                anchors.fill: parent
                onClicked: {
                    look.visible = false;
                    grid.forceActiveFocus();
                }
            }
        }
    }
}
