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
            color: Theme.teal

            Item {
                id: page

                visible: win.first
                anchors.fill: parent
                anchors.margins: Math.round(parent.height * 0.08)

                Image {
                    anchors.right: parent.right
                    source: "logo.svg"
                    height: Math.round(page.height * 0.17)
                    width: height * 116 / 44
                    sourceSize: Qt.size(width, height)
                }
                Column {
                    Label {
                        text: Qt.formatTime(clock.date, "h:mm AP")
                        font.pixelSize: Math.round(page.height * 0.2)
                        font.weight: Font.DemiBold
                        lineHeight: 0.9
                    }
                    Label {
                        text: Qt.formatDate(clock.date, "dddd, MMMM d")
                        font.pixelSize: Math.round(page.height * 0.036)
                        color: Theme.mist
                    }
                }
                Column {
                    anchors.bottom: parent.bottom
                    spacing: 16
                    width: 420

                    Row {
                        spacing: 8
                        Repeater {
                            model: root.people
                            Press {
                                required property var modelData
                                required property int index
                                text: modelData.full
                                on: index === root.chosen
                                back: Theme.well
                                onPressed: {
                                    root.chosen = index;
                                    root.note = "";
                                    field.forceActiveFocus();
                                }
                            }
                        }
                    }
                    Rectangle {
                        width: parent.width
                        height: 48
                        radius: Theme.control
                        color: Theme.ink

                        TextInput {
                            id: field
                            anchors.fill: parent
                            anchors.leftMargin: 16
                            anchors.rightMargin: 100
                            verticalAlignment: TextInput.AlignVCenter
                            echoMode: TextInput.Password
                            passwordCharacter: "•"
                            enabled: !root.busy
                            focus: true
                            clip: true
                            color: Theme.white
                            selectionColor: Theme.main
                            font.family: Theme.font
                            font.pixelSize: 18
                            Accessible.name: "Password"
                            onAccepted: root.enter(text)
                            onTextEdited: root.note = ""
                            Component.onCompleted: forceActiveFocus()

                            Label {
                                anchors.fill: parent
                                visible: field.text === ""
                                text: "Password"
                                color: Theme.mist
                                font.pixelSize: 18
                            }
                            Connections {
                                target: root
                                function onAgain(): void {
                                    field.text = "";
                                    field.forceActiveFocus();
                                }
                            }
                        }
                        Press {
                            anchors.right: parent.right
                            anchors.margins: 6
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.busy ? "Wait" : "Log in"
                            on: true
                            onPressed: root.enter(field.text)
                        }
                    }
                    Label {
                        text: root.note || " "
                        color: Theme.amber
                    }
                }
                Row {
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    spacing: 8
                    Press {
                        text: "Restart"
                        onPressed: Quickshell.execDetached(["systemctl", "reboot"])
                    }
                    Press {
                        text: "Shut down"
                        onPressed: Quickshell.execDetached(["systemctl", "poweroff"])
                    }
                }
            }
        }
    }
}
