// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-store
import QtQuick
import Quickshell
import Quickshell.Io

ShellRoot {
    App {
        id: win
        title: "Get apps"
        implicitWidth: 1080
        implicitHeight: 690
        pages: [["home", "Discover", "go-home"], ["internet", "Internet", "applications-internet"], ["office", "Office", "applications-office"], ["pictures", "Pictures", "applications-graphics"], ["media", "Music and video", "applications-multimedia"], ["games", "Games", "applications-games"], ["learn", "Learning", "applications-education"], ["dev", "Development", "applications-development"], ["tools", "Tools", "applications-utilities"], ["mine", "Installed", "view-list-details"]]
        // "games" opens that page, "app:vlc" that app.
        readonly property string wish: Quickshell.env("REVIVE_ARGS") ?? ""
        page: pages.some(p => p[0] === wish) ? wish : "home"
        onPageChanged: {
            field.text = "";
            hits = null;
            shown = null;
            kind = "";
            grid.positionViewAtBeginning();
        }

        property var apps: []
        property var shelf: []
        property var mine: []
        property var hits: null
        // The app whose page is open, and what was read about it.
        property var shown: null
        property var more: null
        property var cost: null
        property var reviews: []
        property string kind: ""
        property string order: "popular"
        readonly property var names: new Set(mine.map(a => a.name))
        readonly property var byName: new Map(apps.map(a => [a.name, a]))
        readonly property int today: Math.floor(Date.now() / 86400000)

        readonly property var free: apps.filter(a => !a.closed && !a.id.includes("Extension"))
        // Few ratings count less, so one happy person does not make a winner.
        function people(a: var): int {
            return a.stars.reduce((x, y) => x + y, 0);
        }
        function score(a: var): real {
            return (a.stars.reduce((x, y, i) => x + y * (i + 1), 0) + 35) / (people(a) + 10);
        }
        // The same order all day, another one tomorrow.
        function luck(a: var): int {
            let h = today;
            for (const c of a.name)
                h = (h * 31 + c.charCodeAt(0)) % 1000003;
            return h * 7919 % 1000003;
        }
        readonly property var best: free.filter(a => people(a) >= 15).sort((a, b) => score(b) - score(a))
        readonly property var popular: free.filter(a => score(a) >= 3.5).sort((a, b) => people(b) - people(a))
        readonly property var hidden: free.filter(a => people(a) >= 4 && people(a) <= 60 && score(a) >= 3.8).sort((a, b) => luck(a) - luck(b))
        readonly property var fresh: free.filter(a => people(a) >= 4 && a.released < Date.now() / 1000).sort((a, b) => b.released - a.released)
        readonly property var star: best.filter(a => a.shot && score(a) >= 4.2).sort((a, b) => luck(a) - luck(b))[0] ?? null

        readonly property var group: apps.filter(a => a.group === page)
        readonly property var kinds: {
            const n = {};
            for (const a of group)
                for (const k of a.kinds)
                    n[k] = (n[k] ?? 0) + 1;
            const dull = ["Game", "Office", "Development", "Graphics", "AudioVideo", "Education", "Network", "Utility", "System", "Qt", "KDE", "GTK", "GNOME", "Core", "Science"];
            return Object.keys(n).filter(k => n[k] >= 4 && !dull.includes(k) && !k.startsWith("X-")).sort((a, b) => n[b] - n[a]).slice(0, 7);
        }
        readonly property var listed: {
            const l = group.filter(a => !kind || a.kinds.includes(kind));
            return l.sort((a, b) => order === "best" ? score(b) - score(a) : order === "new" ? b.released - a.released : order === "name" ? a.title.localeCompare(b.title) : people(b) - people(a));
        }
        function say(kind: string): string {
            return ({
                    IDE: "Code editors",
                    P2P: "File sharing"
                })[kind] ?? kind.replace(/Game$/, "").replace(/([a-z])([A-Z])/g, "$1 $2").replace(/ [A-Z](?=[a-z])/g, c => c.toLowerCase());
        }

        function change(name: string, title: string): void {
            const gone = names.has(name);
            work.start((gone ? "Removing " : "Installing ") + title, ["pkg", gone ? "remove" : "install", "-y", name], name.startsWith("flathub:"));
        }
        function entry(app: var): var {
            // Reading the list makes this look again when an app was just installed.
            if (!DesktopEntries.applications.values.length)
                return null;
            return DesktopEntries.byId(app?.id ?? "") ?? DesktopEntries.heuristicLookup(app?.program || (app?.name ?? "").split(".").pop());
        }
        function show(app: var): void {
            shown = app;
            more = null;
            cost = null;
            reviews = [];
            about.contentY = 0;
            back.forceActiveFocus();
            info.running = false;
            info.command = ["pkg", "info", "--json", app.name];
            info.running = true;
        }
        function read(name: string, id: string): void {
            const q = new XMLHttpRequest();
            q.onreadystatechange = () => {
                if (q.readyState !== XMLHttpRequest.DONE || q.status !== 200 || win.shown?.name !== name)
                    return;
                try {
                    win.reviews = JSON.parse(q.responseText).filter(r => r.reported === 0 && (r.locale ?? "").startsWith("en") && r.description?.length > 20).sort((a, b) => (b.karma_up - b.karma_down) / 4 + b.date_created / 3e7 - (a.karma_up - a.karma_down) / 4 - a.date_created / 3e7).slice(0, 6);
                } catch (e) {}
            };
            q.open("GET", "https://odrs.gnome.org/1.0/reviews/api/app/" + encodeURIComponent(id));
            q.send();
        }

        FileView {
            path: Quickshell.shellPath("shelf.json")
            onLoaded: win.shelf = JSON.parse(text())
        }
        Process {
            command: ["pkg", "store"]
            running: true
            stdout: StdioCollector {
                onStreamFinished: {
                    win.apps = JSON.parse(text || "[]");
                    const app = win.byName.get(win.wish.replace(/^app:/, ""));
                    if (app)
                        win.show(app);
                }
            }
        }
        Process {
            id: list
            command: ["pkg", "list", "--json"]
            running: true
            stdout: StdioCollector {
                onStreamFinished: win.mine = JSON.parse(text || "[]")
            }
        }
        Process {
            id: info
            stdout: SplitParser {
                onRead: t => {
                    const v = JSON.parse(t);
                    if (v.name === win.shown?.name) {
                        win.more = v;
                        if (v.ratedAs)
                            win.read(v.name, v.ratedAs);
                    }
                    else if (v.down)
                        win.cost = v;
                }
            }
        }
        Process {
            id: search
            property string words
            command: ["pkg", "search", "--json", words]
            stdout: StdioCollector {
                onStreamFinished: if (field.text.trim() !== "")
                    win.hits = JSON.parse(text || "[]")
            }
            // Typed further while it was searching.
            onExited: if (words !== field.text.trim() && field.text.trim() !== "")
                pause.restart()
        }
        Timer {
            id: pause
            interval: 250
            onTriggered: if (!search.running && field.text.trim() !== "") {
                search.words = field.text.trim();
                search.running = true;
            }
        }

        component Get: Press {
            property var app
            readonly property bool have: win.names.has(app?.name)
            enabled: !work.busy
            opacity: work.busy ? 0.45 : 1
            text: have ? "Remove" : "Install"
            on: !have
            back: Theme.raised
            onPressed: if (!work.busy)
                win.change(app.name, app.title ?? app.name)
        }
        component Chip: Press {
            implicitHeight: 30
            radius: 15
            back: Theme.raised
        }
        component Fact: Column {
            property string name
            property string value
            visible: value !== ""
            Label {
                text: parent.name
                color: Theme.mist
                font.pixelSize: Theme.small
            }
            Label {
                text: parent.value
                width: Math.min(implicitWidth, 260)
                font.weight: Font.Medium
            }
        }

        Item {
            id: top
            width: parent.width
            height: 62
            z: 1
            Press {
                id: back
                visible: win.shown !== null
                x: 20
                anchors.verticalCenter: parent.verticalCenter
                icon: Quickshell.iconPath("go-previous")
                text: "Back"
                back: Theme.raised
                onPressed: win.shown = null
                Keys.onEscapePressed: win.shown = null
            }
            Field {
                id: field
                anchors.verticalCenter: parent.verticalCenter
                x: back.visible ? back.x + back.width + 10 : 24
                width: parent.width - x - 24
                hint: "Search apps by name or by what they do"
                Component.onCompleted: grab()
                onTyped: {
                    win.shown = null;
                    if (text.trim() === "")
                        win.hits = null;
                    else
                        pause.restart();
                }
                onEscaped: {
                    text = "";
                    win.hits = null;
                }
            }
        }

        Item {
            anchors.fill: parent
            anchors.topMargin: top.height
            anchors.bottomMargin: work.visible ? work.height + 20 : 0

            // Front page.
            Flickable {
                id: home
                visible: win.page === "home" && win.hits === null && win.shown === null
                anchors.fill: parent
                contentHeight: front.height + 32
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Column {
                    id: front
                    x: 24
                    width: home.width - 48
                    spacing: 20
                    Rectangle {
                        id: banner
                        visible: win.star !== null
                        width: parent.width
                        height: 236
                        radius: Theme.round
                        clip: true
                        border.width: activeFocus ? 1 : 0
                        border.color: Theme.light
                        activeFocusOnTab: true
                        Accessible.role: Accessible.Button
                        Accessible.name: "Today's pick: " + (win.star?.title ?? "")
                        Keys.onReturnPressed: win.show(win.star)
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop {
                                position: 0
                                color: "#1B6675"
                            }
                            GradientStop {
                                position: 1
                                color: "#0E3843"
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: win.show(win.star)
                        }
                        Column {
                            x: 24
                            width: parent.width - picture.width - 72
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8
                            Label {
                                text: "Today's pick"
                                color: Theme.light
                                font.weight: Font.Medium
                            }
                            Row {
                                spacing: 14
                                AppPicture {
                                    app: win.star
                                    size: 64
                                }
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 4
                                    Label {
                                        width: Math.min(implicitWidth, banner.width - picture.width - 150)
                                        text: win.star?.title ?? ""
                                        font.pixelSize: 24
                                        font.weight: Font.DemiBold
                                    }
                                    Stars {
                                        counts: win.star?.stars ?? []
                                        size: 15
                                    }
                                }
                            }
                            Label {
                                width: parent.width
                                text: win.star?.about ?? ""
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                font.pixelSize: 15
                            }
                            Get {
                                app: win.star
                            }
                        }
                        Image {
                            id: picture
                            anchors.right: parent.right
                            anchors.rightMargin: 24
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(banner.width * 0.45, 350)
                            height: 204
                            asynchronous: true
                            source: win.star?.shot ?? ""
                            sourceSize.width: 624
                            fillMode: Image.PreserveAspectFit
                            horizontalAlignment: Image.AlignRight
                            mipmap: true
                        }
                    }
                    component Row_: StoreRow {
                        width: front.width
                        names: win.names
                        onPicked: a => win.show(a)
                    }
                    Row_ {
                        title: "Good to start with"
                        more: false
                        apps: win.shelf.map(n => win.byName.get(n)).filter(a => a)
                    }
                    Row_ {
                        title: "Highest rated"
                        apps: win.best.filter(a => a !== win.star)
                        onAll: win.hits = win.best.slice(0, 100)
                    }
                    Row_ {
                        title: "You may not know these"
                        apps: win.hidden
                        onAll: win.hits = win.hidden.slice(0, 100)
                    }
                    Row_ {
                        title: "Most talked about"
                        apps: win.popular
                        onAll: win.hits = win.popular.slice(0, 100)
                    }
                    Row_ {
                        title: "Just updated"
                        apps: win.fresh
                        onAll: win.hits = win.fresh.slice(0, 100)
                    }
                }
            }

            // One group of apps, or what a search found.
            GridView {
                id: grid
                visible: win.shown === null && (win.hits !== null || !["home", "mine"].includes(win.page))
                anchors.fill: parent
                anchors.leftMargin: 24
                anchors.rightMargin: 14
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                cellWidth: Math.floor(width / Math.max(1, Math.floor(width / 250)))
                cellHeight: 102
                cacheBuffer: 400
                model: win.hits ?? win.listed
                header: Column {
                    // Its height is known only after the list was placed.
                    onHeightChanged: if (!grid.moving)
                        Qt.callLater(grid.positionViewAtBeginning)
                    width: grid.width
                    spacing: 10
                    bottomPadding: 14
                    Label {
                        width: parent.width
                        text: win.hits !== null ? (win.hits.length > 0 ? (field.text.trim() ? "Found for " + field.text.trim() : "All of them") : "Nothing found. Try the name in English.") : win.pages.find(p => p[0] === win.page)[1]
                        font.pixelSize: 24
                        font.weight: Font.DemiBold
                    }
                    Flow {
                        visible: win.hits === null
                        width: parent.width
                        spacing: 6
                        Repeater {
                            model: win.kinds.length > 0 ? ["", ...win.kinds] : []
                            Chip {
                                required property string modelData
                                text: modelData ? win.say(modelData) : "All"
                                on: win.kind === modelData
                                onPressed: win.kind = modelData
                            }
                        }
                    }
                    Row {
                        visible: win.hits === null
                        spacing: 6
                        Label {
                            height: 30
                            text: "Sort by"
                            color: Theme.mist
                        }
                        Repeater {
                            model: [["popular", "Popularity"], ["best", "Rating"], ["new", "Last update"], ["name", "Name"]]
                            Chip {
                                required property var modelData
                                text: modelData[1]
                                on: win.order === modelData[0]
                                onPressed: win.order = modelData[0]
                            }
                        }
                    }
                }
                delegate: Item {
                    required property var modelData
                    width: grid.cellWidth
                    height: grid.cellHeight
                    StoreCard {
                        width: parent.width - 10
                        app: parent.modelData
                        have: win.names.has(parent.modelData.name)
                        onPressed: win.show(parent.modelData)
                    }
                }
            }

            Flickable {
                id: own
                visible: win.page === "mine" && win.hits === null && win.shown === null
                anchors.fill: parent
                contentHeight: owned.height + 32
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Column {
                    id: owned
                    x: 24
                    width: own.width - 48
                    spacing: 8
                    Label {
                        text: "Installed"
                        font.pixelSize: 24
                        font.weight: Font.DemiBold
                        bottomPadding: 6
                    }
                    Repeater {
                        model: win.mine
                        Line {
                            id: line
                            required property var modelData
                            readonly property var known: win.byName.get(modelData.name) ?? modelData
                            name: known.title ?? modelData.name
                            about: modelData.version
                            onPressed: win.show(known)
                            Get {
                                visible: line.modelData.name !== "revive-desktop"
                                app: line.known
                            }
                        }
                    }
                }
            }

            // One app.
            Flickable {
                id: about
                visible: win.shown !== null
                anchors.fill: parent
                contentHeight: sheet.height + 32
                boundsBehavior: Flickable.StopAtBounds
                clip: true
                Column {
                    id: sheet
                    x: 24
                    width: about.width - 48
                    spacing: 18
                    Item {
                        width: parent.width
                        height: 96
                        AppPicture {
                            app: win.shown
                            size: 96
                        }
                        Column {
                            x: 116
                            width: parent.width - x - buttons.width - 20
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4
                            Label {
                                width: parent.width
                                text: win.shown?.title ?? win.shown?.name ?? ""
                                font.pixelSize: 26
                                font.weight: Font.DemiBold
                            }
                            Label {
                                width: parent.width
                                text: win.shown?.about ?? ""
                                font.pixelSize: 15
                                color: Theme.mist
                            }
                            Stars {
                                counts: win.shown?.stars ?? []
                                size: 16
                            }
                        }
                        Row {
                            id: buttons
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8
                            // Remove is never where Install was, so that one click too many does no harm.
                            Get {
                                visible: win.names.has(win.shown?.name) && win.shown?.name !== "revive-desktop"
                                app: win.shown
                            }
                            Item {
                                width: 104
                                height: 40
                                Get {
                                    anchors.right: parent.right
                                    visible: !win.names.has(win.shown?.name)
                                    app: win.shown
                                }
                                Press {
                                    anchors.right: parent.right
                                    readonly property var start: win.names.has(win.shown?.name) ? win.entry(win.more ?? win.shown) : null
                                    visible: start !== null && start !== undefined
                                    // The first start of an app can take a while.
                                    enabled: !opening.running
                                    opacity: enabled ? 1 : 0.6
                                    text: enabled ? "Open" : "Opening..."
                                    on: true
                                    onPressed: {
                                        System.open(start);
                                        opening.restart();
                                    }
                                    Timer {
                                        id: opening
                                        interval: 5000
                                    }
                                }
                            }
                        }
                    }
                    ListView {
                        id: shots
                        visible: count > 0
                        width: parent.width
                        height: 270
                        orientation: ListView.Horizontal
                        spacing: 12
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: win.more?.shots ?? []
                        delegate: Rectangle {
                            id: shot
                            required property var modelData
                            width: photo.status === Image.Ready ? Math.min(photo.implicitWidth * height / photo.implicitHeight, shots.width) : 420
                            height: shots.height
                            radius: 6
                            color: Theme.raised
                            activeFocusOnTab: true
                            border.width: activeFocus ? 1 : 0
                            border.color: Theme.light
                            Accessible.role: Accessible.Button
                            Accessible.name: "Picture of the app"
                            Keys.onReturnPressed: large.open(modelData[1])
                            Label {
                                visible: photo.status === Image.Error
                                anchors.centerIn: parent
                                text: "No picture. Is the internet on?"
                                color: Theme.mist
                            }
                            Image {
                                id: photo
                                anchors.fill: parent
                                asynchronous: true
                                source: shot.modelData[0]
                                fillMode: Image.PreserveAspectFit
                                mipmap: true
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: large.open(shot.modelData[1])
                            }
                        }
                    }
                    Flow {
                        width: parent.width
                        spacing: 32
                        Fact {
                            name: "Download"
                            value: win.shown?.closed && !win.shown.name.startsWith("flathub:") ? "From the maker" : win.names.has(win.shown?.name) ? "" : win.cost ? win.cost.shared ? win.cost.down + ", first time + " + win.cost.shared : win.cost.down + ", " + win.cost.disk + " on disk" : "Checking..."
                        }
                        Fact {
                            name: "Version"
                            value: win.shown?.version ?? ""
                        }
                        Fact {
                            name: "License"
                            value: win.shown?.closed ? "Closed source" : win.more?.license ?? ""
                        }
                        Fact {
                            name: "Made by"
                            value: win.more?.by ?? ""
                        }
                        Fact {
                            name: "Source"
                            value: win.shown?.name.startsWith("flathub:") ? "Flathub, sandboxed" : "Nixpkgs: " + (win.shown?.name ?? "")
                        }
                    }
                    Column {
                        width: Math.min(parent.width, 760)
                        spacing: 8
                        Repeater {
                            model: win.more?.text ?? []
                            Label {
                                required property string modelData
                                width: parent.width
                                text: modelData
                                wrapMode: Text.Wrap
                                elide: Text.ElideNone
                                font.pixelSize: 15
                                lineHeight: 1.3
                            }
                        }
                        Press {
                            visible: /^https?:/.test(win.more?.web ?? "")
                            text: "Website"
                            back: Theme.raised
                            onPressed: Quickshell.execDetached(["xdg-open", win.more.web])
                        }
                    }
                    Column {
                        visible: win.reviews.length > 0
                        width: Math.min(parent.width, 760)
                        spacing: 8
                        Label {
                            text: "What people say"
                            font.pixelSize: 17
                            font.weight: Font.DemiBold
                        }
                        Repeater {
                            model: win.reviews
                            Rectangle {
                                id: review
                                required property var modelData
                                width: parent.width
                                height: words.height + 24
                                radius: Theme.control
                                color: Theme.raised
                                Column {
                                    id: words
                                    x: 14
                                    y: 12
                                    width: parent.width - 28
                                    spacing: 4
                                    Row {
                                        spacing: 10
                                        Stars {
                                            counts: [1, 2, 3, 4, 5].map(i => i === Math.round(review.modelData.rating / 20) ? 1 : 0)
                                            words: false
                                        }
                                        Label {
                                            width: Math.min(implicitWidth, words.width - 180)
                                            text: review.modelData.summary ?? ""
                                            font.weight: Font.DemiBold
                                        }
                                        Label {
                                            text: new Date(review.modelData.date_created * 1000).toLocaleDateString(Qt.locale("en_US"), "MMM yyyy")
                                            color: Theme.mist
                                            font.pixelSize: Theme.small
                                        }
                                    }
                                    Label {
                                        width: parent.width
                                        text: review.modelData.description
                                        wrapMode: Text.Wrap
                                        maximumLineCount: 6
                                        lineHeight: 1.2
                                    }
                                }
                            }
                        }
                        Label {
                            width: parent.width
                            text: "Ratings come from odrs.gnome.org, pictures from Flathub. People there may have used another version."
                            color: Theme.mist
                            wrapMode: Text.Wrap
                            font.pixelSize: Theme.small
                        }
                    }
                }
            }
        }

        // A picture of the app over the whole page.
        Rectangle {
            id: large
            function open(url: string): void {
                view.source = url;
                visible = true;
                forceActiveFocus();
            }
            function shut(): void {
                visible = false;
                view.source = "";
                back.forceActiveFocus();
            }
            visible: false
            z: 3
            anchors.fill: parent
            color: "#F0081418"
            Keys.onPressed: shut()
            Image {
                id: view
                anchors.fill: parent
                anchors.margins: 20
                asynchronous: true
                fillMode: Image.PreserveAspectFit
                sourceSize.width: 1600
                mipmap: true
            }
            MouseArea {
                anchors.fill: parent
                onClicked: large.shut()
            }
        }

        Work {
            id: work
            z: 2
            anchors.bottom: parent.bottom
            anchors.margins: 12
            anchors.left: parent.left
            anchors.right: parent.right
            color: "#182328"
            onEnded: list.running = true
        }
    }
}
