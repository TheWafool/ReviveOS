import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root

    property bool menu: false

    IpcHandler {
        target: "start"
        function toggle(): void {
            root.menu = !root.menu;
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
            color: Theme.teal
            Image {
                anchors.fill: parent
                source: "wallpaper.svg"
                sourceSize: Qt.size(width, height)
                fillMode: Image.PreserveAspectCrop
            }
        }
    }
    Variants {
        model: Quickshell.screens
        Taskbar {
            menu: root.menu
            onStart: root.menu = !root.menu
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
        active: root.menu
        StartMenu {
            onDone: root.menu = false
        }
    }
}
