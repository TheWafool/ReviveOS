pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io

// The user's choices, kept in ~/.config/revive/desktop.json.
Singleton {
    id: me

    property alias bar: data.bar
    property alias pinned: data.pinned
    property alias floating: data.floating
    property alias titles: data.titles
    property alias height: data.height

    // Name and description of every part the taskbar can have.
    readonly property var parts: ({
            start: ["Start menu", "view-app-grid-symbolic"],
            tasks: ["Apps", "window"],
            spacer: ["Empty space", "distribute-horizontal-equal"],
            desktops: ["Desktops", "virtual-desktops"],
            music: ["Music", "music-note-16th"],
            load: ["Processor and memory", "speedometer"],
            tray: ["App icons", "arrow-up"],
            status: ["Network and sound", "configure"],
            clock: ["Clock", "clock"],
            peek: ["Show desktop", "user-desktop"]
        })
    readonly property list<string> usual: ["start", "tasks", "spacer", "tray", "status", "clock", "peek"]

    function add(name: string): void {
        const at = bar.indexOf("spacer") + 1;
        bar = [...bar.slice(0, at), name, ...bar.slice(at)];
    }
    function remove(i: int): void {
        bar = bar.filter((b, n) => n !== i);
    }
    function move(from: int, to: int): void {
        const l = [...bar];
        l.splice(to, 0, ...l.splice(from, 1));
        bar = l;
    }
    function pin(id: string, on: bool): void {
        pinned = on ? [...pinned, id] : pinned.filter(p => p !== id);
    }

    FileView {
        id: file
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/revive/desktop.json"
        printErrors: false
        watchChanges: true
        blockLoading: true
        onFileChanged: reload()
        onAdapterUpdated: writeAdapter()

        JsonAdapter {
            id: data
            property list<string> bar: me.usual
            property list<string> pinned: ["foot"]
            property bool floating: true
            property bool titles: false
            property int height: 48
        }
    }
}
