import QtQuick

// The cover of an album. Without one: a record in a sleeve whose color comes from the name.
Rectangle {
    id: me
    property string cover
    property string name
    property bool radio: false
    property int size: 60

    width: size
    height: size
    color: {
        let h = 7;
        for (const c of name)
            h = (h * 33 ^ c.charCodeAt(0)) >>> 0;
        return ["#1C7787", "#8A4B62", "#7A6530", "#3E7A55", "#5B5A94", "#96583A"][((h ^ h >>> 7 ^ h >>> 15) >>> 0) % 6];
    }
    border.color: "#021217"
    Image {
        visible: !picture.visible
        anchors.centerIn: parent
        source: me.radio ? "music/tower.svg" : "music/record.svg"
        sourceSize: Qt.size(me.size * 0.84, me.size * 0.84)
    }
    Image {
        id: picture
        visible: status === Image.Ready
        anchors.fill: parent
        anchors.margins: 1
        source: me.cover ? "file://" + me.cover.split("/").map(encodeURIComponent).join("/") : ""
        sourceSize: Qt.size(me.size, me.size)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
    }
    // The light that lies on every pane here.
    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        color: "transparent"
        border.color: "#50FFFFFF"
    }
}
