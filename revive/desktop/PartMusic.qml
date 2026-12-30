import QtQuick
import Quickshell.Services.Mpris

Part {
    id: me
    readonly property var player: [...Mpris.players.values].find(p => p.isPlaying) ?? Mpris.players.values[0] ?? null

    label: "Music"
    width: player ? 220 : bar.editing ? 48 : 0
    visible: width > 0
    onPressed: player?.togglePlaying()
    onWheeled: s => s > 0 ? player?.next() : player?.previous()
    Symbol {
        x: 12
        anchors.verticalCenter: parent.verticalCenter
        name: !me.player ? "music-note-16th" : me.player.isPlaying ? "media-playback-pause" : "media-playback-start"
    }
    Label {
        visible: me.player !== null
        x: 42
        width: parent.width - 50
        height: parent.height
        text: (me.player?.trackTitle ?? "") + (me.player?.trackArtist ? "  " + me.player.trackArtist : "")
    }
}
