import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Qt.labs.folderlistmodel

// The wallpaper, the icons of ~/Desktop on it, and the widgets.
PanelWindow {
    id: me

    required property var modelData
    readonly property bool first: modelData === Quickshell.screens[0]
    readonly property string home: Quickshell.env("HOME")
    signal configure

    screen: modelData
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.OnDemand
    color: Theme.base

    function addGadget(type: string, x: real, y: real): void {
        Settings.put("gadgets", [...Settings.opt.gadgets, {
                id: "g" + Math.random().toString(36).slice(2, 8),
                type: type,
                x: x / width,
                y: y / height,
                text: ""
            }]);
    }

    Image {
        anchors.fill: parent
        source: Settings.opt.wallpaper || "wallpaper.jpg"
        // No larger than the screen, whatever the picture is.
        sourceSize: Qt.size(width * me.modelData.devicePixelRatio, 0)
        asynchronous: true
        fillMode: Image.PreserveAspectCrop
    }
    Menu {
        id: menu
        up: false
    }
    Item {
        id: spot
        width: 1
        height: 1
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: e => {
            icons.chosen = "";
            icons.forceActiveFocus();
            if (e.button !== Qt.RightButton)
                return;
            spot.x = e.x;
            spot.y = e.y;
            const x = e.x, y = e.y;
            menu.show(spot, [["Open terminal", () => Quickshell.execDetached({
                            command: ["revive", "desk", "open", "revive-terminal", "revive", "app", "terminal"],
                            workingDirectory: me.home + "/Desktop"
                        })], ["New folder", () => folder.running = true], ["Add clock", () => me.addGadget("clock", x, y)], ["Add note", () => me.addGadget("note", x, y)], ["Add PC load", () => me.addGadget("load", x, y)], ["Add calendar", () => me.addGadget("month", x, y)], ...Object.entries(Addons.widgets).map(([type, w]) => ["Add " + (w.name ?? w.addon), () => me.addGadget(type, x, y)]), ["Edit taskbar", () => me.configure()], ["Look and settings", () => System.run("revive-control", "revive", "app", "control", "look")]]);
        }
    }
    Process {
        id: folder
        command: ["sh", "-c", 'cd ~/Desktop || exit; n="New folder"; i=2; while [ -e "$n" ]; do n="New folder $i"; i=$((i+1)); done; mkdir "$n"']
    }

    // Icons fill columns from the top left. Dragged ones stay where they were put.
    Item {
        id: icons
        visible: me.first && Settings.opt.icons
        anchors.fill: parent
        anchors.topMargin: Settings.look.place === "top" ? Settings.height + 12 : 12
        anchors.bottomMargin: Settings.look.place === "top" ? 12 : Settings.height + 12
        anchors.leftMargin: 8
        property string chosen
        readonly property int wide: 100
        readonly property int high: 104
        readonly property int rows: Math.max(1, Math.floor(height / high))
        readonly property int columns: Math.max(1, Math.floor(width / wide))
        focus: true

        // Where each file goes: its own place if it has one, otherwise the next free one.
        readonly property var cells: {
            const out = {}, used = new Set(), names = [];
            for (let i = 0; i < files.count; i++)
                names.push(files.get(i, "fileName"));
            for (const n of names) {
                const c = Settings.opt.places[n];
                if (c && c[0] < columns && c[1] < rows && !used.has(c.join())) {
                    out[n] = c;
                    used.add(c.join());
                }
            }
            let at = 0;
            for (const n of names) {
                if (out[n])
                    continue;
                while (used.has([Math.floor(at / rows), at % rows].join()))
                    at++;
                out[n] = [Math.floor(at / rows), at % rows];
                used.add(out[n].join());
            }
            return out;
        }
        FolderListModel {
            id: files
            folder: "file://" + me.home + "/Desktop"
            showDirsFirst: true
            sortCaseSensitive: false
        }
        Keys.onReturnPressed: grid.itemOf(chosen)?.start()
        Keys.onDeletePressed: grid.itemOf(chosen)?.trash()

        Repeater {
            id: grid
            model: me.first ? files : null
            function itemOf(name: string): Item {
                for (let i = 0; i < count; i++)
                    if (itemAt(i).fileName === name)
                        return itemAt(i);
                return null;
            }
            Item {
                id: icon
                required property string fileName
                required property string filePath
                required property string fileSuffix
                required property bool fileIsDir
                // Only apps that are installed are started. Other start files are only files.
                readonly property var app: fileSuffix === "desktop" ? System.apps.find(a => a.id === fileName.slice(0, -8)) ?? null : null
                readonly property var cell: icons.cells[fileName] ?? [0, 0]
                readonly property bool on: icons.chosen === fileName

                function start(): void {
                    if (app)
                        System.open(app);
                    else
                        Quickshell.execDetached(["xdg-open", filePath]);
                }
                function trash(): void {
                    Quickshell.execDetached(["gio", "trash", filePath]);
                }

                x: hold.drag.active ? x : cell[0] * icons.wide
                y: hold.drag.active ? y : cell[1] * icons.high
                z: hold.drag.active ? 2 : 0
                width: icons.wide
                height: icons.high

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 2
                    radius: Theme.control
                    color: icon.on ? "#605ADDEA" : hold.containsMouse ? Theme.hover : "transparent"
                    border.width: icon.on || hold.containsMouse ? 1 : 0
                    border.color: "#60FFFFFF"
                }
                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 10
                    width: 48
                    height: 48
                    sourceSize: Qt.size(96, 96)
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    source: icon.app ? Quickshell.iconPath(icon.app.icon, "application-x-executable") : System.picture(icon.filePath, icon.fileSuffix, icon.fileIsDir)
                }
                Label {
                    x: 6
                    y: 62
                    width: parent.width - 12
                    height: 36
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignTop
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    text: icon.app ? System.title(icon.app) : icon.fileName
                    font.pixelSize: 13
                    style: Text.Outline
                    styleColor: "#B0021217"
                }
                MouseArea {
                    id: hold
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    drag.target: icon
                    drag.threshold: 8
                    onPressed: {
                        icons.chosen = icon.fileName;
                        icons.forceActiveFocus();
                    }
                    onReleased: if (drag.active) {
                        const c = [Math.max(0, Math.min(icons.columns - 1, Math.round(icon.x / icons.wide))), Math.max(0, Math.min(icons.rows - 1, Math.round(icon.y / icons.high)))];
                        const taken = Object.keys(icons.cells).some(n => n !== icon.fileName && icons.cells[n].join() === c.join());
                        // Everything keeps the place it has now, so nothing else jumps.
                        Settings.put("places", Object.assign({}, icons.cells, taken ? {} : {
                            [icon.fileName]: c
                        }));
                        icon.x = Qt.binding(() => hold.drag.active ? icon.x : icon.cell[0] * icons.wide);
                        icon.y = Qt.binding(() => hold.drag.active ? icon.y : icon.cell[1] * icons.high);
                    }
                    onDoubleClicked: e => {
                        if (e.button === Qt.LeftButton)
                            icon.start();
                    }
                    onClicked: e => {
                        if (e.button === Qt.RightButton)
                            menu.show(icon, [["Open", () => icon.start()], [icon.app ? "Remove from desktop" : "Move to trash", () => icon.trash()]]);
                    }
                }
            }
        }
    }

    Repeater {
        model: ScriptModel {
            values: me.first ? Settings.opt.gadgets : []
            objectProp: "id"
        }
        Gadget {
            required property var modelData
            it: modelData
            area: Qt.size(me.width, me.height)
        }
    }
}
