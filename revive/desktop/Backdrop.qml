import QtQuick
import Quickshell

// Behind the login and lock screens: the softened wallpaper, the time and the name.
Item {
    id: me
    default property alias content: inside.data
    property alias corner: buttons.data

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }
    Image {
        anchors.fill: parent
        source: "wallpaper-soft.jpg"
        fillMode: Image.PreserveAspectCrop
    }
    Rectangle {
        anchors.fill: parent
        color: "#18021A20"
    }
    Item {
        id: inside
        anchors.fill: parent
    }
    Column {
        x: 32
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 26
        Label {
            text: Qt.formatTime(clock.date, "h:mm AP")
            font.pixelSize: 26
        }
        Label {
            text: Qt.formatDate(clock.date, "dddd, MMMM d")
            color: Theme.mist
        }
    }
    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 28
        spacing: 10
        Image {
            source: "orb.svg"
            width: 36
            height: 36
            sourceSize: Qt.size(72, 72)
        }
        Label {
            height: 36
            text: "ReviveOS"
            font.pixelSize: 22
            font.weight: Font.Medium
        }
    }
    Row {
        id: buttons
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 32
        anchors.bottomMargin: 28
        spacing: 8
    }
}
