import QtQuick

// Glass: the soft wallpaper shows through, light falls on the upper part, and the edge is
// a dark line with a bright one inside it. Only plain shapes, so it needs no graphics driver.
Item {
    id: me

    property real radius: Theme.round
    property real cover: 0.68
    property bool shadow: true
    // How far the light reaches down.
    property real shine: Math.min(height * 0.48, 46)
    // Size of the screen, and where this item's window starts on it.
    property size area: Qt.size(0, 0)
    property point origin: Qt.point(0, 0)

    // The shadow: soft because it is many faint layers.
    Repeater {
        model: me.shadow ? 9 : 0
        Rectangle {
            required property int index
            anchors.fill: parent
            anchors.margins: -index - 1
            anchors.topMargin: 2 - index
            anchors.bottomMargin: -index - 4
            radius: me.radius + index + 1
            color: "#12000A0E"
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: me.radius
        color: Theme.panel
    }
    // The wallpaper in slices: at round corners the first and last rows are shorter.
    Repeater {
        model: {
            const r = Math.min(me.radius, me.height / 2), out = [], n = Math.ceil(r);
            for (let y = 0; y < n; y++) {
                const cut = Math.ceil(r - Math.sqrt(Math.max(0, r * r - (r - y - 0.5) * (r - y - 0.5))) + 0.3);
                const last = out[out.length - 1];
                if (last && last[2] === cut)
                    last[1]++;
                else
                    out.push([y, 1, cut]);
            }
            return [...out, [n, me.height - 2 * n, 0], ...out.map(([y, h, c]) => [me.height - y - h, h, c])];
        }
        Item {
            id: slice
            required property var modelData
            x: modelData[2]
            y: modelData[0]
            width: me.width - 2 * x
            height: modelData[1]
            clip: true
            Image {
                visible: me.area.width > 0
                x: -slice.x - me.x - me.origin.x
                y: -slice.y - me.y - me.origin.y
                width: me.area.width
                height: me.area.height
                source: Settings.opt.wallpaper || "wallpaper-soft.jpg"
                sourceSize: Settings.opt.wallpaper ? Qt.size(24, 0) : undefined
                fillMode: Image.PreserveAspectCrop
            }
            Rectangle {
                anchors.fill: parent
                color: Qt.alpha(Theme.panel, me.cover)
            }
            Rectangle {
                y: -slice.y
                width: parent.width
                height: me.shine
                gradient: light
            }
        }
    }
    Gradient {
        id: light
        // Strong only at the very top, so that text stays easy to read.
        GradientStop {
            position: 0
            color: "#60FFFFFF"
        }
        GradientStop {
            position: 0.3
            color: "#20FFFFFF"
        }
        GradientStop {
            position: 1
            color: "#10FFFFFF"
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: me.radius
        color: "transparent"
        border.color: "#D0021217"
    }
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Math.max(0, me.radius - 1)
        color: "transparent"
        border.color: "#58FFFFFF"
    }
}
