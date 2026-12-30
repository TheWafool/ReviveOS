import QtQuick

// A widget of an addon on the wallpaper: its panel if it has one.
Item {
    id: me
    property var gadget
    readonly property string type: gadget?.it.type ?? ""
    readonly property var it: Addons.widgets[type]
    implicitWidth: it?.panel ? 320 : Math.max(120, view.implicitWidth + 36)
    implicitHeight: Math.max(60, view.implicitHeight + 36)
    // Without a panel the whole widget is the button. Its own buttons lie on top of this.
    Rectangle {
        anchors.fill: parent
        anchors.margins: 4
        radius: Theme.control
        visible: !!me.it?.press && !me.it?.panel
        color: tap.containsMouse ? Theme.hover : "transparent"
        MouseArea {
            id: tap
            anchors.fill: parent
            hoverEnabled: true
            onClicked: Addons.press(me.type, me.it.press, null)
        }
    }
    View {
        id: view
        x: 18
        y: 18
        width: me.it?.panel ? parent.width - 36 : implicitWidth
        node: me.it?.panel ?? me.it?.view
        type: me.type
    }
    Label {
        visible: !me.it
        anchors.centerIn: parent
        text: "This addon is off"
        color: Theme.mist
    }
}
