import QtQuick

// An app in the store: icon, name, one line about it, stars.
Rectangle {
    id: me
    property var app
    property bool have: false
    signal pressed

    implicitWidth: 250
    implicitHeight: 92
    radius: Theme.control
    color: mouse.containsMouse || activeFocus ? Theme.hover : Theme.raised
    border.width: activeFocus ? 1 : 0
    border.color: Theme.light
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: (app?.title ?? app?.name ?? "") + ", " + (app?.about ?? "")
    Keys.onReturnPressed: pressed()
    Keys.onSpacePressed: pressed()

    AppPicture {
        id: picture
        x: 12
        y: 12
        app: me.app
        size: 48
    }
    Column {
        x: 72
        y: 10
        width: parent.width - x - 10
        spacing: 2
        Label {
            width: parent.width
            text: me.app?.title ?? me.app?.name ?? ""
            font.weight: Font.DemiBold
        }
        Label {
            width: parent.width
            text: me.app?.about ?? ""
            wrapMode: Text.Wrap
            maximumLineCount: 2
            lineHeight: 0.95
            font.pixelSize: Theme.small
            color: Theme.mist
        }
        Row {
            spacing: 8
            Stars {
                counts: me.app?.stars ?? []
                size: 12
            }
            Label {
                visible: text !== ""
                text: me.have ? "Installed" : me.app?.closed ? "Closed" : me.app?.name.startsWith("flathub:") ? "Flatpak" : ""
                color: me.have ? Theme.green : Theme.mist
                font.pixelSize: Theme.small
            }
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: me.pressed()
    }
}
