pragma Singleton
import QtQuick
import Quickshell

// Every widget the taskbar can have: what it is called, and what can be set.
// Kinds of options: switch, choice, slider, text.
Singleton {
    id: me

    // Ours, and those of the addons that are on.
    readonly property var all: {
        const out = Object.assign({}, built);
        for (const [type, w] of Object.entries(Addons.widgets))
            out[type] = {
                name: w.name ?? w.addon,
                about: w.about ?? Addons.found.find(a => a.id === w.addon)?.about ?? "",
                group: "Addons",
                options: []
            };
        return out;
    }
    readonly property var built: ({
            start: {
                name: "Start menu",
                about: "Opens your apps",
                group: "Basics",
                options: [
                    {
                        key: "text",
                        name: "Text beside it",
                        kind: "text",
                        usual: ""
                    }
                ]
            },
            tasks: {
                name: "Apps",
                about: "Pinned and open apps",
                group: "Basics",
                options: [
                    {
                        key: "names",
                        name: "Show window names",
                        kind: "switch",
                        usual: false
                    },
                    {
                        key: "wide",
                        name: "Width of a name",
                        kind: "slider",
                        from: 110,
                        to: 280,
                        usual: 180
                    },
                    {
                        key: "size",
                        name: "Icon size",
                        kind: "slider",
                        from: 45,
    to: 80,
                        unit: "%",
                        usual: 58
                    }
                ]
            },
            spacer: {
                name: "Empty space",
                about: "Pushes widgets apart",
                group: "Basics",
                options: [
                    {
                        key: "kind",
                        name: "Size",
                        kind: "choice",
                        choices: [["fill", "As much as fits"], ["fixed", "Fixed"]],
                        usual: "fill"
                    },
                    {
                        key: "size",
                        name: "Fixed size",
                        kind: "slider",
                        from: 8,
                        to: 200,
                        unit: " px",
                        usual: 24
                    }
                ]
            },
            desktops: {
                name: "Desktops",
                about: "Switches between desktops",
                group: "Windows",
                options: [
                    {
                        key: "look",
                        name: "Look",
                        kind: "choice",
                        choices: [["screens", "Screens"], ["numbers", "Numbers"], ["dots", "Dots"]],
                        usual: "screens"
                    }
                ]
            },
            peek: {
                name: "Show desktop",
                about: "Hides all windows, and brings them back",
                group: "Windows",
                options: [
                    {
                        key: "look",
                        name: "Look",
                        kind: "choice",
                        choices: [["line", "Thin line"], ["icon", "Icon"]],
                        usual: "line"
                    }
                ]
            },
            clock: {
                name: "Clock",
                about: "Time, date and calendar",
                group: "Information",
                options: [
                    {
                        key: "hours",
                        name: "Hours",
                        kind: "choice",
                        choices: [["12", "8:30 PM"], ["24", "20:30"]],
                        usual: "12"
                    },
                    {
                        key: "seconds",
                        name: "Show seconds",
                        kind: "switch",
                        usual: false
                    },
                    {
                        key: "date",
                        name: "Date",
                        kind: "choice",
                        choices: [["below", "Below"], ["beside", "Beside"], ["none", "Hidden"]],
                        usual: "below"
                    },
                    {
                        key: "format",
                        name: "Date format",
                        kind: "choice",
                        choices: [["ddd, MMM d", "Tue, Dec 29"], ["M/d/yyyy", "12/29/2026"], ["yyyy-MM-dd", "2026-12-29"], ["dddd", "Tuesday"]],
                        usual: "ddd, MMM d"
                    }
                ]
            },
            load: {
                name: "Processor and memory",
                about: "How busy this PC is",
                group: "Information",
                options: [
                    {
                        key: "look",
                        name: "Look",
                        kind: "choice",
                        choices: [["bars", "Bars"], ["graph", "Graph"], ["numbers", "Numbers"]],
                        usual: "bars"
                    },
                    {
                        key: "cpu",
                        name: "Processor",
                        kind: "switch",
                        usual: true
                    },
                    {
                        key: "ram",
                        name: "Memory",
                        kind: "switch",
                        usual: true
                    }
                ]
            },
            music: {
                name: "Music",
                about: "What is playing, with controls",
                group: "Information",
                options: [
                    {
                        key: "wide",
                        name: "Width",
                        kind: "slider",
                        from: 120,
                        to: 360,
                        unit: " px",
                        usual: 220
                    },
                    {
                        key: "skip",
                        name: "Buttons to skip",
                        kind: "switch",
                        usual: true
                    }
                ]
            },
            tray: {
                name: "App icons",
                about: "Apps that run in the background",
                group: "System",
                options: []
            },
            notices: {
                name: "Notifications",
                about: "Messages from apps",
                group: "System",
                options: [
                    {
                        key: "always",
                        name: "Show without messages",
                        kind: "switch",
                        usual: false
                    }
                ]
            },
            status: {
                name: "Quick settings",
                about: "Network, sound, Bluetooth, battery",
                group: "System",
                options: [
                    {
                        key: "net",
                        name: "Network",
                        kind: "switch",
                        usual: true
                    },
                    {
                        key: "sound",
                        name: "Sound",
                        kind: "switch",
                        usual: true
                    },
                    {
                        key: "blue",
                        name: "Bluetooth",
                        kind: "switch",
                        usual: false
                    },
                    {
                        key: "percent",
                        name: "Battery in percent",
                        kind: "switch",
                        usual: true
                    }
                ]
            }
        })
    readonly property var groups: ["All", "Basics", "Windows", "Information", "System", "Addons"]

    // The options of one widget, with the usual value where the user set nothing.
    function values(type: string, set: var): var {
        const out = {};
        for (const o of all[type]?.options ?? [])
            out[o.key] = set?.[o.key] ?? o.usual;
        return out;
    }
    function file(type: string): string {
        if (type.startsWith("addon:"))
            return "PartAddon.qml";
        return "Part" + type.charAt(0).toUpperCase() + type.slice(1) + ".qml";
    }
}
