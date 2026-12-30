import QtQuick
import QtQuick.Effects
import Quickshell.Widgets

// Glass: the soft wallpaper shows through, light falls on the upper part, and the edge is
// a dark line with a bright one inside it.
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

    RectangularShadow {
        visible: me.shadow
        anchors.fill: parent
        radius: me.radius
        offset.y: 3
        blur: 22
        color: "#A0000A0E"
    }
    ClippingRectangle {
        anchors.fill: parent
        radius: me.radius
        color: Theme.panel
        Image {
            visible: me.area.width > 0
            x: -me.x - me.origin.x
            y: -me.y - me.origin.y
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
            width: parent.width
            height: me.shine
            gradient: Gradient {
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
