pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Services.Notifications

// Messages from apps: `popups` are on the screen now, `all` waits in the calendar panel.
Singleton {
    id: me

    readonly property var all: [...server.trackedNotifications.values].reverse()
    property var popups: []

    function hide(n: var): void {
        popups = popups.filter(p => p !== n);
        if (n?.transient)
            n.dismiss();
    }
    function clear(): void {
        popups = [];
        all.forEach(n => n.dismiss());
    }
    // The app decides what a click does. Without an answer from it, its window comes up.
    function open(n: var): void {
        const main = n.actions.find(a => a.identifier === "default");
        if (main)
            main.invoke();
        else
            n.dismiss();
        hide(n);
    }

    NotificationServer {
        id: server
        keepOnReload: true
        bodySupported: true
        actionsSupported: true
        imageSupported: true
        persistenceSupported: true
        onNotification: n => {
            n.tracked = true;
            n.closed.connect(() => me.popups = me.popups.filter(p => p !== n));
            if (!Settings.opt.quiet || n.urgency === NotificationUrgency.Critical)
                me.popups = [...me.popups.filter(p => p !== n), n].slice(-4);
            me.all.slice(50).forEach(old => old.dismiss());
        }
    }
}
