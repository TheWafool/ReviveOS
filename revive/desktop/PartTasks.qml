import QtQuick
import Quickshell
import Quickshell.Wayland

// Pinned apps first, then the other open ones. Windows of one app share an icon.
Row {
    id: me

    required property var bar
    property var opts: ({})
    readonly property var groups: {
        const out = Settings.pinned.map(id => ({
                    key: id,
                    entry: DesktopEntries.byId(id),
                    windows: []
                })).filter(g => g.entry);
        for (const w of ToplevelManager.toplevels.values) {
            const entry = DesktopEntries.heuristicLookup(w.appId);
            const key = entry?.id ?? w.appId;
            let g = opts.names ? out.find(g => g.key === key && g.windows.length === 0) : out.find(g => g.key === key);
            if (!g) {
                g = {
                    key: key,
                    entry: entry,
                    windows: []
                };
                out.push(g);
            }
            g.windows.push(w);
        }
        return out;
    }

    function press(g: var): void {
        const now = g.windows.findIndex(w => w.activated);
        if (g.windows.length === 0)
            System.open(g.entry);
        else if (now >= 0 && g.windows.length === 1)
            g.windows[0].minimized = true;
        else
            g.windows[(now + 1) % g.windows.length].activate();
    }
    function choices(item: Item, g: var): void {
        const list = [];
        for (const w of g.windows.slice(0, 8))
            list.push([w.title || g.key, () => w.activate()]);
        if (g.entry) {
            const on = Settings.pinned.includes(g.key);
            list.push(["Open a new window", () => System.open(g.entry)]);
            list.push([on ? "Remove from taskbar" : "Keep on taskbar", () => Settings.pin(g.key, !on)]);
        }
        if (g.windows.length > 0)
            list.push([g.windows.length > 1 ? "Close all" : "Close", () => g.windows.forEach(w => w.close())]);
        bar.barMenu(item, list);
    }

    spacing: 4

    Repeater {
        model: ScriptModel {
            values: me.groups
            objectProp: "key"
        }
        Part {
            id: task
            required property var modelData
            readonly property int count: modelData.windows.length
            readonly property bool on: modelData.windows.some(w => w.activated)
            readonly property bool wide: me.opts.names && count > 0

            bar: me.bar
            width: wide ? me.opts.wide : height + 6
            open: on
            label: modelData.windows[0]?.title ?? modelData.entry?.name ?? modelData.key
            onPressed: me.press(modelData)
            onMenu: me.choices(task, modelData)

            Image {
                x: task.wide ? 10 : (parent.width - width) / 2
                y: (parent.height - height) / 2 - (task.wide ? 0 : 2)
                width: Math.round(Settings.height * me.opts.size / 100)
                height: width
                source: Quickshell.iconPath(task.modelData.entry?.icon ?? task.modelData.key, "application-x-executable")
                sourceSize: Qt.size(width, height)
            }
            Label {
                visible: task.wide
                x: Settings.height * me.opts.size / 100 + 20
                width: parent.width - x - 8
                height: parent.height
                text: task.label
            }
            // One mark for each window, a long one for the app in use.
            Row {
                visible: task.count > 0 && me.opts.mark !== "none"
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 1
                spacing: 3
                Repeater {
                    model: me.opts.mark === "line" ? 1 : Math.min(3, task.count)
                    Rectangle {
                        required property int index
                        width: me.opts.mark === "line" ? task.width - 12 : task.on && index === 0 ? 16 : 5
                        height: 3
                        radius: 1.5
                        color: task.on ? Theme.main : Theme.mist
                    }
                }
            }
        }
    }
}
