pragma Singleton
import QtQuick
import Quickshell

// Colors, fonts and sizes from design-system/MASTER.md.
Singleton {
    readonly property color teal: "#093A42"
    readonly property color ink: "#06181D"
    readonly property color well: "#0F424B"
    readonly property color pulse: "#24849A"
    readonly property color main: "#1CB0C4"
    readonly property color light: "#78ECF6"
    readonly property color white: "#F0F6F8"
    readonly property color mist: "#A0BCC0"
    readonly property color amber: "#F0C850"
    readonly property color red: "#F07070"
    readonly property color green: "#6ED682"

    readonly property string font: "Atkinson Hyperlegible Next"
    readonly property string mono: "Atkinson Hyperlegible Mono"
    readonly property int text: 15
    readonly property int small: 13
    readonly property int title: 20

    // Surfaces on top of the wallpaper, darkest at the back.
    readonly property color panel: "#0A242A"
    readonly property color raised: "#123A43"
    readonly property color hover: "#1A4B56"
    readonly property color edge: "#1D4E58"

    readonly property int gap: 8
    readonly property int round: 16
    readonly property int control: 10
}
