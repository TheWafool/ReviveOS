import QtQuick

Part {
    label: "Start"
    width: height + 8
    open: bar.panel === "start"
    onPressed: bar.toggle("start")
    Image {
        anchors.centerIn: parent
        source: "start.svg"
        height: parent.height * 0.68
        width: height * 40 / 44
        sourceSize: Qt.size(width * 2, height * 2)
    }
}
