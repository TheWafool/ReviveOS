pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io

// The user's choices, kept in ~/.config/revive/desktop.json.
Singleton {
    id: me

    // Widgets from left to right: { id, type, set }. `set` holds changed options only.
    readonly property var bar: data.bar
    readonly property var pinned: data.pinned
    // How often each app was started.
    readonly property var used: data.used
    // How the bar looks, see `usual`.
    readonly property var look: Object.assign({}, usual, data.look)
    readonly property int height: look.height

    readonly property var usual: ({
            place: "bottom",
            wide: "full",
            align: "center",
            hide: "never",
            back: "solid",
            floating: false,
            height: 46,
            corners: 0
        })
    // Ready-made bars. They keep the pinned apps.
    readonly property var layouts: [
        {
            name: "Revive",
            look: {},
            bar: ["start", "tasks", "spacer", "music", "tray", "status", "notices", "clock", "peek"]
        },
        {
            name: "Floating",
            look: {
                floating: true,
                corners: 10,
                height: 50
            },
            bar: ["spacer", "start", "tasks", "spacer", "music", "tray", "status", "notices", "clock"]
        },
        {
            name: "Classic",
            look: {
                floating: false,
                corners: 0,
                height: 40
            },
            bar: [["start", {
                        text: "Start"
                    }], ["tasks", {
                        names: true
                    }], "spacer", "music", "tray", "status", "notices", "clock"]
        },
        {
            name: "Dock",
            look: {
                wide: "fit",
                floating: true,
                height: 60,
                corners: 14,
                hide: "maximized"
            },
            bar: ["start", ["tasks", {
                        size: 70
                    }], "status", "clock"]
        }
    ]

    // Single values, see `plain`.
    readonly property var opt: Object.assign({}, plain, data.opt)
    readonly property var plain: ({
            wallpaper: "",
            quiet: false,
            lockAfter: 10,
            screenAfter: 15,
            icons: true,
            places: {},
            screens: {},
            addons: {},
            gadgets: []
        })

    property var past: []

    function put(key: string, value: var): void {
        data.opt = Object.assign({}, data.opt, {
            [key]: value
        });
    }

    function remember(): void {
        past = [...past.slice(-50), JSON.stringify([data.bar, data.look])];
    }
    function undo(): void {
        if (past.length === 0)
            return;
        const [bar, look] = JSON.parse(past[past.length - 1]);
        past = past.slice(0, -1);
        data.bar = bar;
        data.look = look;
    }
    function make(part: var): var {
        const [type, set] = typeof part === "string" ? [part, {}] : part;
        return {
            id: type + Math.random().toString(36).slice(2, 8),
            type: type,
            set: set
        };
    }
    function setBar(list: var): void {
        remember();
        data.bar = list;
    }
    function setLook(key: string, value: var): void {
        if (look[key] === value)
            return;
        remember();
        data.look = Object.assign({}, data.look, {
            [key]: value
        });
    }
    function setOption(id: string, key: string, value: var): void {
        remember();
        data.bar = bar.map(p => p.id === id ? {
                id: p.id,
                type: p.type,
                set: Object.assign({}, p.set, {
                    [key]: value
                })
            } : p);
    }
    function useLayout(l: var): void {
        remember();
        data.bar = l.bar.map(make);
        data.look = l.look;
    }
    function count(id: string): void {
        data.used = Object.assign({}, data.used, {
            [id]: (data.used[id] ?? 0) + 1
        });
    }
    function pin(id: string, on: bool): void {
        data.pinned = on ? [...pinned, id] : pinned.filter(p => p !== id);
    }

    FileView {
        path: (Quickshell.env("XDG_CONFIG_HOME") || Quickshell.env("HOME") + "/.config") + "/revive/desktop.json"
        printErrors: false
        watchChanges: true
        blockLoading: true
        onFileChanged: reload()
        onAdapterUpdated: writeAdapter()

        JsonAdapter {
            id: data
            property var bar: me.layouts[0].bar.map((t, i) => ({
                        id: t + i,
                        type: t,
                        set: {}
                    }))
            property var look: ({})
            property var pinned: ["revive-files", "revive-terminal"]
            property var used: ({})
            property var opt: ({})
        }
    }
}
