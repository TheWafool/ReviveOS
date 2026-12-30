import QtQuick
import Quickshell.Wayland

Part {
    id: me
    property var away: []

    label: "Show desktop"
    width: opts.look === "icon" ? height : 16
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
    // A pane of glass at the end of the bar.
    Rectangle {
        visible: me.opts.look !== "icon"
        anchors.fill: parent
        anchors.leftMargin: 2
        radius: 3
        color: me.hovered ? "#60FFFFFF" : "#1CFFFFFF"
        border.color: "#90021217"
        Rectangle {
            anchors.fill: parent
            anchors.margins: 1
            radius: 2
            color: "transparent"
            border.color: "#48FFFFFF"
        }
    }
}
