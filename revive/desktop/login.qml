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
                source: "wallpaper-soft.jpg"
                fillMode: Image.PreserveAspectCrop
            }
            // The desktop's picture, calmer.
            Rectangle {
                anchors.fill: parent
                color: "#18021A20"
            }
            Item {
                id: page

                visible: win.first
                anchors.fill: parent

                Column {
                    id: who
                    property real shake: 0
                    x: (parent.width - width) / 2 + shake
                    y: Math.round((parent.height - height) * 0.46)
                    width: 300
                    spacing: 12

                    SequentialAnimation {
                        id: no
                        loops: 2
                        NumberAnimation {
                            target: who
                            property: "shake"
                            to: 9
                            duration: 55
                        }
                        NumberAnimation {
                            target: who
                            property: "shake"
                            to: -9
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
                        spacing: 24
                        Repeater {
                            model: root.people
                            Item {
                                id: face
                                required property var modelData
                                required property int index
                                readonly property bool on: index === root.chosen
                                width: on ? 156 : 96
                                height: 156
                                Glass {
                                    anchors.centerIn: parent
                                    width: parent.width
                                    height: width
                                    radius: 10
                                    cover: 0.15
                                    shine: height * 0.5
                                    area: Qt.size(page.width, page.height)
                                    origin: Qt.point(who.x, who.y)
                                    Image {
                                        anchors.fill: parent
                                        anchors.margins: face.on ? 13 : 9
                                        source: "face.svg"
                                        sourceSize: Qt.size(260, 260)
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.margins: face.on ? 12 : 8
                                        radius: 3
                                        color: "transparent"
                                        border.color: "#C0021217"
                                    }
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
                        }
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.person?.full ?? ""
                        font.pixelSize: 26
                        style: Text.Raised
                        styleColor: "#A0021217"
                    }
                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 10
                        Rectangle {
                            width: 230
                            height: 34
                            radius: 4
                            color: "#F4FBFC"
                            border.width: field.activeFocus ? 2 : 1
                            border.color: field.activeFocus ? "#5ADDEA" : "#021217"
                            TextInput {
                                id: field
                                anchors.fill: parent
                                anchors.leftMargin: 10
                                anchors.rightMargin: 10
                                verticalAlignment: TextInput.AlignVCenter
                                echoMode: TextInput.Password
                                passwordCharacter: "●"
                                enabled: !root.busy
                                focus: true
                                clip: true
                                color: "#10262C"
                                selectionColor: Theme.main
                                font.family: Theme.font
                                font.pixelSize: 15
                                Accessible.name: "Password"
                                onAccepted: root.enter(text)
                                onTextEdited: root.note = ""
                                Component.onCompleted: forceActiveFocus()

                                Label {
                                    anchors.fill: parent
                                    visible: field.text === ""
                                    text: root.busy ? "One moment..." : "Password"
                                    color: "#55707A"
                                    font.pixelSize: 15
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
                        }
                        Press {
                            implicitWidth: 40
                            implicitHeight: 34
                            icon: Quickshell.iconPath("go-next")
                            on: true
                            Accessible.name: "Log in"
                            onPressed: root.enter(field.text)
                        }
                    }
                    Label {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.note || " "
                        font.weight: Font.Medium
                        style: Text.Raised
                        styleColor: "#A0021217"
                    }
                }
                Column {
                    x: 32
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 26
                    Label {
                        text: Qt.formatTime(clock.date, "h:mm AP")
                        font.pixelSize: 26
                    }
                    Label {
                        text: Qt.formatDate(clock.date, "dddd, MMMM d")
                        color: Theme.mist
                    }
                }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 28
                    spacing: 10
                    Image {
                        source: "orb.svg"
                        width: 36
                        height: 36
                        sourceSize: Qt.size(72, 72)
                    }
                    Label {
                        height: 36
                        text: "ReviveOS"
                        font.pixelSize: 22
                        font.weight: Font.Medium
                    }
                }
                Row {
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.rightMargin: 32
                    anchors.bottomMargin: 28
                    spacing: 8
                    Press {
                        text: "Restart"
                        icon: Quickshell.iconPath("system-reboot")
                        glass: true
                        onPressed: Quickshell.execDetached(["systemctl", "reboot"])
                    }
                    Press {
                        text: "Shut down"
                        icon: Quickshell.iconPath("system-shutdown")
                        glass: true
                        onPressed: Quickshell.execDetached(["systemctl", "poweroff"])
                    }
                }
            }
        }
    }
}
