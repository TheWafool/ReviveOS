import QtQuick

Part {
    label: "Start"
    width: height + 8 + (words.visible ? words.implicitWidth + 8 : 0)
    open: bar.panel === "start"
    onPressed: bar.toggle("start")
    Label {
        id: words
        visible: text !== ""
        x: parent.height + 4
        height: parent.height
        text: parent.opts.text
        font.weight: Font.DemiBold
    }
    Image {
        x: (parent.height + 8 - width) / 2
        anchors.verticalCenter: parent.verticalCenter
        source: "start.svg"
        height: parent.height * 0.68
        width: height * 40 / 44
        sourceSize: Qt.size(width * 2, height * 2)
    }
}
