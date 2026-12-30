import QtQuick
import Quickshell
import Quickshell.Networking

Popup {
    id: quick

    right: true
    wide: 400
    high: body.height + 32

    Item {
        focus: true
        Keys.onEscapePressed: quick.done("")
    }
    Column {
        id: body
        x: 16
        y: 16
        width: parent.width - 32
        spacing: 12

        Grid {
            columns: 2
            spacing: 8
            Tile {
                width: (body.width - 8) / 2
                name: System.wifi ? "Wi-Fi" : "Network"
                icon: System.netIcon
                state_: System.netName
                on: System.wire !== null || System.wifiNet !== null
                onPressed: if (System.wifi)
                    Networking.wifiEnabled = !Networking.wifiEnabled
            }
            Tile {
                width: (body.width - 8) / 2
                name: "Bluetooth"
                icon: "network-bluetooth"
                state_: !System.blue ? "Not in this PC" : !System.blue.enabled ? "Off" : System.blueOn.length > 0 ? System.blueOn[0].name : "On"
                on: System.blue?.enabled ?? false
                onPressed: if (System.blue)
                    System.blue.enabled = !System.blue.enabled
            }
        }
        // Volume: the whole bar is the handle.
        Rectangle {
            id: volume
            width: body.width
            height: 48
            radius: Theme.control
            color: Theme.raised
            Accessible.role: Accessible.Slider
            Accessible.name: "Volume"

            Rectangle {
                width: Math.max(48, parent.width * Math.min(1, System.volume))
                height: parent.height
                radius: Theme.control
                color: System.muted ? Theme.hover : Theme.pulse
            }
            Label {
                anchors.right: parent.right
                anchors.rightMargin: 14
                height: parent.height
                text: System.muted ? "Muted" : Math.round(System.volume * 100) + "%"
            }
            MouseArea {
                anchors.fill: parent
                onPressed: e => System.setVolume(e.x / width)
                onPositionChanged: e => System.setVolume(e.x / width)
                onWheel: e => System.setVolume(System.volume + e.angleDelta.y / 120 * 0.05)
            }
            Round {
                x: 4
                y: 4
                name: System.volumeIcon
                label: "Mute"
                onPressed: if (System.sink?.audio)
                    System.sink.audio.muted = !System.sink.audio.muted
            }
        }
        Tile {
            width: body.width
            name: "Pause everything"
            icon: "media-playback-pause"
            state_: "Same as the Pause key, or Super and Esc"
            onPressed: {
                Quickshell.execDetached(["revive", "choke", "pause-all"]);
                quick.done("");
            }
        }
    }
}
