import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root

    // The open panel: "start", "quick" or none.
    property string panel
    property string chosen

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
        function quick(): void {
            root.toggle("quick");
        }
    }

    Variants {
        model: Quickshell.screens
        PanelWindow {
            required property var modelData
            screen: modelData
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Background
            color: Theme.base
            Image {
                anchors.fill: parent
                source: "wallpaper.jpg"
                asynchronous: true
                fillMode: Image.PreserveAspectCrop
            }
        }
    }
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
        active: root.panel === "quick"
        Quick {
            onFinished: next => root.panel = next
        }
    }
}
