pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower

// What the taskbar and the quick settings both show.
Singleton {
    id: me

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property real volume: sink?.audio?.volume ?? 0
    readonly property bool muted: !sink?.audio || sink.audio.muted || volume === 0
    readonly property string volumeIcon: muted ? "audio-volume-muted" : volume < 0.34 ? "audio-volume-low" : volume < 0.67 ? "audio-volume-medium" : "audio-volume-high"

    readonly property var devices: [...Networking.devices.values]
    readonly property var wifi: devices.find(d => d.type === DeviceType.Wifi) ?? null
    readonly property var wire: devices.find(d => d.type === DeviceType.Wired && d.connected) ?? null
    readonly property var wifiNet: wifi ? [...wifi.networks.values].find(n => n.connected) ?? null : null
    readonly property string netName: wire ? "Cable" : wifiNet ? wifiNet.name : wifi && !Networking.wifiEnabled ? "Off" : "Not connected"
    readonly property string netIcon: wire ? "network-wired" : wifiNet ? "network-wireless-" + [25, 50, 75, 100][Math.min(3, Math.floor(wifiNet.signalStrength * 4))] : "network-disconnect"

    readonly property var blue: Bluetooth.defaultAdapter
    readonly property var blueOn: [...(blue?.devices.values ?? [])].filter(d => d.connected)

    readonly property var battery: UPower.displayDevice?.isLaptopBattery ? UPower.displayDevice : null

    function setVolume(v: real): void {
        if (!sink?.audio)
            return;
        sink.audio.muted = false;
        sink.audio.volume = Math.max(0, Math.min(1, v));
    }

    // Opens folders, if a file manager is installed.
    readonly property bool files: [...DesktopEntries.applications.values].some(a => a.categories.includes("FileManager"))
    readonly property var apps: [...DesktopEntries.applications.values].filter(a => !a.noDisplay && !["footclient", "foot-server"].includes(a.id)).sort((a, b) => title(a).localeCompare(title(b)))

    // Some programs have names that say nothing.
    function title(app: var): string {
        return ({
                foot: "Terminal",
                btop: "Monitor"
            })[app.id] ?? app.name;
    }
    function open(app: var): void {
        Settings.count(app.id);
        const words = app.runInTerminal ? ["foot", ...app.command] : app.command;
        Quickshell.execDetached({
            command: ["revive", "desk", "open", app.runInTerminal ? "foot" : app.startupClass || app.id, ...words],
            workingDirectory: app.workingDirectory || Quickshell.env("HOME")
        });
    }

    PwObjectTracker {
        objects: [me.sink]
    }
}
