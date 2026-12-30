import QtQuick

// The round start button is larger than the bar and stands out of it.
Part {
    id: me
    readonly property real ball: Math.min(bar.look?.height ?? 48, 60) * 1.2

    label: "Start"
    still: true
    width: ball - 6 + (words.visible ? words.implicitWidth + 10 : 0)
    onPressed: bar.toggle("start")
    Label {
        id: words
        visible: text !== ""
        x: me.ball
        height: parent.height
        text: me.opts.text ?? ""
        font.weight: Font.DemiBold
    }
    Image {
        x: -3
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: -2
        source: "orb.svg"
        width: me.ball
        height: me.ball
        sourceSize: Qt.size(width * 2, height * 2)
    }
    Image {
        x: -3
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: -2
        source: "orb-hover.svg"
        width: me.ball
        height: me.ball
        sourceSize: Qt.size(width * 2, height * 2)
        opacity: me.hovered || me.bar.panel === "start" ? 1 : 0
        Behavior on opacity {
            NumberAnimation {
                duration: 180
            }
        }
    }
}
