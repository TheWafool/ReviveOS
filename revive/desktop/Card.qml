import QtQuick

// One playing card. Without `card` it shows its back.
Image {
    property var card: null
    property int wide: 80
    width: wide
    height: Math.round(wide * 1.4)
    source: card ? "games/cards/" + card.s + card.r + ".svg" : "games/cards/back.svg"
    sourceSize: Qt.size(width, height)
}
