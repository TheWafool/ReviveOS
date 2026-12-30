import QtQuick
import Quickshell.Services.Mpris

Part {
    id: me
    readonly property var player: [...Mpris.players.values].find(p => p.isPlaying) ?? Mpris.players.values[0] ?? null

    label: "Music"
    width: player || bar.editing ? opts.wide : 0
    visible: width > 0
    onPressed: player?.togglePlaying()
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
            onPressed: me.player?.previous()
        }
        Round {
            size: 30
            picture: 18
            name: me.player?.isPlaying ? "media-playback-pause" : "media-playback-start"
            label: "Play or pause"
            onPressed: me.player?.togglePlaying()
        }
        Round {
            visible: me.opts.skip
            size: 30
            picture: 16
            name: "media-skip-forward"
            label: "Next"
            onPressed: me.player?.next()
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
            text: me.player?.trackTitle || "Nothing is playing"
            font.pixelSize: Theme.small
        }
        Label {
            visible: text !== "" && me.height > 34
            width: parent.width
            text: me.player?.trackArtist ?? ""
            font.pixelSize: 12
            color: Theme.mist
        }
    }
}
