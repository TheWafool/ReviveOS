import QtQuick

Part {
    id: me

    label: "Music"
    width: Playing.there || bar.editing ? opts.wide : 0
    visible: width > 0
    onPressed: Playing.show()
    Row {
        id: buttons
        x: 4
        anchors.verticalCenter: parent.verticalCenter
        Round {
            visible: me.opts.skip
            size: 30
            picture: 16
            name: "media-skip-backward"
            label: "Back"
            onPressed: Playing.press("back")
        }
        Round {
            size: 30
            picture: 18
            name: Playing.on ? "media-playback-pause" : "media-playback-start"
            label: "Play or pause"
            onPressed: Playing.press("toggle")
        }
        Round {
            visible: me.opts.skip
            size: 30
            picture: 16
            name: "media-skip-forward"
            label: "Next"
            onPressed: Playing.press("next")
        }
    }
    Column {
        anchors.left: buttons.right
        anchors.leftMargin: 6
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        Label {
            width: parent.width
            text: Playing.title
            font.pixelSize: Theme.small
        }
        Label {
            visible: text !== "" && me.height > 34
            width: parent.width
            text: Playing.artist
            font.pixelSize: 12
            color: Theme.mist
        }
    }
}
