import QtQuick

// The round start button. Its glow is part of the picture, so all of it fits in the bar.
Part {
    id: me
    readonly property real ball: Math.min(bar.look?.height ?? 46, 60)

    label: "Start"
    still: true
    width: ball + (words.visible ? words.implicitWidth + 10 : 0)
    onPressed: bar.toggle("start")
    Label {
        id: words
        visible: text !== ""
        x: me.ball + 3
        height: parent.height
        text: me.opts.text ?? ""
        font.weight: Font.DemiBold
    }
    Image {
        anchors.verticalCenter: parent.verticalCenter
        source: "orb.svg"
        width: me.ball
        height: me.ball
        sourceSize: Qt.size(width * 2, height * 2)
    }
    Image {
        anchors.verticalCenter: parent.verticalCenter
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
