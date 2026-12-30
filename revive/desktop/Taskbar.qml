import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Services.Pipewire
import Quickshell.Services.SystemTray
import Quickshell.Services.UPower
import Quickshell.Wayland
import Quickshell.WindowManager

PanelWindow {
    id: bar

    required property var modelData
    property bool menu
    signal start

    screen: modelData
    anchors {
        bottom: true
        left: true
        right: true
    }
    implicitHeight: Theme.bar
    color: Theme.ink

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property int loud: sink?.audio ? Math.round(sink.audio.volume * 100) : 0
    readonly property bool quiet: !sink?.audio || sink.audio.muted || loud === 0

    PwObjectTracker {
        objects: [bar.sink]
    }
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    RowLayout {
        anchors.fill: parent
        spacing: 4

        Press {
            Layout.preferredWidth: 58
            Layout.fillHeight: true
            radius: 0
            icon: "start.svg"
            picture: 30
            back: bar.menu ? Theme.well : "transparent"
            Accessible.name: "Start"
            onPressed: bar.start()
        }
        Repeater {
            model: ToplevelManager.toplevels
            Press {
                required property var modelData
                readonly property var entry: DesktopEntries.heuristicLookup(modelData.appId)

                Layout.fillWidth: true
                Layout.maximumWidth: 200
                Layout.minimumWidth: 40
                text: modelData.title
                icon: Quickshell.iconPath(entry?.icon ?? modelData.appId, "application-x-executable")
                on: modelData.activated
                back: modelData.minimized ? "transparent" : Theme.teal
                onPressed: {
                    if (modelData.activated)
                        modelData.minimized = true;
                    else
                        modelData.activate();
                }
            }
        }
        Item {
            Layout.fillWidth: true
        }
        Repeater {
            model: WindowManager.windowsets
            Press {
                required property var modelData
                visible: modelData.shouldDisplay
                implicitWidth: 28
                implicitHeight: 28
                text: modelData.name
                on: modelData.active
                back: Theme.teal
                onPressed: modelData.activate()
            }
        }
        Item {
            implicitWidth: 8
        }
        Repeater {
            model: SystemTray.items
            Press {
                required property var modelData
                implicitWidth: 34
                icon: modelData.icon
                Accessible.name: modelData.title
                onPressed: modelData.activate()
            }
        }
        Press {
            implicitWidth: 34
            visible: bar.sink !== null
            icon: Quickshell.iconPath(bar.quiet ? "audio-volume-muted" : bar.loud < 34 ? "audio-volume-low" : bar.loud < 67 ? "audio-volume-medium" : "audio-volume-high")
            Accessible.name: "Volume " + bar.loud + " %"
            onPressed: bar.sink.audio.muted = !bar.sink.audio.muted
            onWheeled: s => bar.sink.audio.volume = Math.max(0, Math.min(1, bar.sink.audio.volume + s * 0.05))
        }
        Press {
            visible: UPower.displayDevice?.isLaptopBattery ?? false
            text: Math.round((UPower.displayDevice?.percentage ?? 0) * 100) + " %"
        }
        Column {
            Layout.leftMargin: 8
            Layout.rightMargin: 14
            Label {
                anchors.right: parent.right
                text: Qt.formatTime(clock.date, "h:mm AP")
                font.weight: Font.DemiBold
            }
            Label {
                anchors.right: parent.right
                text: Qt.formatDate(clock.date, "ddd, MMM d")
                font.pixelSize: Theme.small
                color: Theme.mist
            }
        }
    }
}
