import QtQuick

// A titled set of cards that fills the width, with a button that shows the whole list.
Column {
    id: me
    property string title
    property var apps: []
    property var names: new Set()
    property int rows: 2
    property bool more: true
    readonly property int across: Math.max(1, Math.floor((width + 10) / 250))
    signal picked(app: var)
    signal all

    visible: apps.length > 0
    spacing: 8
    Item {
        width: parent.width
        height: 32
        Label {
            anchors.verticalCenter: parent.verticalCenter
            text: me.title
            font.pixelSize: 17
            font.weight: Font.DemiBold
        }
        Press {
            visible: me.more
            anchors.right: parent.right
            implicitHeight: 30
            text: "Show all"
            onPressed: me.all()
        }
    }
    Grid {
        columns: me.across
        spacing: 10
        Repeater {
            model: me.apps.slice(0, me.across * me.rows)
            StoreCard {
                required property var modelData
                app: modelData
                have: me.names.has(modelData.name)
                width: (me.width - (me.across - 1) * 10) / me.across
                onPressed: me.picked(modelData)
            }
        }
    }
}
