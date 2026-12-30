pragma Singleton
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Mpris
import Quickshell.Wayland

// What plays right now: our own player (music.rs), or another program such as a browser.
Singleton {
    id: me
    readonly property var other: [...Mpris.players.values].find(p => p.isPlaying) ?? Mpris.players.values[0] ?? null
    // Ours counts, unless only another one makes sound.
    readonly property bool ours: tunes.now !== null && (tunes.playing || !other?.isPlaying)
    readonly property bool there: ours || other !== null
    readonly property bool on: ours ? tunes.playing : other?.isPlaying ?? false
    readonly property string title: (ours ? tunes.now.title : other?.trackTitle) || "Nothing is playing"
    readonly property string artist: (ours ? tunes.now.artist : other?.trackArtist) ?? ""

    function press(what: string): void {
        if (ours)
            tunes.ask(what);
        else if (!other)
            // Goes on where the music stopped last time.
            Quickshell.execDetached(["revive", "music", what]);
        else if (what === "toggle")
            other.togglePlaying();
        else if (what === "next")
            other.next();
        else if (what === "back")
            other.previous();
        else
            other.stop();
    }
    // Opens the player's window, or brings it to the front.
    function show(): void {
        const w = ToplevelManager.toplevels.values.find(w => w.appId === "revive-music");
        if (w)
            w.activate();
        else if (ours)
            Quickshell.execDetached(["revive", "desk", "open", "revive-music", "revive", "app", "music"]);
        else
            other?.raise();
    }
    // The service says when it starts, so nothing here has to keep asking.
    function join(): void {
        link.connected = false;
        link.connected = true;
    }

    Tunes {
        id: tunes
        onSend: line => {
            link.write(line);
            link.flush();
        }
    }
    Socket {
        id: link
        path: Quickshell.env("XDG_RUNTIME_DIR") + "/revive-music"
        connected: true
        parser: SplitParser {
            onRead: t => tunes.got(t)
        }
        onConnectionStateChanged: if (!connected)
            tunes.state = null
    }
}
