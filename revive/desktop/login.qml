import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Greetd
import Quickshell.Wayland

// The login screen. greetd checks the password; this only asks for it.
ShellRoot {
    id: root

    property var people: []
    property int chosen: 0
    property string note
    property bool busy: false
    property string secret
    readonly property var person: people[chosen] ?? null

    signal again

    function enter(password: string): void {
        if (busy || !person)
            return;
        secret = password;
        note = "";
        busy = true;
        Greetd.createSession(person.name);
    }
    function failed(why: string): void {
        busy = false;
        secret = "";
        note = why;
        again();
    }

    FileView {
        path: "/etc/passwd"
        onLoaded: root.people = text().split("\n").map(l => l.split(":")).filter(f => f.length > 6 && f[2] >= 1000 && f[2] < 60000 && !f[6].endsWith("nologin")).map(f => ({
                    name: f[0],
                    full: f[4].split(",")[0] || f[0]
                }))
    }
    FileView {
        id: last
        path: "/var/lib/greeter/last"
        printErrors: false
        onLoaded: {
            const at = root.people.findIndex(p => p.name === text().trim());
            if (at >= 0)
                root.chosen = at;
        }
    }
    Connections {
        target: Greetd
        function onAuthMessage(message, error, responseRequired, echoResponse): void {
            if (responseRequired) {
                Greetd.respond(root.secret);
                root.secret = "";
            } else if (error) {
                root.note = message;
            }
        }
        function onAuthFailure(message): void {
            root.failed("Wrong password.");
        }
        function onError(error): void {
            // After a wrong password there is nothing left to cancel, which is an error too.
            if (!root.busy)
                return;
            root.failed("Login did not work: " + error);
        }
        function onReadyToLaunch(): void {
            last.setText(root.person.name + "\n");
            Greetd.launch(["/run/current-system/bin/revive", "session"]);
        }
    }
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: win

            required property var modelData
            readonly property bool first: modelData === Quickshell.screens[0]

            screen: modelData
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: first ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            color: Theme.base

            Image {
                anchors.fill: parent
                source: "wallpaper.jpg"
                fillMode: Image.PreserveAspectCrop
            }
            // Darker towards the edges, so the text is easy to read.
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: "#70060C0E"
                    }
                    GradientStop {
                        position: 0.45
                        color: "#20060C0E"
                    }
                    GradientStop {
                        position: 1
                        color: "#B0060C0E"
                    }
                }
            }

            Item {
                id: page

                visible: win.first
                anchors.fill: parent
                opacity: 0
                Component.onCompleted: opacity = 1
                Behavior on opacity {
                    NumberAnimation {
                        duration: 350
                    }
                }

                Column {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: Math.round(parent.height * 0.11)
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: Qt.formatDate(clock.date, "dddd, MMMM d")
                        font.pixelSize: Math.round(page.height * 0.028)
                        font.weight: Font.Medium
                        opacity: 0.85
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: Qt.formatTime(clock.date, "h:mm AP").replace(/ .*/, "")
                        font.pixelSize: Math.round(page.height * 0.155)
                        font.weight: Font.DemiBold
                        font.letterSpacing: -2
                        lineHeight: 0.95
                    }
                }
                Column {
                    id: who
                    property real shake: 0
                    x: (parent.width - width) / 2 + shake
                    y: Math.round(parent.height * 0.58)
                    width: 320
                    spacing: 14

                    SequentialAnimation {
                        id: no
                        loops: 2
                        NumberAnimation {
                            target: who
                            property: "shake"
                            to: 10
                            duration: 55
                        }
                        NumberAnimation {
                            target: who
                            property: "shake"
                            to: -10
                            duration: 90
                        }
                        NumberAnimation {
                            target: who
                            property: "shake"
                            to: 0
                            duration: 55
                        }
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 28
                        Repeater {
                            model: root.people
                            Column {
                                id: face
                                required property var modelData
                                required property int index
                                readonly property bool on: index === root.chosen
                                spacing: 10
                                opacity: on ? 1 : 0.5
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: 84
                                    height: 84
                                    radius: 42
                                    gradient: Glow {}
                                    border.width: 2
                                    border.color: "#60FFFFFF"
                                    Label {
                                        anchors.centerIn: parent
                                        text: face.modelData.full.charAt(0).toUpperCase()
                                        font.pixelSize: 36
                                        font.weight: Font.DemiBold
                                        color: Theme.ink
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: {
                                            root.chosen = face.index;
                                            root.note = "";
                                            field.forceActiveFocus();
                                        }
                                    }
                                }
                                Label {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    text: face.modelData.full
                                    font.pixelSize: 20
                                    font.weight: Font.DemiBold
                                }
                            }
                        }
                    }
                    Item {
                        width: parent.width
                        height: 46
                        Glass {
                            anchors.fill: parent
                            radius: 23
                            cover: 0.45
                            area: Qt.size(page.width, page.height)
                            origin: Qt.point(who.x, who.y + parent.y)
                        }
                        TextInput {
                            id: field
                            anchors.fill: parent
                            anchors.leftMargin: 20
                            anchors.rightMargin: 52
                            verticalAlignment: TextInput.AlignVCenter
                            echoMode: TextInput.Password
                            passwordCharacter: "•"
                            enabled: !root.busy
                            focus: true
                            clip: true
                            color: Theme.white
                            selectionColor: Theme.main
                            font.family: Theme.font
                            font.pixelSize: 16
                            Accessible.name: "Password"
                            onAccepted: root.enter(text)
                            onTextEdited: root.note = ""
                            Component.onCompleted: forceActiveFocus()

                            Label {
                                anchors.fill: parent
                                visible: field.text === ""
                                text: root.busy ? "One moment" : "Password"
                                color: "#C8D2D5"
                                font.pixelSize: 16
                            }
                            Connections {
                                target: root
                                function onAgain(): void {
                                    field.text = "";
                                    field.forceActiveFocus();
                                    no.restart();
                                }
                            }
                        }
                        Rectangle {
                            anchors.right: parent.right
                            anchors.rightMargin: 5
                            anchors.verticalCenter: parent.verticalCenter
                            width: 36
                            height: 36
                            radius: 18
                            opacity: field.text === "" ? 0.35 : 1
                            gradient: Glow {}
                            Accessible.role: Accessible.Button
                            Accessible.name: "Log in"
                            Text {
                                anchors.centerIn: parent
                                text: "→"
                                font.family: Theme.font
                                font.pixelSize: 20
                                font.weight: Font.Bold
                                color: Theme.ink
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.enter(field.text)
                            }
                        }
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.note || " "
                        color: Theme.amber
                        font.weight: Font.Medium
                    }
                }
                Image {
                    x: 28
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 26
                    source: "start.svg"
                    height: 30
                    width: 27
                    sourceSize: Qt.size(54, 60)
                }
                Row {
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 22
                    spacing: 6
                    Round {
                        name: "system-reboot"
                        label: "Restart"
                        onPressed: Quickshell.execDetached(["systemctl", "reboot"])
                    }
                    Round {
                        name: "system-shutdown"
                        label: "Shut down"
                        onPressed: Quickshell.execDetached(["systemctl", "poweroff"])
                    }
                }
            }
        }
    }
}
