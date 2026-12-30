import QtQuick

// What the music service (music.rs) says, for the window and the taskbar. `send` carries a
// line to it.
QtObject {
    id: me
    property var state: null
    property real at: 0
    property var songs: null
    property var found: null
    readonly property var now: state?.now ?? null
    readonly property bool playing: state?.playing ?? false
    readonly property real length: state?.long ?? 0
    signal send(line: string)

    function got(line: string): void {
        const v = JSON.parse(line);
        if (v.state) {
            state = v.state;
            at = v.state.at;
        } else if (v.at !== undefined)
            at = v.at;
        else if (v.songs)
            songs = v.songs;
        else if (v.found)
            found = v;
    }
    function ask(what: string, more: var): void {
        send(JSON.stringify(Object.assign({
            "do": what
        }, more ?? {})) + "\n");
    }
    // 75 is 1:15.
    function clock(s: real): string {
        const t = Math.max(0, Math.floor(s)), h = Math.floor(t / 3600), two = n => String(n).padStart(2, "0");
        return (h ? h + ":" + two(Math.floor(t / 60) % 60) : Math.floor(t / 60)) + ":" + two(t % 60);
    }
}
