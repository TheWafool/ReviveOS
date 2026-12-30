import QtQuick
import Quickshell

// A window of one of our own apps: a list of pages on the left, the page on the right.
FloatingWindow {
    id: me

    // [[key, name, icon], ...]
    property var pages: []
    property string page: pages[0]?.[0] ?? ""
    // Room below the list for a bar as wide as the window.
    property int foot: 0
    default property alias content: inside.data

    implicitWidth: 900
    implicitHeight: 620
    minimumSize: Qt.size(640, 420)
    color: "#12242B"
    onVisibleChanged: if (!visible)
        Qt.quit()

    Rectangle {
        id: side
        width: me.pages.length > 0 ? 208 : 0
        height: parent.height - me.foot
        visible: width > 0
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop {
                position: 0
                color: "#17525F"
            }
            GradientStop {
                position: 1
                color: "#103B46"
            }
        }
        Column {
            x: 8
            y: 12
            width: parent.width - 16
            spacing: 2
            Repeater {
                model: me.pages
                Rectangle {
                    id: line
                    required property var modelData
                    readonly property bool on: me.page === modelData[0]
                    width: parent.width
                    height: 40
                    radius: 4
                    color: mouse.containsMouse && !on ? "#24FFFFFF" : "transparent"
                    gradient: on ? lit : null
                    border.width: on || activeFocus ? 1 : 0
                    border.color: activeFocus ? Theme.light : "#7FE3EE"
                    activeFocusOnTab: true
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData[1]
                    Keys.onReturnPressed: me.page = modelData[0]
                    Keys.onSpacePressed: me.page = modelData[0]
                    Gradient {
                        id: lit
                        GradientStop {
                            position: 0
                            color: "#304FD8E6"
                        }
                        GradientStop {
                            position: 1
                            color: "#804FD8E6"
                        }
                    }
                    Symbol {
                        x: 11
                        anchors.verticalCenter: parent.verticalCenter
                        name: line.modelData[2]
                    }
                    Label {
                        x: 42
                        width: parent.width - 50
                        height: parent.height
                        text: line.modelData[1]
                        font.weight: Font.Medium
                    }
                    MouseArea {
                        id: mouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: me.page = line.modelData[0]
                    }
                }
            }
        }
        Rectangle {
            anchors.right: parent.right
            width: 1
            height: parent.height
            color: "#021217"
        }
    }
    Item {
        id: inside
        anchors.fill: parent
        anchors.leftMargin: side.width
    }
}
