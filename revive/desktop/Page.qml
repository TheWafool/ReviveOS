import QtQuick

// A page that scrolls, with a title.
Flickable {
    id: me
    property string title
    default property alias content: list.data
    anchors.fill: parent
    contentHeight: list.height + 48
    boundsBehavior: Flickable.StopAtBounds
    clip: true
    Column {
        id: list
        x: 28
        y: 20
        width: Math.min(620, me.width - 56)
        spacing: 12
        Label {
            width: parent.width
            text: me.title
            font.pixelSize: 24
            font.weight: Font.DemiBold
            bottomPadding: 6
        }
    }
}
