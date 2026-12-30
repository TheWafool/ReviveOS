import QtQuick
import Quickshell

// A line icon from the system's icon set.
Image {
    property string name
    property int size: 20

    source: name ? Quickshell.iconPath(name) : ""
    sourceSize: Qt.size(size, size)
    width: size
    height: size
}
