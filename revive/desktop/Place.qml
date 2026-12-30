import QtQuick

// A line on the glass side of the start menu.
Rectangle {
    id: me
    property string text
    property bool bold: false
    signal pressed

    height: 34
    radius: 4
    color: "transparent"
    border.color: mouse.containsMouse || activeFocus ? "#90FFFFFF" : "transparent"
    gradient: mouse.containsMouse ? lit : null
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: text
    Keys.onReturnPressed: pressed()
    Gradient {
        id: lit
        orientation: Gradient.Horizontal
        GradientStop {
            position: 0
            color: "#20FFFFFF"
        }
        GradientStop {
            position: 0.5
            color: "#58FFFFFF"
        }
        GradientStop {
            position: 1
            color: "#20FFFFFF"
        }
    }
    Label {
        x: 14
        width: parent.width - 20
        height: parent.height
        text: me.text
        font.weight: me.bold ? Font.DemiBold : Font.Medium
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
