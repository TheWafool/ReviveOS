import QtQuick
import Quickshell
import Quickshell.Wayland

// Pinned apps first, then the other open ones. Windows of one app share an icon.
Row {
    id: me

    required property var bar
    property var opts: ({})
    readonly property var groups: {
        // Asked for by list, not by name: only the list tells when the apps are loaded.
        const apps = [...DesktopEntries.applications.values];
        const out = Settings.pinned.map(id => ({
                    key: id,
                    entry: apps.find(a => a.id === id),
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
            label: modelData.windows[0]?.title ?? modelData.entry?.name ?? modelData.key
            onPressed: {
                wait.stop();
                me.bar.preview(null, []);
                me.press(modelData);
            }
            onHoveredChanged: {
                if (hovered)
                    wait.restart();
                else
                    wait.stop();
                if (!hovered)
                    me.bar.preview(null, []);
            }
            Timer {
                id: wait
                interval: 350
                onTriggered: me.bar.preview(task, task.modelData.windows)
            }
            onMenu: me.choices(task, modelData)

            still: true
            // A pane of glass for open apps, a second one behind it for more windows.
            Rectangle {
                visible: task.count > 1
                anchors.fill: parent
                anchors.leftMargin: 6
                radius: 4
                color: "#24FFFFFF"
                border.color: "#A0021217"
            }
            Rectangle {
                id: pane
                visible: task.count > 0 || task.hovered
                anchors.fill: parent
                anchors.rightMargin: task.count > 1 ? 4 : 0
                radius: 4
                border.color: "#C0021217"
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: task.on ? "#8CFFFFFF" : "#50FFFFFF"
                    }
                    GradientStop {
                        position: 0.48
                        color: task.on ? "#54FFFFFF" : "#28FFFFFF"
                    }
                    GradientStop {
                        position: 0.5
                        color: task.on ? "#30FFFFFF" : "#0CFFFFFF"
                    }
                    GradientStop {
                        position: 1
                        color: task.on ? "#60FFFFFF" : "#1CFFFFFF"
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: 3
                    color: "transparent"
                    border.color: "#68FFFFFF"
                }
                // Light under the mouse.
                Item {
                    anchors.fill: parent
                    anchors.margins: 2
                    clip: true
                    opacity: task.hovered ? 1 : 0
                    Behavior on opacity {
                        NumberAnimation {
                            duration: 160
                        }
                    }
                    Image {
                        source: "light.svg"
                        width: parent.width * 1.5
                        height: parent.height * 1.6
                        x: task.mouseX - width / 2
                        y: parent.height * 0.25
                    }
                }
            }
            Image {
                x: task.wide ? 10 : (pane.width - width) / 2
                anchors.verticalCenter: parent.verticalCenter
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
        }
    }
}
