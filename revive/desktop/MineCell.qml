import QtQuick

// One cell of Minesweeper: a pane of glass, or what is under it.
Item {
    id: me
    property var cell
    property int turn
    property string end
    property bool lit
    readonly property bool open: turn >= 0 && (cell?.open ?? false)
    readonly property bool flag: turn >= 0 && (cell?.flag ?? false)
    readonly property bool mine: turn >= 0 && (cell?.mine ?? false)
    // After the end every mine is shown.
    readonly property bool bare: open || (end === "lost" && mine && !flag)
    readonly property int near: turn >= 0 ? cell?.near ?? 0 : 0
    signal opened
    signal flagged

    Accessible.role: Accessible.Button
    Accessible.name: flag ? "Flag" : !open ? "Closed" : mine ? "Mine" : near > 0 ? near + " mines near" : "Empty"

    Rectangle {
        anchors.fill: parent
        anchors.margins: 0.5
        radius: me.bare ? 0 : 3
        color: me.open && me.mine ? "#E0564C" : "#D3E3E6"
        gradient: me.bare ? null : mouse.containsMouse || me.lit ? bright : glass
        border.width: me.lit ? 2 : 1
        border.color: me.lit ? "#FFFFFF" : me.bare ? "#A9C2C7" : "#07323C"
    }
    // The light edge of the glass.
    Rectangle {
        visible: !me.bare
        x: 2
        y: 2
        width: parent.width - 4
        height: 1
        color: "#90FFFFFF"
    }
    Label {
        visible: me.open && !me.mine && me.near > 0
        anchors.centerIn: parent
        text: me.near
        font.pixelSize: me.height * 0.6
        font.weight: Font.Bold
        color: ["", "#1257C4", "#17702E", "#C22A1F", "#3A2A9C", "#8A2A12", "#0F6A74", "#1B1B1B", "#5C6468"][me.near]
    }
    Image {
        visible: me.flag || (me.bare && me.mine)
        anchors.centerIn: parent
        width: Math.round(me.width * 0.7)
        height: width
        sourceSize: Qt.size(width, width)
        source: me.flag ? "games/flag.svg" : "games/mine.svg"
    }
    // A flag where no mine was.
    Label {
        visible: me.flag && me.end === "lost" && !me.mine
        anchors.centerIn: parent
        text: "✕"
        color: "#FF6A5E"
        font.pixelSize: me.height * 0.8
    }
    Gradient {
        id: glass
        GradientStop {
            position: 0
            color: "#5CC3D2"
        }
        GradientStop {
            position: 0.49
            color: "#2C98AA"
        }
        GradientStop {
            position: 0.51
            color: "#187A8C"
        }
        GradientStop {
            position: 1
            color: "#2A9DB0"
        }
    }
    Gradient {
        id: bright
        GradientStop {
            position: 0
            color: "#A5EEF6"
        }
        GradientStop {
            position: 0.49
            color: "#5DD0DF"
        }
        GradientStop {
            position: 0.51
            color: "#35B4C6"
        }
        GradientStop {
            position: 1
            color: "#62DBE8"
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
        onClicked: e => e.button === Qt.RightButton ? me.flagged() : me.opened()
        // Without a right button: hold.
        onPressAndHold: e => {
            if (e.button === Qt.LeftButton)
                me.flagged();
        }
    }
}
