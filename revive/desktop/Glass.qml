import QtQuick
import QtQuick.Effects
import Quickshell.Widgets

// The material of every panel: a dark sheet tinted by the wallpaper behind it, with light
// on its upper edge and a soft shadow. Much cheaper than blurring what is on the screen.
Item {
    id: me

    property real radius: Theme.round
    property real cover: 0.74
    property bool shadow: true
    // Size of the screen, and where this item's window starts on it.
    property size area: Qt.size(0, 0)
    property point origin: Qt.point(0, 0)

    RectangularShadow {
        visible: me.shadow
        anchors.fill: parent
        radius: me.radius
        offset.y: 6
        blur: 26
        spread: 0
        color: "#8C000000"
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
            source: "wallpaper-soft.jpg"
            fillMode: Image.PreserveAspectCrop
            smooth: true
        }
        Rectangle {
            anchors.fill: parent
            color: Qt.alpha(Theme.panel, me.cover)
        }
        Rectangle {
            width: parent.width
            height: Math.min(90, parent.height)
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#12FFFFFF"
                }
                GradientStop {
                    position: 1
                    color: "#00FFFFFF"
                }
            }
        }
    }
    Rectangle {
        anchors.fill: parent
        radius: me.radius
        color: "transparent"
        border.color: Theme.edge
    }
    Rectangle {
        x: me.radius
        width: parent.width - 2 * me.radius
        height: 1
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop {
                position: 0
                color: "#00FFFFFF"
            }
            GradientStop {
                position: 0.5
                color: "#50FFFFFF"
            }
            GradientStop {
                position: 1
                color: "#00FFFFFF"
            }
        }
    }
}
