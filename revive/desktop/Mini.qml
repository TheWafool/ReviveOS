import QtQuick

// A small picture of a screen with a bar, to choose how the real one looks.
Rectangle {
    id: me

    property var look: ({})
    property string name
    property bool on: false
    readonly property var full: Object.assign({}, Settings.usual, look)
    readonly property bool hides: full.hide !== "never"
    signal pressed

    width: 92
    height: 82
    radius: Theme.control
    color: on ? Theme.raised : mouse.containsMouse || activeFocus ? Theme.hover : "transparent"
    border.width: on ? 2 : 0
    border.color: Theme.main
    activeFocusOnTab: true
    Accessible.role: Accessible.RadioButton
    Accessible.name: name
    Accessible.checked: on
    Keys.onSpacePressed: pressed()

    Rectangle {
        id: screen
        x: 8
        y: 8
        width: parent.width - 16
        height: 44
        radius: 5
        gradient: Gradient {
            GradientStop {
                position: 0
                color: "#0C5563"
            }
            GradientStop {
                position: 1
                color: "#37B0C0"
            }
        }
        border.color: Theme.edge
        clip: true
        // A window, where hiding is about windows.
        Rectangle {
            visible: me.hides
            x: me.full.hide === "maximized" ? 0 : 16
            y: me.full.hide === "maximized" ? 0 : 8
            width: me.full.hide === "maximized" ? parent.width : parent.width - 32
            height: me.full.hide === "maximized" ? parent.height : parent.height - 11
            radius: 3
            color: "#5C7F88"
            z: me.full.hide === "under" ? 2 : 0
        }
        Rectangle {
            readonly property int gap: me.full.floating ? 3 : 0
            readonly property bool fit: me.full.wide === "fit"
            z: 1
            width: fit ? parent.width * 0.5 : parent.width - 2 * gap
            height: 8
            x: !fit ? gap : me.full.align === "left" ? gap : me.full.align === "right" ? parent.width - width - gap : (parent.width - width) / 2
            y: me.full.place === "top" ? gap : parent.height - height - gap + (me.full.hide === "auto" || me.full.hide === "maximized" ? 6 : 0)
            radius: Math.min(4, me.full.corners / 4)
            color: me.full.back === "none" ? "transparent" : me.full.back === "glass" ? Qt.alpha(Theme.light, 0.4) : "#0A2E37"
            Row {
                visible: me.full.back === "none"
                anchors.centerIn: parent
                spacing: 5
                Repeater {
                    model: 5
                    Rectangle {
                        width: 5
                        height: 5
                        radius: 2
                        color: Theme.light
                    }
                }
            }
        }
    }
    Label {
        anchors.top: screen.bottom
        width: parent.width
        height: 28
        horizontalAlignment: Text.AlignHCenter
        text: me.name
        font.pixelSize: Theme.small
        color: me.on ? Theme.white : Theme.mist
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
