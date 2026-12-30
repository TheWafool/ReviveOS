// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
// Apps started from here do not inherit this.
//@ pragma Env QT_QUICK_BACKEND=software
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
            // Known as a desktop from the start: password windows go to the first one of these.
            Greetd.launch(["/run/current-system/bin/revive", "session"], ["XDG_SESSION_TYPE=wayland", "XDG_CURRENT_DESKTOP=Revive"]);
        }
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

            Backdrop {
                anchors.fill: parent
                visible: win.first
                corner: [
                    Press {
                        text: "Restart"
                        icon: Quickshell.iconPath("system-reboot")
                        glass: true
                        onPressed: Quickshell.execDetached(["systemctl", "reboot"])
                    },
                    Press {
                        text: "Shut down"
                        icon: Quickshell.iconPath("system-shutdown")
                        glass: true
                        onPressed: Quickshell.execDetached(["systemctl", "poweroff"])
                    }
                ]
                PersonCard {
                    id: card
                    anchors.fill: parent
                    people: root.people
                    chosen: root.chosen
                    busy: root.busy
                    note: root.note
                    onChosenChanged: root.chosen = chosen
                    onEnter: password => root.enter(password)
                    onTyped: root.note = ""
                    Connections {
                        target: root
                        function onAgain(): void {
                            card.wrong();
                        }
                    }
                }
            }
        }
    }
}
