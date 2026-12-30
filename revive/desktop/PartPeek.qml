import QtQuick
import Quickshell.Wayland

Part {
    id: me
    property var away: []

    label: "Show desktop"
    width: opts.look === "icon" ? height : 14
    onPressed: {
        const open = [...ToplevelManager.toplevels.values].filter(w => !w.minimized);
        if (open.length > 0) {
            away = open;
            open.forEach(w => w.minimized = true);
        } else {
            away.forEach(w => {
                if (w)
                    w.minimized = false;
            });
            away = [];
        }
    }
    Symbol {
        visible: me.opts.look === "icon"
        anchors.centerIn: parent
        name: "user-desktop"
    }
    Rectangle {
        visible: me.opts.look !== "icon"
        anchors.centerIn: parent
        width: 3
        height: parent.height * 0.5
        radius: 1.5
        color: parent.hovered ? Theme.white : Theme.edge
    }
}
