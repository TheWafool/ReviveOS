import QtQuick
import Quickshell

// An app's icon: from this PC if it is there, otherwise from the internet, otherwise a plain one.
Item {
    id: me
    property var app
    property int size: 48
    readonly property string own: [app?.id, app?.name].find(i => i && Quickshell.hasThemeIcon(i)) ?? ""
    width: size
    height: size
    Symbol {
        visible: net.status !== Image.Ready
        anchors.centerIn: parent
        size: me.size
        name: me.own || "application-x-executable"
        opacity: me.own ? 1 : 0.5
    }
    Image {
        id: net
        anchors.fill: parent
        asynchronous: true
        source: me.own ? "" : me.app?.icon ?? ""
        sourceSize: Qt.size(128, 128)
        mipmap: true
        fillMode: Image.PreserveAspectFit
    }
}
