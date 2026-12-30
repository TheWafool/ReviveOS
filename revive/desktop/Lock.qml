import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pam
import Quickshell.Wayland

// The lock screen, and locking by itself after a while.
Scope {
    id: me

    property bool locked: false
    property string note
    property bool busy: false
    signal again

    function lock(): void {
        note = "";
        locked = true;
    }
    function check(password: string): void {
        if (busy || password === "")
            return;
        busy = true;
        pam.secret = password;
        if (!pam.start())
            fail("The password could not be checked.");
    }
    function fail(text: string): void {
        busy = false;
        note = text;
        again();
    }

    IpcHandler {
        target: "lock"
        function lock(): void {
            me.lock();
        }
    }
    PamContext {
        id: pam
        property string secret
        config: "revive-lock"
        onPamMessage: if (responseRequired)
            respond(secret)
        onCompleted: result => {
            secret = "";
            if (result === PamResult.Success) {
                me.busy = false;
                me.locked = false;
            } else {
                me.fail("Wrong password.");
            }
        }
        onError: {
            secret = "";
            me.fail("The password could not be checked.");
        }
    }
    IdleMonitor {
        enabled: Settings.opt.lockAfter > 0
        timeout: Settings.opt.lockAfter * 60
        onIsIdleChanged: if (isIdle)
            me.lock()
    }
    IdleMonitor {
        enabled: Settings.opt.screenAfter > 0
        timeout: Settings.opt.screenAfter * 60
        onIsIdleChanged: Quickshell.execDetached(["wlopm", isIdle ? "--off" : "--on", "*"])
    }
    WlSessionLock {
        locked: me.locked
        WlSessionLockSurface {
            id: surface
            color: Theme.base
            Backdrop {
                anchors.fill: parent
                PersonCard {
                    id: card
                    anchors.fill: parent
                    people: [
                        {
                            name: Quickshell.env("USER"),
                            full: Quickshell.env("USER")
                        }
                    ]
                    busy: me.busy
                    note: me.note
                    onEnter: password => me.check(password)
                    onTyped: me.note = ""
                    Connections {
                        target: me
                        function onAgain(): void {
                            card.wrong();
                        }
                    }
                }
            }
        }
    }
}
