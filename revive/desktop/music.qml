// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-music
import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    App {
        id: win
        title: tunes.now && tunes.playing ? tunes.now.title + " - Music" : "Music"
        implicitWidth: 1060
        implicitHeight: 690
        minimumSize: Qt.size(800, 480)
        foot: 104
        pages: [["songs", "Songs", "view-media-track"], ["albums", "Albums", "view-media-album-cover"], ["artists", "Artists", "view-media-artist"], ["liked", "Liked", "love"], ["radio", "Radio", "radio"]]

        // An album or an artist that is open: [kind, name].
        property var open: null
        property string sort: "artist"
        property bool down: false
        property string kind: ""
        // The newest search for stations, to tell late answers apart.
        property string wanted: ""

        readonly property var songs: tunes.songs ?? []
        readonly property var liked: new Set(tunes.state?.liked ?? [])
        readonly property var stations: tunes.state?.stations ?? []
        readonly property bool radio: page === "radio"
        readonly property bool tiles: page === "albums" && !open
        readonly property bool names: page === "artists" && !open
        readonly property string country: (Quickshell.env("LANG") ?? "").match(/_([A-Z]{2})/)?.[1] ?? ""
        readonly property var kinds: [["", stations.length > 0 ? "Mine" : "Popular"], ...(stations.length > 0 ? [["popular", "Popular"]] : []), ...(country ? [["country", "From here"]] : []), ...["News", "Rock", "Pop", "Classical", "Jazz", "Electronic", "Oldies", "Country", "Hip hop", "Ambient"].map(k => [k.toLowerCase(), k])]

        function plain(t: string): string {
            return t.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
        }
        readonly property string words: plain(field.text.trim())
        function fits(...all): bool {
            const t = plain(all.join(" "));
            return words.split(/\s+/).every(w => t.includes(w));
        }
        function groups(key: string): var {
            const all = new Map();
            for (const s of songs) {
                const name = s[key] || (key === "album" ? "" : "Unknown artist");
                if (!name)
                    continue;
                const g = all.get(name) ?? {
                    name: name,
                    songs: 0,
                    cover: "",
                    artist: s.artist
                };
                g.songs++;
                g.cover = g.cover || (s.cover ?? "");
                if (g.artist !== s.artist)
                    g.artist = "Several artists";
                all.set(name, g);
            }
            return [...all.values()].filter(g => !words || fits(g.name, key === "album" ? g.artist : "")).sort((a, b) => a.name.localeCompare(b.name));
        }
        readonly property var list: {
            if (radio || tiles || names)
                return [];
            let l = songs.filter(s => (page !== "liked" || liked.has(s.path)) && (!open || (open[0] === "album" ? s.album : s.artist || "Unknown artist") === open[1]) && (!words || fits(s.title, s.artist, s.album)));
            if (open?.[0] === "album")
                return l.sort((a, b) => a.number - b.number);
            const key = sort, way = down ? -1 : 1;
            // Songs come sorted by artist, album and number.
            if (key !== "artist")
                l.sort((a, b) => way * (key === "long" ? a.long - b.long : (a[key] === "") - (b[key] === "") || a[key].localeCompare(b[key])));
            else if (down)
                l.reverse();
            return l;
        }
        readonly property real total: list.reduce((n, s) => n + s.long, 0)

        onPageChanged: {
            open = null;
            field.text = "";
            wait.stop();
            look();
        }
        function play(i: int): void {
            tunes.ask("play", {
                songs: list.map(s => s.path),
                at: i
            });
        }
        // Asks for stations, for the list or for the words in the field.
        function look(): void {
            // `radio` may not have followed the page yet.
            if (page !== "radio")
                return;
            tunes.found = null;
            const text = field.text.trim();
            if (!text && kind === "" && stations.length > 0) {
                wanted = "";
                return;
            }
            const q = {};
            if (text)
                q.name = text;
            else if (kind === "country")
                q.countrycode = country;
            else if (kind && kind !== "popular")
                q.tag = kind;
            wanted = JSON.stringify(q);
            tunes.ask("find", q);
        }
        readonly property bool searching: radio && wanted !== "" && !tunes.found
        readonly property var waves: !radio ? [] : wanted === "" ? stations : tunes.found?.found ?? []

        Tunes {
            id: tunes
            onSend: line => link.write(line)
            onFoundChanged: {
                // An answer to an older question.
                if (found && ["name", "tag", "countrycode"].some(k => (found.ask[k] ?? "") !== (JSON.parse(win.wanted || "{}")[k] ?? "")))
                    found = null;
            }
        }
        Process {
            id: link
            running: true
            command: ["revive", "music-link"]
            stdinEnabled: true
            stdout: SplitParser {
                onRead: t => tunes.got(t)
            }
            onStarted: {
                tunes.ask("songs");
                const files = (Quickshell.env("REVIVE_ARGS") ?? "").split("\n").filter(f => f).map(f => f.startsWith("file://") ? decodeURIComponent(f.slice(7)) : f);
                if (files.length > 0)
                    tunes.ask("play", {
                        songs: files
                    });
            }
        }
        // `revive app music` asks whether a window is open already.
        IpcHandler {
            target: "window"
            function up(): void {
            }
        }
        Timer {
            id: wait
            interval: 500
            onTriggered: win.look()
        }
        Shortcut {
            sequences: [StandardKey.Find]
            onActivated: field.grab()
        }
        Shortcut {
            sequence: "Ctrl+Right"
            onActivated: tunes.ask("next")
        }
        Shortcut {
            sequence: "Ctrl+Left"
            onActivated: tunes.ask("back")
        }

        // ---- Above the list ----
        Item {
            id: top
            x: 16
            width: parent.width - 32
            height: 62
            Round {
                id: back
                visible: win.open !== null
                y: 11
                name: "go-previous"
                label: "Back"
                onPressed: win.open = null
            }
            Label {
                anchors.left: win.open ? back.right : parent.left
                anchors.leftMargin: win.open ? 8 : 0
                anchors.right: field.left
                anchors.rightMargin: 16
                height: parent.height
                text: win.open ? win.open[1] : win.pages.find(p => p[0] === win.page)[1]
                font.pixelSize: Theme.title
                font.weight: Font.DemiBold
            }
            Field {
                id: field
                anchors.right: parent.right
                y: 12
                width: 260
                hint: win.radio ? "Search all stations" : "Search"
                onTyped: if (win.radio)
                    wait.restart()
                onEntered: win.radio ? win.look() : view.forceActiveFocus()
                onEscaped: {
                    text = "";
                    win.look();
                    view.forceActiveFocus();
                }
            }
        }

        Rectangle {
            id: sheet
            anchors.fill: parent
            anchors.topMargin: top.height
            anchors.bottomMargin: win.foot
            color: Theme.paper

            Menu {
                id: menu
                up: false
            }
            Item {
                id: spot
                width: 1
                height: 1
            }

            // ---- Songs ----
            Row {
                id: head
                visible: !win.radio && !win.tiles && !win.names && win.list.length > 0
                height: visible ? 32 : 0
                x: 16
                component Title: Rectangle {
                    id: column
                    property string text
                    property string field
                    readonly property bool on: win.sort === field && win.open?.[0] !== "album"
                    height: 32
                    color: hover.hovered ? Theme.hover : "transparent"
                    HoverHandler {
                        id: hover
                    }
                    Label {
                        width: parent.width
                        height: parent.height
                        text: column.text + (column.on ? (win.down ? "  ↓" : "  ↑") : "")
                        color: Theme.mist
                        font.pixelSize: Theme.small
                        font.weight: Font.Medium
                    }
                    TapHandler {
                        enabled: win.open?.[0] !== "album"
                        onTapped: {
                            win.down = column.on && !win.down;
                            win.sort = column.field;
                        }
                    }
                }
                Item {
                    width: 44
                    height: 32
                }
                Title {
                    text: "Title"
                    field: "title"
                    width: view.parts[0]
                }
                Title {
                    text: "Artist"
                    field: "artist"
                    width: view.parts[1]
                }
                Title {
                    text: "Album"
                    field: "album"
                    width: view.parts[2]
                }
                Title {
                    text: "Length"
                    field: "long"
                    width: 70
                }
            }
            ListView {
                id: view
                visible: !win.radio && !win.tiles && !win.names
                anchors.fill: parent
                anchors.topMargin: head.height
                clip: true
                focus: true
                model: visible ? win.list : []
                currentIndex: -1
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: true
                readonly property var parts: {
                    const w = width - 32 - 44 - 70 - 36;
                    return [w * 0.42, w * 0.29, w * 0.29];
                }
                Keys.onReturnPressed: if (currentIndex >= 0)
                    win.play(currentIndex)
                Keys.onSpacePressed: tunes.ask("toggle")
                Keys.onPressed: e => {
                    const page = Math.floor(height / 40);
                    if (e.key === Qt.Key_PageDown)
                        currentIndex = Math.min(count - 1, currentIndex + page);
                    else if (e.key === Qt.Key_PageUp)
                        currentIndex = Math.max(0, currentIndex - page);
                    else if (e.key === Qt.Key_Home)
                        currentIndex = 0;
                    else if (e.key === Qt.Key_End)
                        currentIndex = count - 1;
                    else
                        return;
                    e.accepted = true;
                }
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool on: tunes.now?.path === modelData.path
                    readonly property bool loved: win.liked.has(modelData.path)
                    width: ListView.view.width
                    height: 40
                    color: ListView.isCurrentItem ? "#4024A5B8" : mouse.containsMouse ? "#18FFFFFF" : "transparent"
                    Accessible.role: Accessible.ListItem
                    Accessible.name: modelData.title + ", " + modelData.artist
                    MouseArea {
                        id: mouse
                        anchors.fill: parent
                        hoverEnabled: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onPressed: e => {
                            view.currentIndex = row.index;
                            view.forceActiveFocus();
                            if (e.button === Qt.RightButton) {
                                const p = mapToItem(sheet, e.x, e.y), song = row.modelData;
                                spot.x = p.x;
                                spot.y = p.y;
                                menu.show(spot, [["Play", () => win.play(row.index)], ["Play next", () => tunes.ask("after", {
                                            songs: [song.path]
                                        })], [row.loved ? "Do not like any more" : "Like", () => tunes.ask("like", {
                                            song: song.path
                                        })], ...(song.album && !win.open ? [["Show the album", () => win.open = ["album", song.album]]] : []), ["Show in Files", () => Quickshell.execDetached(["revive", "desk", "open", "revive-files", "revive", "app", "files", song.path.replace(/\/[^/]*$/, "")])]]);
                            }
                        }
                        onDoubleClicked: win.play(row.index)
                    }
                    Item {
                        x: 16
                        width: 36
                        height: parent.height
                        Label {
                            visible: !row.on && !mouse.containsMouse && !go.containsMouse
                            anchors.fill: parent
                            text: win.open?.[0] === "album" ? (row.modelData.number % 1000 || "") : row.index + 1
                            color: Theme.mist
                            font.pixelSize: Theme.small
                        }
                        Symbol {
                            visible: row.on || mouse.containsMouse || go.containsMouse
                            anchors.verticalCenter: parent.verticalCenter
                            size: 18
                            name: row.on && tunes.playing ? (go.containsMouse ? "media-playback-pause" : "audio-volume-high") : "media-playback-start"
                        }
                        MouseArea {
                            id: go
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: row.on ? tunes.ask("toggle") : win.play(row.index)
                        }
                    }
                    Label {
                        x: 60
                        width: view.parts[0] - 14
                        height: parent.height
                        text: row.modelData.title
                        font.weight: row.on ? Font.Bold : Font.Medium
                        color: row.on ? Theme.light : Theme.white
                    }
                    Label {
                        x: 60 + view.parts[0]
                        width: view.parts[1] - 14
                        height: parent.height
                        text: row.modelData.artist
                        color: Theme.mist
                    }
                    Label {
                        x: 60 + view.parts[0] + view.parts[1]
                        width: view.parts[2] - 14
                        height: parent.height
                        text: row.modelData.album
                        color: Theme.mist
                    }
                    Label {
                        x: 60 + view.parts[0] + view.parts[1] + view.parts[2]
                        width: 60
                        height: parent.height
                        text: row.modelData.long > 0 ? tunes.clock(row.modelData.long) : ""
                        color: Theme.mist
                    }
                    Image {
                        visible: row.loved || mouse.containsMouse || heart.containsMouse
                        x: parent.width - 42
                        anchors.verticalCenter: parent.verticalCenter
                        source: row.loved ? "music/heart-on.svg" : "music/heart.svg"
                        sourceSize: Qt.size(18, 18)
                        MouseArea {
                            id: heart
                            anchors.fill: parent
                            anchors.margins: -10
                            hoverEnabled: true
                            onClicked: tunes.ask("like", {
                                song: row.modelData.path
                            })
                        }
                    }
                }
            }

            // ---- Albums ----
            GridView {
                id: albums
                visible: win.tiles
                anchors.fill: parent
                anchors.margins: 12
                clip: true
                model: visible ? win.groups("album") : []
                readonly property int across: Math.max(2, Math.floor(width / 176))
                cellWidth: Math.floor(width / across)
                cellHeight: 214
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: visible
                Keys.onReturnPressed: if (currentItem)
                    win.open = ["album", currentItem.modelData.name]
                delegate: Rectangle {
                    id: album
                    required property var modelData
                    width: albums.cellWidth
                    height: albums.cellHeight
                    radius: Theme.control
                    color: over.containsMouse ? Theme.hover : "transparent"
                    border.width: GridView.isCurrentItem && albums.activeFocus ? 1 : 0
                    border.color: Theme.light
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.name
                    Sleeve {
                        id: sleeve
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 10
                        size: 150
                        cover: album.modelData.cover
                        name: album.modelData.name
                    }
                    Label {
                        x: sleeve.x
                        y: 164
                        width: 150
                        text: album.modelData.name
                        font.weight: Font.Medium
                    }
                    Label {
                        x: sleeve.x
                        y: 184
                        width: 150
                        text: album.modelData.artist
                        color: Theme.mist
                        font.pixelSize: Theme.small
                    }
                    MouseArea {
                        id: over
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: win.open = ["album", album.modelData.name]
                    }
                }
            }

            // ---- Artists ----
            ListView {
                id: people
                visible: win.names
                anchors.fill: parent
                anchors.margins: 12
                clip: true
                spacing: 4
                model: visible ? win.groups("artist") : []
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: visible
                Keys.onReturnPressed: if (currentItem)
                    win.open = ["artist", currentItem.modelData.name]
                delegate: Line {
                    required property var modelData
                    icon: "view-media-artist"
                    name: modelData.name
                    on: ListView.isCurrentItem && people.activeFocus
                    onPressed: win.open = ["artist", modelData.name]
                    Label {
                        text: modelData.songs === 1 ? "1 song" : modelData.songs + " songs"
                        color: Theme.mist
                    }
                }
            }

            // ---- Radio ----
            Flow {
                id: chips
                visible: win.radio
                x: 12
                y: 12
                width: parent.width - 24
                height: visible ? implicitHeight : 0
                spacing: 6
                Repeater {
                    model: win.radio ? win.kinds : []
                    Press {
                        required property var modelData
                        implicitHeight: 32
                        text: modelData[1]
                        on: win.kind === modelData[0] && !win.words
                        back: Theme.raised
                        onPressed: {
                            field.text = "";
                            win.kind = modelData[0];
                            win.look();
                        }
                    }
                }
            }
            ListView {
                id: waves
                visible: win.radio
                anchors.fill: parent
                anchors.margins: 12
                anchors.topMargin: chips.height + 24
                clip: true
                spacing: 4
                model: win.waves
                boundsBehavior: Flickable.StopAtBounds
                activeFocusOnTab: visible
                function start(s: var): void {
                    if (tunes.now?.radio === s.id)
                        tunes.ask("toggle");
                    else
                        tunes.ask("radio", s);
                }
                Keys.onReturnPressed: if (currentItem)
                    start(currentItem.modelData)
                delegate: Line {
                    id: wave
                    required property var modelData
                    readonly property bool now: tunes.now?.radio === modelData.id
                    icon: now && tunes.playing ? "audio-volume-high" : "radio"
                    name: modelData.name
                    about: [modelData.about, modelData.country, modelData.rate > 0 ? modelData.rate + " kbit/s" : ""].filter(t => t).join("  ·  ")
                    on: now || ListView.isCurrentItem && waves.activeFocus
                    onPressed: waves.start(modelData)
                    Round {
                        readonly property bool mine: win.stations.some(s => s.id === wave.modelData.id)
                        Image {
                            anchors.centerIn: parent
                            source: parent.mine ? "music/heart-on.svg" : "music/heart.svg"
                            sourceSize: Qt.size(20, 20)
                        }
                        label: mine ? "Remove from Mine" : "Add to Mine"
                        onPressed: tunes.ask("keep", {
                            station: {
                                id: wave.modelData.id,
                                name: wave.modelData.name,
                                url: wave.modelData.url,
                                about: wave.modelData.about ?? ""
                            }
                        })
                    }
                }
            }

            // ---- Nothing to show ----
            Column {
                anchors.centerIn: parent
                width: Math.min(parent.width - 60, 460)
                spacing: 14
                visible: note.text !== ""
                Label {
                    id: note
                    width: parent.width
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: 16
                    color: Theme.mist
                    text: {
                        if (win.radio)
                            return win.searching ? "Looking for stations..." : win.waves.length > 0 ? "" : tunes.found?.why ? "No connection to the list of stations" : "No station found";
                        if (!tunes.songs)
                            return "Reading your music...";
                        if (win.songs.length === 0)
                            return "There is no music in your Music folder yet";
                        if (win.words && (win.tiles ? albums.count : win.names ? people.count : view.count) === 0)
                            return "Nothing found";
                        if (win.page === "liked" && view.count === 0)
                            return "Songs with a heart come here";
                        return win.tiles && albums.count === 0 ? "None of your songs say which album they are from" : "";
                    }
                }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: !win.radio && tunes.songs !== null && win.songs.length === 0
                    spacing: 8
                    Press {
                        text: "Open the folder"
                        on: true
                        onPressed: Quickshell.execDetached(["sh", "-c", 'd=$(xdg-user-dir MUSIC 2>/dev/null); exec revive desk open revive-files revive app files "${d:-$HOME/Music}"'])
                    }
                    Press {
                        text: "Look again"
                        back: Theme.raised
                        onPressed: tunes.ask("songs")
                    }
                }
            }
        }

        // ---- The player ----
        Rectangle {
            id: bar
            anchors.left: parent.left
            anchors.leftMargin: -208
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: win.foot
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#3F7F8B"
                }
                GradientStop {
                    position: 0.4
                    color: "#1E5A67"
                }
                GradientStop {
                    position: 0.42
                    color: "#134450"
                }
                GradientStop {
                    position: 1
                    color: "#0D323C"
                }
            }
            Rectangle {
                width: parent.width
                height: 1
                color: "#021217"
            }
            Rectangle {
                y: 1
                width: parent.width
                height: 1
                color: "#58FFFFFF"
            }

            Sleeve {
                id: art
                visible: tunes.now !== null
                x: 14
                y: 14
                size: 76
                cover: tunes.now?.cover ?? ""
                name: tunes.now?.album || tunes.now?.title || ""
                radio: !!tunes.now?.radio
            }
            Column {
                x: 102
                anchors.verticalCenter: parent.verticalCenter
                width: middle.x - x - 12
                spacing: 3
                Label {
                    width: parent.width
                    text: tunes.now?.title ?? "Nothing is playing"
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }
                Label {
                    width: parent.width
                    text: tunes.now?.artist ?? ""
                    color: "#D5E4E8"
                }
                Label {
                    visible: text !== ""
                    width: parent.width
                    text: tunes.state?.error ?? ""
                    color: "#FFC6C0"
                    font.pixelSize: Theme.small
                }
            }

            Item {
                id: middle
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(400, parent.width * 0.4)
                height: parent.height
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 7
                    spacing: 6
                    component Side: Round {
                        property bool lit: false
                        anchors.verticalCenter: parent.verticalCenter
                        size: 36
                        opacity: enabled ? 1 : 0.4
                        border.width: lit ? 1 : 0
                        border.color: Theme.light
                        Rectangle {
                            visible: parent.lit
                            z: -1
                            anchors.fill: parent
                            radius: parent.radius
                            color: "#60123038"
                        }
                    }
                    Side {
                        name: "media-playlist-shuffle"
                        label: "Shuffle"
                        lit: tunes.state?.shuffle ?? false
                        enabled: !tunes.now?.radio
                        onPressed: tunes.ask("shuffle", {
                            to: !lit
                        })
                    }
                    Side {
                        name: "media-skip-backward"
                        label: "Back"
                        enabled: tunes.now !== null && !tunes.now.radio
                        onPressed: tunes.ask("back")
                    }
                    Item {
                        id: ball
                        width: 58
                        height: 58
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: tunes.playing ? "Pause" : "Play"
                        function push(): void {
                            if (tunes.now)
                                tunes.ask("toggle");
                            else if (win.list.length > 0)
                                win.play(Math.max(0, view.currentIndex));
                        }
                        Keys.onReturnPressed: push()
                        Keys.onSpacePressed: push()
                        Image {
                            anchors.fill: parent
                            source: "music/" + (tunes.playing ? "pause" : "play") + (press.containsMouse || ball.activeFocus ? "-lit" : "") + ".svg"
                            sourceSize: Qt.size(58, 58)
                        }
                        MouseArea {
                            id: press
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: ball.push()
                        }
                    }
                    Side {
                        name: "media-skip-forward"
                        label: "Next"
                        enabled: tunes.now !== null && !tunes.now.radio
                        onPressed: tunes.ask("next")
                    }
                    Side {
                        readonly property string how: tunes.state?.repeat ?? "off"
                        name: how === "one" ? "media-playlist-repeat-song" : "media-playlist-repeat"
                        label: "Repeat: " + how
                        lit: how !== "off"
                        enabled: !tunes.now?.radio
                        onPressed: tunes.ask("repeat", {
                            to: how === "off" ? "all" : how === "all" ? "one" : "off"
                        })
                    }
                }
                Label {
                    y: 72
                    width: 44
                    height: 24
                    horizontalAlignment: Text.AlignRight
                    text: tunes.now ? tunes.clock(seek.held ? seek.hand * tunes.length : tunes.at) : ""
                    font.pixelSize: Theme.small
                }
                Slide {
                    id: seek
                    x: 54
                    y: 72
                    width: parent.width - 108
                    label: "Place in the song"
                    enabled: tunes.length > 0 && !tunes.now?.radio
                    step: tunes.length > 0 ? 5 / tunes.length : 0
                    value: tunes.length > 0 ? tunes.at / tunes.length : 0
                    onMoved: to => {
                        tunes.at = to * tunes.length;
                        tunes.ask("seek", {
                            to: tunes.at
                        });
                    }
                }
                Label {
                    x: parent.width - 44
                    y: 72
                    width: 44
                    height: 24
                    text: tunes.now?.radio ? "Live" : tunes.length > 0 ? tunes.clock(tunes.length) : ""
                    font.pixelSize: Theme.small
                }
            }
            Row {
                anchors.right: parent.right
                anchors.rightMargin: 18
                y: 24
                spacing: 4
                Round {
                    readonly property bool loved: win.liked.has(tunes.now?.path)
                    visible: !!tunes.now?.path
                    size: 36
                    Image {
                        anchors.centerIn: parent
                        source: parent.loved ? "music/heart-on.svg" : "music/heart.svg"
                        sourceSize: Qt.size(20, 20)
                    }
                    label: loved ? "Do not like any more" : "Like"
                    onPressed: tunes.ask("like", {
                        song: tunes.now.path
                    })
                }
                Symbol {
                    anchors.verticalCenter: parent.verticalCenter
                    name: "audio-volume-high"
                }
                Slide {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 110
                    label: "Volume"
                    live: true
                    value: tunes.state?.volume ?? 0.8
                    onMoved: to => tunes.ask("volume", {
                        to: to
                    })
                }
            }
            // How much is in the list.
            Label {
                visible: view.visible && win.list.length > 0
                anchors.right: parent.right
                anchors.rightMargin: 18
                y: 72
                height: 24
                text: win.list.length + (win.list.length === 1 ? " song, " : " songs, ") + tunes.clock(win.total)
                color: "#D5E4E8"
                font.pixelSize: Theme.small
            }
        }
    }
}
