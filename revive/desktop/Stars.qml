import QtQuick

// Five stars, filled up to the average, and how many people rated.
Row {
    id: me
    // How many gave 1, 2, 3, 4 and 5 stars.
    property var counts: []
    property int size: 13
    property bool words: true
    readonly property int people: (counts ?? []).reduce((a, b) => a + b, 0)
    readonly property real average: people > 0 ? counts.reduce((a, b, i) => a + b * (i + 1), 0) / people : 0

    spacing: 6
    visible: people > 0
    Accessible.role: Accessible.StaticText
    Accessible.name: average.toFixed(1) + " of 5 stars, " + people + " ratings"
    Item {
        anchors.verticalCenter: parent.verticalCenter
        width: empty.implicitWidth
        height: empty.implicitHeight
        Label {
            id: empty
            text: "★★★★★"
            color: "#4A6A73"
            font.pixelSize: me.size
        }
        Item {
            width: parent.width * me.average / 5
            height: parent.height
            clip: true
            Label {
                text: empty.text
                color: Theme.amber
                font.pixelSize: me.size
            }
        }
    }
    Label {
        visible: me.words
        anchors.verticalCenter: parent.verticalCenter
        text: me.average.toFixed(1) + " (" + me.people.toLocaleString(Qt.locale("en_US"), "f", 0) + ")"
        color: Theme.mist
        font.pixelSize: Theme.small
    }
}
