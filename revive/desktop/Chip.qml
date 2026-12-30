import QtQuick

// A play chip with its value.
Rectangle {
    id: me
    property int worth: 5
    property bool on: true
    signal pressed
    readonly property color dye: ({
            5: "#C23B3B",
            25: "#2E8B57",
            100: "#23303A",
            500: "#7A3FA0"
        })[worth] ?? "#19808F"
    width: 52
    height: width
    radius: width / 2
    color: dye
    opacity: on ? 1 : 0.4
    border.width: 4
    border.color: mouse.containsMouse && on ? "#FFE08A" : "#F3F8F9"
    Accessible.role: Accessible.Button
    Accessible.name: "Bet " + worth
    Rectangle {
        anchors.centerIn: parent
        width: parent.width - 16
        height: width
        radius: width / 2
        color: "transparent"
        border.color: "#80FFFFFF"
    }
    Label {
        anchors.centerIn: parent
        text: me.worth
        font.weight: Font.Bold
        font.pixelSize: me.worth > 99 ? 14 : 16
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        enabled: me.on
        onClicked: me.pressed()
    }
}
