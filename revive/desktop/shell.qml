// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root

    // The open panel: "start", "quick" or none.
    property string panel
    property string chosen

    // Once the notifications work.
    Timer {
        running: true
        interval: 4000
        onTriggered: Quickshell.execDetached(["revive", "desk", "repaired"])
    }

    function toggle(what: string): void {
        panel = panel === what ? "" : what;
    }

    IpcHandler {
        target: "start"
        function toggle(): void {
            root.toggle("start");
        }
        function edit(): void {
            root.toggle("edit");
        }
        function open(what: string): void {
            root.toggle(what);
        }
        function quick(): void {
            root.toggle("quick");
        }
    }

    IpcHandler {
        target: "music"
        function up(): void {
            Playing.join();
        }
        function key(what: string): void {
            Playing.press(what);
        }
        function show(): void {
            Playing.show();
        }
    }

    IpcHandler {
        target: "addons"
        function set(name: string, on: bool): void {
            Addons.look();
            Addons.set(name, {
                on: on
            });
        }
        function key(name: string, number: int): void {
            Addons.send(name, {
                key: number
            });
        }
    }

    Variants {
        model: Quickshell.screens
        Desktop {
            onConfigure: {
                root.chosen = "";
                root.panel = "edit";
            }
        }
    }
    // The screen settings chosen in the Control Center.
    Component.onCompleted: {
        Addons.hosting = true;
        for (const [name, [mode, scale]] of Object.entries(Settings.opt.screens))
            Quickshell.execDetached(["wlr-randr", "--output", name, "--mode", mode, "--scale", String(scale)]);
    }
    NoticePopups {}
    Lock {}
    Ask {}
    Variants {
        model: Quickshell.screens
        Taskbar {
            panel: root.panel
            onToggle: what => root.toggle(what)
            onConfigure: id => {
                root.chosen = id;
                root.panel = "edit";
            }
        }
    }
    // The guard spares the app in use, so it has to know which one that is.
    FileView {
        id: focus
        path: Quickshell.env("XDG_RUNTIME_DIR") + "/revive-focus"
        printErrors: false
        atomicWrites: true
    }
    Connections {
        target: ToplevelManager
        function onActiveToplevelChanged(): void {
            focus.setText((ToplevelManager.activeToplevel?.appId ?? "") + "\n");
        }
    }
    Choke {}
    LazyLoader {
        active: root.panel === "start"
        StartMenu {
            onFinished: next => root.panel = next
        }
    }
    LazyLoader {
        active: root.panel === "calendar"
        Calendar {
            onFinished: next => root.panel = next
        }
    }
    LazyLoader {
        active: root.panel === "edit"
        Editor {
            chosen: root.chosen
            onDone: root.panel = ""
        }
    }
    LazyLoader {
        active: root.panel.startsWith("addon:")
        AddonPanel {
            type: root.panel
            onFinished: next => root.panel = next
        }
    }
    LazyLoader {
        active: root.panel === "quick"
        Quick {
            onFinished: next => root.panel = next
        }
    }
}
