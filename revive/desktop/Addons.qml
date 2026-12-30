pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io

// The addons that are turned on. Each runs as a process of its own, see src/addon.rs.
Singleton {
    id: me

    // Everything on this PC: { id, name, about, icon, needs, dir, own, wrong }.
    property var found: []
    // Only the desktop runs them. The Control Center just reads the list.
    property bool hosting: false
    // Search results: { addon, title, about, icon, press }.
    property var results: []
    property string asked
    readonly property var active: hosting ? found.filter(a => !a.wrong && Settings.opt.addons[a.id]?.on).map(a => a.id) : []

    // What each one shows, by name.
    property var live: ({})
    // "addon:NAME/ID": its widgets.
    readonly property var widgets: {
        const out = {};
        for (const [name, a] of Object.entries(live))
            for (const w of a.widgets ?? [])
                out["addon:" + name + "/" + w.id] = Object.assign({
                    addon: name
                }, w);
        return out;
    }

    function look(): void {
        list.running = true;
    }
    function set(name: string, change: var): void {
        Settings.put("addons", Object.assign({}, Settings.opt.addons, {
            [name]: Object.assign({
                on: false,
                set: {}
            }, Settings.opt.addons[name], change)
        }));
    }
    function send(name: string, what: var): void {
        for (const h of hosts.instances)
            if (h.modelData === name)
                h.write(JSON.stringify(what) + "\n");
    }
    function press(type: string, number: int, value: var): void {
        send(type.slice(6).split("/")[0], {
            press: number,
            value: value ?? null
        });
    }
    function search(words: string): void {
        asked = words;
        results = [];
        if (words)
            for (const [name, a] of Object.entries(live))
                if (a.search)
                    send(name, {
                        search: words
                    });
    }
    function keep(name: string, value: var): void {
        const all = Object.assign({}, live);
        if (value)
            all[name] = Object.assign({}, all[name], value);
        else
            delete all[name];
        live = all;
    }

    Component.onCompleted: look()
    onHostingChanged: look()

    Process {
        id: list
        command: ["revive", "addon", "list", "--json"]
        stdout: StdioCollector {
            onStreamFinished: me.found = JSON.parse(text || "[]")
        }
    }

    // The shortcuts of all addons go into the list of the window manager.
    readonly property string keys: {
        const out = [];
        for (const [name, a] of Object.entries(live))
            (a.keys ?? []).forEach((k, i) => out.push([k, name, i]));
        return JSON.stringify(out);
    }
    property string written: "[]"
    onKeysChanged: later.restart()
    Timer {
        id: later
        interval: 500
        onTriggered: if (me.keys !== me.written) {
            me.written = me.keys;
            Quickshell.execDetached(["revive", "addon", "keys", me.keys]);
        }
    }

    Variants {
        id: hosts
        model: me.active
        Process {
            id: host
            required property string modelData
            property int falls: 0
            readonly property string set: JSON.stringify(Settings.opt.addons[modelData]?.set ?? {})

            // Little memory and the last place in line, for it and everything it starts.
            command: ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--slice=background.slice", "-p", "MemoryMax=250M", "-p", "CPUWeight=20", "-p", "TasksMax=64", "--", "revive", "addon", "host", modelData]
            environment: ({
                    REVIVE_SET: set
                })
            running: true
            stdinEnabled: true
            onSetChanged: if (running)
                write('{"set":' + set + '}\n')
            Component.onDestruction: me.keep(modelData, null)
            onExited: {
                me.keep(modelData, null);
                falls++;
                if (falls < 4)
                    again.start();
                else
                    me.keep(modelData, {
                        error: "It stopped " + falls + " times and is not started again until the next login."
                    });
            }
            property Timer again: Timer {
                interval: 2000 * host.falls
                onTriggered: host.running = true
            }
            stdout: SplitParser {
                onRead: line => {
                    let m;
                    try {
                        m = JSON.parse(line);
                    } catch (e) {
                        return;
                    }
                    const name = host.modelData;
                    if (m.widgets)
                        me.keep(name, Object.assign({
                            error: ""
                        }, m));
                    else if (m.error)
                        me.keep(name, {
                            error: m.error
                        });
                    else if (m.notify)
                        Quickshell.execDetached(["notify-send", "-a", me.found.find(a => a.id === name)?.name ?? name, "-i", me.found.find(a => a.id === name)?.icon || "dialog-information", "--", m.notify[0], m.notify[1]]);
                    else if (m.copy !== undefined)
                        Quickshell.clipboardText = m.copy;
                    else if (m.open)
                        Quickshell.execDetached(["xdg-open", m.open]);
                    else if (m.log !== undefined)
                        console.log(name + ": " + m.log);
                    else if (m.found === me.asked && Array.isArray(m.results))
                        me.results = [...me.results, ...m.results.slice(0, 5).map(r => Object.assign({
                                addon: name
                            }, r))];
                }
            }
        }
    }
}
