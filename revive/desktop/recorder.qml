// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-recorder
import QtQuick
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pipewire

ShellRoot {
    App {
        id: win
        title: "Sound recorder"
        implicitWidth: 560
        implicitHeight: 620
        minimumSize: Qt.size(420, 460)

        readonly property string dir: Quickshell.env("HOME") + "/Recordings"
        property bool paused: false
        property real at: 0
        property string file: ""
        property string problem: ""
        // The last loudness values, for the picture.
        property var waves: []
        // The recording that plays, and since when.
        property string heard: ""
        // Lengths of the recordings, from their size: 48,000 numbers of two bytes each second.
        function seconds(size: real): real {
            return Math.max(0, size - 44) / 96000;
        }
        function clock(s: real): string {
            const t = Math.floor(s), two = n => String(n).padStart(2, "0");
            return (t >= 3600 ? Math.floor(t / 3600) + ":" : "") + two(Math.floor(t / 60) % 60) + ":" + two(t % 60);
        }
        function begin(): void {
            stopHearing();
            const name = "Recording " + Qt.formatDateTime(new Date(), "yyyy-MM-dd hh.mm.ss");
            file = dir + "/" + name + ".wav";
            waves = [];
            at = 0;
            paused = false;
            problem = "";
            taking.running = true;
        }
        function end(): void {
            // Closing its input ends the recording properly.
            taking.stdinEnabled = false;
        }
        function hear(path: string): void {
            const again = heard === path;
            stopHearing();
            if (again)
                return;
            heard = path;
            player.command = ["pw-play", path];
            player.running = true;
        }
        function stopHearing(): void {
            heard = "";
            player.running = false;
        }
        onVisibleChanged: if (!visible && taking.running)
            end()

        PwObjectTracker {
            objects: [Pipewire.defaultAudioSource]
        }
        Process {
            id: taking
            command: ["revive", "record-host", win.file]
            stdinEnabled: true
            stdout: SplitParser {
                onRead: t => {
                    const v = JSON.parse(t);
                    win.at = v.at;
                    if (!win.paused)
                        win.waves = [...win.waves, v.level].slice(-160);
                }
            }
            stderr: StdioCollector {
                onStreamFinished: if (text.trim())
                    win.problem = text.trim().replace(/^xx /, "").split("\n")[0]
            }
            onExited: {
                stdinEnabled = true;
                win.waves = [];
                // The list still has the length from the start.
                files.folder = "";
                files.folder = "file://" + win.dir;
            }
        }
        Process {
            id: player
            onExited: win.heard = ""
        }
        // A folder that does not exist yet would never be looked at again.
        Process {
            running: true
            command: ["mkdir", "-p", win.dir]
            onExited: files.folder = "file://" + win.dir
        }
        FolderListModel {
            id: files
            nameFilters: ["*.wav"]
            showDirs: false
            sortField: FolderListModel.Time
        }
        Question {
            id: ask
            onShut: button.forceActiveFocus()
        }
        Shortcut {
            sequence: "Ctrl+R"
            onActivated: taking.running ? win.end() : win.begin()
        }

        // ---- The machine ----
        Rectangle {
            id: machine
            width: parent.width
            height: 232
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: "#2A6E7C"
                }
                GradientStop {
                    position: 0.45
                    color: "#174B57"
                }
                GradientStop {
                    position: 1
                    color: "#0D323C"
                }
            }
            Rectangle {
                id: screen
                x: 16
                y: 16
                width: parent.width - 32
                height: 112
                radius: 6
                color: "#0A1A1F"
                border.color: "#021217"
                clip: true
                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 2
                    Repeater {
                        model: win.waves.slice(-Math.floor((screen.width - 24) / 5))
                        Rectangle {
                            required property real modelData
                            anchors.verticalCenter: parent?.verticalCenter
                            width: 3
                            height: Math.max(3, modelData * 92)
                            color: modelData > 0.97 ? Theme.red : Theme.main
                        }
                    }
                }
                Label {
                    anchors.centerIn: parent
                    width: parent.width - 30
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    visible: text !== ""
                    text: win.problem || (taking.running ? "" : Pipewire.defaultAudioSource ? "Ready: " + (Pipewire.defaultAudioSource.description || "microphone") : "No microphone found")
                    color: win.problem ? Theme.red : Theme.mist
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: 5
                    color: "transparent"
                    border.color: "#30FFFFFF"
                }
            }
            Label {
                x: 20
                y: 142
                width: 150
                height: 76
                text: win.clock(win.at)
                font.pixelSize: 30
                font.weight: Font.DemiBold
                opacity: taking.running ? 1 : 0.55
            }
            Item {
                id: button
                readonly property bool can: taking.running || Pipewire.defaultAudioSource !== null
                anchors.horizontalCenter: parent.horizontalCenter
                y: 142
                width: 76
                height: 76
                opacity: can ? 1 : 0.45
                activeFocusOnTab: true
                focus: true
                Accessible.role: Accessible.Button
                Accessible.name: taking.running ? "Finish the recording" : "Record"
                function push(): void {
                    if (taking.running)
                        win.end();
                    else if (can)
                        win.begin();
                }
                Keys.onReturnPressed: push()
                Keys.onSpacePressed: push()
                Image {
                    anchors.fill: parent
                    source: "small/" + (taking.running ? "stop" : "record") + (press.containsMouse || button.activeFocus ? "-lit" : "") + ".svg"
                    sourceSize: Qt.size(76, 76)
                }
                MouseArea {
                    id: press
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: button.push()
                }
            }
            Press {
                visible: taking.running
                anchors.left: button.right
                anchors.leftMargin: 18
                anchors.verticalCenter: button.verticalCenter
                text: win.paused ? "Go on" : "Pause"
                glass: true
                onPressed: {
                    win.paused = !win.paused;
                    taking.write(win.paused ? "pause\n" : "go\n");
                }
            }
        }

        // ---- What was recorded ----
        Rectangle {
            anchors.fill: parent
            anchors.topMargin: machine.height
            color: Theme.paper
            ListView {
                anchors.fill: parent
                anchors.margins: 12
                spacing: 4
                clip: true
                model: files
                boundsBehavior: Flickable.StopAtBounds
                delegate: Line {
                    id: line
                    required property string fileName
                    required property string filePath
                    required property real fileSize
                    required property date fileModified
                    readonly property bool now: taking.running && win.file === filePath
                    visible: !now
                    height: now ? 0 : 56
                    icon: win.heard === filePath ? "media-playback-stop" : "media-playback-start"
                    name: fileName.replace(/\.wav$/, "")
                    about: win.clock(win.seconds(fileSize)) + "  ·  " + Qt.formatDateTime(fileModified, "MMM d, h:mm AP")
                    on: win.heard === filePath
                    onPressed: win.hear(filePath)
                    Round {
                        name: "edit-rename"
                        label: "Rename"
                        onPressed: ask.show("Rename", "", line.name, "Rename", to => {
                            to = to.replace(/\//g, "-").trim();
                            if (to && to !== line.name)
                                Quickshell.execDetached(["mv", "-n", line.filePath, win.dir + "/" + to + ".wav"]);
                        })
                    }
                    Round {
                        name: "edit-delete"
                        label: "Move to the trash"
                        onPressed: {
                            if (win.heard === line.filePath)
                                win.stopHearing();
                            Quickshell.execDetached(["revive", "files", "trash", line.filePath]);
                        }
                    }
                }
            }
            Label {
                anchors.centerIn: parent
                visible: files.count === 0
                text: "Your recordings appear here"
                color: Theme.mist
                font.pixelSize: 16
            }
        }
    }
}
