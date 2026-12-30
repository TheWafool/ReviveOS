pragma Singleton
import QtQuick
import Quickshell

// Colors, fonts and sizes from design-system/MASTER.md.
Singleton {
    // Surfaces are a neutral dark tone; the wallpaper shines through and colors them.
    readonly property color base: "#0B1316"
    readonly property color panel: "#161E22"
    readonly property color raised: "#12FFFFFF"
    readonly property color hover: "#22FFFFFF"
    readonly property color edge: "#1CFFFFFF"
    readonly property color sunken: "#38000000"
    readonly property color ink: "#04181C"

    readonly property color white: "#F2F6F7"
    readonly property color mist: "#A9B5BA"
    // Only for what is on, open or in use.
    readonly property color main: "#2BBFD3"
    readonly property color deep: "#15889C"
    readonly property color light: "#8BEAF4"
    readonly property color pulse: "#2496A8"
    readonly property color amber: "#F2B66D"
    readonly property color red: "#F27C74"
    readonly property color green: "#74D39A"

    readonly property string font: "Figtree"
    readonly property string mono: "Atkinson Hyperlegible Mono"
    readonly property int text: 14
    readonly property int small: 12
    readonly property int title: 19

    readonly property int gap: 8
    readonly property int round: 14
    readonly property int control: 8
    readonly property int quick: 110
}
