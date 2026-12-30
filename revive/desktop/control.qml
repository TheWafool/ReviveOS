// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-control
import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Io
import Quickshell.Networking
import Quickshell.Services.Pipewire
import Qt.labs.folderlistmodel

ShellRoot {
    App {
        id: win
        title: "Control Center"
        pages: [["net", "Network", "network-wireless-100"], ["blue", "Bluetooth", "network-bluetooth"], ["sound", "Sound", "audio-volume-high"], ["screen", "Screen", "video-display"], ["look", "Look", "preferences-desktop-wallpaper"], ["power", "Power and lock", "system-shutdown"], ["addons", "Addons", "preferences-plugin"], ["pc", "This PC", "computer"]]
        page: Quickshell.env("REVIVE_ARGS") || "net"

        // --- Network
        Page {
            id: net
            visible: win.page === "net"
            title: "Network"
            property string asking
            property string note
            readonly property var found: [...(System.wifi?.networks.values ?? [])].filter(n => n.name !== "").sort((a, b) => b.connected - a.connected || b.known - a.known || b.signalStrength - a.signalStrength)
            Binding {
                when: System.wifi !== null
                target: System.wifi
                property: "scannerEnabled"
                value: net.visible && win.visible
            }
            Line {
                icon: "network-wired"
                name: "Cable"
                about: System.wire ? "Connected" : "Not plugged in"
            }
            Switch {
                visible: System.wifi !== null
                width: parent.width
                text: "Wi-Fi"
                on: Networking.wifiEnabled
                onPressed: Networking.wifiEnabled = !Networking.wifiEnabled
            }
            Label {
                visible: System.wifi === null
                text: "This PC has no Wi-Fi that ReviveOS can use."
                color: Theme.mist
            }
            Label {
                visible: net.note !== ""
                width: parent.width
                text: net.note
                color: Theme.amber
                wrapMode: Text.Wrap
            }
            Repeater {
                model: ScriptModel {
                    values: Networking.wifiEnabled ? net.found : []
                }
                Column {
                    id: one
                    required property var modelData
                    readonly property bool open: modelData.security === WifiSecurityType.Open || modelData.security === WifiSecurityType.Owe
                    readonly property bool asking: net.asking === modelData.name
                    width: parent.width
                    spacing: 6
                    Connections {
                        target: one.modelData
                        function onConnectedChanged(): void {
                            if (one.modelData.connected)
                                net.note = net.asking = "";
                        }
                        function onConnectionFailed(reason): void {
                            net.note = "Could not connect to " + one.modelData.name + ". " + (reason === ConnectionFailReason.NoSecrets || reason === ConnectionFailReason.WifiAuthTimeout ? "Is the password right?" : "Is it still in reach?");
                            if (!one.open)
                                net.asking = one.modelData.name;
                        }
                    }
                    Line {
                        icon: "network-wireless-" + [25, 50, 75, 100][Math.min(3, Math.floor(one.modelData.signalStrength * 4))]
                        name: one.modelData.name
                        about: one.modelData.connected ? "Connected" : one.modelData.stateChanging ? "Connecting..." : one.modelData.known ? "Saved" : one.open ? "Open, not protected" : ""
                        on: one.modelData.connected
                        Press {
                            text: one.modelData.connected ? "Disconnect" : "Connect"
                            back: Theme.raised
                            onPressed: {
                                net.note = "";
                                if (one.modelData.connected)
                                    one.modelData.disconnect();
                                else if (one.modelData.known || one.open)
                                    one.modelData.connect();
                                else
                                    net.asking = one.asking ? "" : one.modelData.name;
                            }
                        }
                        Press {
                            visible: one.modelData.known
                            text: "Forget"
                            onPressed: one.modelData.forget()
                        }
                    }
                    Row {
                        visible: one.asking
                        spacing: 8
                        Field {
                            id: psk
                            width: 320
                            hint: "Wi-Fi password"
                            secret: true
                            onVisibleChanged: if (visible)
                                grab()
                            onEntered: {
                                net.asking = "";
                                one.modelData.connectWithPsk(text);
                                text = "";
                            }
                            onEscaped: net.asking = ""
                        }
                        Press {
                            text: "Connect"
                            on: true
                            onPressed: psk.entered()
                        }
                    }
                }
            }
        }

        // --- Bluetooth
        Page {
            id: blue
            visible: win.page === "blue"
            title: "Bluetooth"
            Label {
                visible: System.blue === null
                text: "This PC has no Bluetooth that ReviveOS can use."
                color: Theme.mist
            }
            Switch {
                visible: System.blue !== null
                width: parent.width
                text: "Bluetooth"
                on: System.blue?.enabled ?? false
                onPressed: System.blue.enabled = !System.blue.enabled
            }
            Binding {
                when: System.blue?.enabled ?? false
                target: System.blue
                property: "discovering"
                value: blue.visible && win.visible
            }
            Repeater {
                model: ScriptModel {
                    values: System.blue?.enabled ? [...System.blue.devices.values].filter(d => d.name && !/^([0-9A-F]{2}-){5}/.test(d.name)).sort((a, b) => b.connected - a.connected || b.paired - a.paired) : []
                }
                Line {
                    id: dev
                    required property var modelData
                    icon: modelData.icon || "network-bluetooth"
                    name: modelData.name
                    about: modelData.connected ? "Connected" + (modelData.batteryAvailable ? ", battery " + Math.round(modelData.battery * 100) + "%" : "") : modelData.pairing ? "Pairing..." : modelData.paired ? "Paired" : ""
                    on: modelData.connected
                    Press {
                        text: dev.modelData.connected ? "Disconnect" : dev.modelData.paired ? "Connect" : "Pair"
                        back: Theme.raised
                        onPressed: {
                            const d = dev.modelData;
                            if (d.connected)
                                d.disconnect();
                            else if (d.paired)
                                d.connect();
                            else {
                                d.trusted = true;
                                d.pair();
                            }
                        }
                    }
                    Press {
                        visible: dev.modelData.paired
                        text: "Forget"
                        onPressed: dev.modelData.forget()
                    }
                }
            }
        }

        // --- Sound
        Page {
            id: sound
            visible: win.page === "sound"
            title: "Sound"
            readonly property var nodes: [...Pipewire.nodes.values].filter(n => n.audio && !n.isStream)
            PwObjectTracker {
                objects: sound.nodes
            }
            component Volume: Option {
                property var node
                width: parent.width
                option: ({
                        name: "Volume",
                        kind: "slider",
                        from: 0,
                        to: 100,
                        unit: "%"
                    })
                value: Math.round((node?.audio?.volume ?? 0) * 100)
                onChanged: v => {
                    if (node?.audio) {
                        node.audio.muted = false;
                        node.audio.volume = v / 100;
                    }
                }
            }
            Label {
                text: "Sound comes out of"
                color: Theme.mist
            }
            Repeater {
                model: ScriptModel {
                    values: sound.nodes.filter(n => n.isSink)
                }
                Line {
                    required property var modelData
                    icon: "audio-speakers"
                    name: modelData.description || modelData.name
                    on: modelData === Pipewire.defaultAudioSink
                    onPressed: Pipewire.preferredDefaultAudioSink = modelData
                }
            }
            Volume {
                node: Pipewire.defaultAudioSink
            }
            Label {
                topPadding: 14
                text: "Microphone"
                color: Theme.mist
            }
            Repeater {
                model: ScriptModel {
                    values: sound.nodes.filter(n => !n.isSink)
                }
                Line {
                    required property var modelData
                    icon: "audio-input-microphone"
                    name: modelData.description || modelData.name
                    on: modelData === Pipewire.defaultAudioSource
                    onPressed: Pipewire.preferredDefaultAudioSource = modelData
                }
            }
            Volume {
                visible: Pipewire.defaultAudioSource !== null
                node: Pipewire.defaultAudioSource
            }
        }

        // --- Screen
        Page {
            id: screens
            visible: win.page === "screen"
            title: "Screen"
            property var list: []
            property var before: null
            property int seconds: 0
            function apply(name: string, mode: string, scale: real): void {
                Quickshell.execDetached(["wlr-randr", "--output", name, "--mode", mode, "--scale", String(scale)]);
                again.restart();
            }
            function change(s: var, mode: string, scale: real): void {
                before = [s.name, s.now, s.scale];
                seconds = 15;
                apply(s.name, mode, scale);
            }
            Process {
                id: ask
                command: ["wlr-randr", "--json"]
                running: true
                stdout: StdioCollector {
                    onStreamFinished: screens.list = JSON.parse(text || "[]").filter(o => o.enabled).map(o => {
                        const word = m => m.width + "x" + m.height + "@" + m.refresh.toFixed(3) + "Hz";
                        const cur = o.modes.find(m => m.current) ?? o.modes[0];
                        const best = {};
                        for (const m of o.modes)
                            best[m.width + "x" + m.height + "@" + Math.round(m.refresh)] = m;
                        return {
                            name: o.name,
                            about: [o.make, o.model].filter(w => w && w !== "Unknown").join(" ") || o.name,
                            scale: o.scale,
                            now: word(cur),
                            modes: Object.values(best).sort((a, b) => b.width * b.height - a.width * a.height || b.refresh - a.refresh).slice(0, 18).map(m => [word(m), m.width + " × " + m.height + ", " + Math.round(m.refresh) + " Hz"])
                        };
                    })
                }
            }
            Timer {
                id: again
                interval: 900
                onTriggered: ask.running = true
            }
            // A picture nobody can see goes back by itself.
            Timer {
                running: screens.seconds > 0
                interval: 1000
                repeat: true
                onTriggered: if (--screens.seconds === 0)
                    screens.apply(...screens.before)
            }
            Rectangle {
                visible: screens.seconds > 0
                width: parent.width
                height: 60
                radius: 5
                color: "#5A4318"
                Label {
                    x: 16
                    height: parent.height
                    text: "Keep this? It goes back in " + screens.seconds + " seconds."
                }
                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8
                    Press {
                        text: "Go back"
                        glass: true
                        onPressed: {
                            screens.seconds = 0;
                            screens.apply(...screens.before);
                        }
                    }
                    Press {
                        text: "Keep"
                        on: true
                        onPressed: {
                            screens.seconds = 0;
                            const all = {};
                            screens.list.forEach(s => all[s.name] = [s.now, s.scale]);
                            Settings.put("screens", Object.assign({}, Settings.opt.screens, all));
                        }
                    }
                }
            }
            Repeater {
                model: screens.list
                Column {
                    id: monitor
                    required property var modelData
                    width: parent.width
                    spacing: 14
                    Label {
                        text: monitor.modelData.about
                        font.pixelSize: 17
                        font.weight: Font.DemiBold
                    }
                    Option {
                        width: parent.width
                        option: ({
                                name: "Resolution",
                                kind: "choice",
                                choices: monitor.modelData.modes
                            })
                        value: monitor.modelData.now
                        onChanged: v => screens.change(monitor.modelData, v, monitor.modelData.scale)
                    }
                    Option {
                        width: parent.width
                        option: ({
                                name: "Size of everything",
                                kind: "choice",
                                choices: [[1, "100%"], [1.25, "125%"], [1.5, "150%"], [1.75, "175%"], [2, "200%"]]
                            })
                        value: monitor.modelData.scale
                        onChanged: v => screens.change(monitor.modelData, monitor.modelData.now, v)
                    }
                }
            }
        }

        // --- Look
        Page {
            id: look
            visible: win.page === "look"
            title: "Look"
            Line {
                icon: "preferences-desktop"
                name: "Taskbar"
                about: "Widgets, place, size and ready-made bars"
                Press {
                    text: "Edit"
                    back: Theme.raised
                    onPressed: Quickshell.execDetached(["revive", "desk", "edit"])
                }
            }
            Switch {
                width: parent.width
                text: "Icons on the desktop"
                on: Settings.opt.icons
                onPressed: Settings.put("icons", !Settings.opt.icons)
            }
            Press {
                visible: Object.keys(Settings.opt.places).length > 0
                text: "Line up the icons again"
                back: Theme.raised
                onPressed: Settings.put("places", {})
            }
            Label {
                topPadding: 8
                text: "Wallpaper. Your own come from the Pictures folder."
                color: Theme.mist
            }
            FolderListModel {
                id: own
                folder: "file://" + Quickshell.env("HOME") + "/Pictures"
                nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.JPG", "*.PNG"]
                showDirs: false
            }
            Flow {
                width: parent.width
                spacing: 10
                component Paper: Rectangle {
                    id: paper
                    property string path
                    readonly property bool on: Settings.opt.wallpaper === path
                    width: 146
                    height: 90
                    radius: 5
                    color: Theme.sunken
                    border.width: on || activeFocus ? 3 : 1
                    border.color: on ? Theme.main : activeFocus ? Theme.light : "#021217"
                    activeFocusOnTab: true
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: path || "ReviveOS"
                    Keys.onSpacePressed: Settings.put("wallpaper", path)
                    Image {
                        anchors.fill: parent
                        anchors.margins: 3
                        asynchronous: true
                        source: paper.path || "wallpaper.jpg"
                        sourceSize: Qt.size(292, 180)
                        fillMode: Image.PreserveAspectCrop
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: Settings.put("wallpaper", paper.path)
                    }
                }
                Paper {}
                Repeater {
                    model: ["plain", "night", "dusk"]
                    Paper {
                        required property string modelData
                        path: Quickshell.shellPath("wallpapers/" + modelData + ".jpg")
                    }
                }
                Repeater {
                    model: own
                    Paper {
                        required property string filePath
                        path: "file://" + filePath
                    }
                }
            }
        }

        // --- Power
        Page {
            visible: win.page === "power"
            title: "Power and lock"
            readonly property var times: [[0, "Never"], [5, "5 minutes"], [10, "10 minutes"], [15, "15 minutes"], [30, "30 minutes"], [60, "1 hour"]]
            id: power
            Option {
                width: parent.width
                option: ({
                        name: "Lock by itself after",
                        kind: "choice",
                        choices: power.times
                    })
                value: Settings.opt.lockAfter
                onChanged: v => Settings.put("lockAfter", v)
            }
            Option {
                width: parent.width
                option: ({
                        name: "Turn the screen off after",
                        kind: "choice",
                        choices: power.times
                    })
                value: Settings.opt.screenAfter
                onChanged: v => Settings.put("screenAfter", v)
            }
            Switch {
                width: parent.width
                text: "Show new messages"
                on: !Settings.opt.quiet
                onPressed: Settings.put("quiet", !Settings.opt.quiet)
            }
        }

        // --- Addons
        Page {
            visible: win.page === "addons"
            title: "Addons"
            Label {
                width: parent.width
                wrapMode: Text.Wrap
                color: Theme.mist
                text: "Small programs that add widgets, shortcuts and search results. To write one, run `revive addon docs` in the terminal."
            }
            Repeater {
                model: Addons.found
                Column {
                    id: addon
                    required property var modelData
                    readonly property var mine: Settings.opt.addons[modelData.id] ?? ({})
                    readonly property var may: ({
                            web: "the internet",
                            run: "start programs",
                            files: "your files"
                        })
                    width: parent.width
                    spacing: 12
                    Line {
                        icon: addon.modelData.icon || "preferences-plugin"
                        name: addon.modelData.name || addon.modelData.id
                        about: addon.modelData.wrong || addon.modelData.about + (addon.modelData.needs.length > 0 ? " (may use: " + addon.modelData.needs.map(n => addon.may[n]).join(", ") + ")" : "")
                        on: addon.mine.on === true
                        Press {
                            text: addon.mine.on ? "Turn off" : "Turn on"
                            on: !addon.mine.on
                            back: Theme.raised
                            onPressed: Addons.set(addon.modelData.id, {
                                on: !addon.mine.on
                            })
                        }
                    }
                    Repeater {
                        model: addon.mine.on ? addon.modelData.options ?? [] : []
                        Option {
                            required property var modelData
                            x: 14
                            width: addon.width - 28
                            option: modelData
                            value: addon.mine.set?.[modelData.key] ?? modelData.usual
                            onChanged: v => Addons.set(addon.modelData.id, {
                                set: Object.assign({}, addon.mine.set, {
                                    [modelData.key]: v
                                })
                            })
                        }
                    }
                }
            }
        }

        // --- This PC
        Page {
            id: pc
            visible: win.page === "pc"
            title: "This PC"
            property var facts: []
            Process {
                running: true
                command: ["sh", "-c", '. /etc/os-release; echo "System|$PRETTY_NAME"; echo "Name|$(uname -n)"; echo "Processor|$(sed -n "s/^model name.*: //p" /proc/cpuinfo | head -1)"; awk "/MemTotal/{printf \\"Memory|%.1f GB\\\\n\\", \\$2/1048576}" /proc/meminfo; echo "Kernel|$(uname -r)"; df -h --output=size,avail / | awk "NR==2{print \\"Disk|\\" \\$2 \\" of \\" \\$1 \\" free\\"}"']
                stdout: StdioCollector {
                    onStreamFinished: pc.facts = text.trim().split("\n").map(l => l.split("|"))
                }
            }
            Rectangle {
                width: parent.width
                height: rows.height + 24
                radius: 5
                color: Theme.raised
                Column {
                    id: rows
                    x: 16
                    y: 12
                    width: parent.width - 32
                    Repeater {
                        model: pc.facts
                        Item {
                            id: fact
                            required property var modelData
                            width: rows.width
                            height: 30
                            Label {
                                height: parent.height
                                text: fact.modelData[0]
                                color: Theme.mist
                            }
                            Label {
                                x: 130
                                width: parent.width - 130
                                height: parent.height
                                text: fact.modelData[1] ?? ""
                            }
                        }
                    }
                }
            }
            Work {
                id: work
                width: parent.width
            }
            Line {
                icon: "system-software-update"
                name: "Update"
                about: "Gets the newest system and apps. You can go back afterwards."
                Press {
                    text: "Update"
                    on: true
                    onPressed: work.start("Updating", ["pkg", "update", "-y"], true)
                }
            }
            Line {
                icon: "edit-undo"
                name: "Go back"
                about: "Undoes the last change to apps or the system"
                Press {
                    text: "Undo"
                    back: Theme.raised
                    onPressed: work.start("Going back", ["pkg", "undo", "-y"])
                }
            }
            Line {
                icon: "tools-wizard"
                name: "Repair"
                about: "Finds out what is wrong and fixes it"
                Press {
                    text: "Open"
                    back: Theme.raised
                    onPressed: System.run("revive-terminal", "revive", "app", "terminal", "sudo", "-p", "Your password: ", "revive")
                }
            }
        }
    }
}
