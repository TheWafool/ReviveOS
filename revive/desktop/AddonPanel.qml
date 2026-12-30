import QtQuick

// The panel an addon's widget opens.
Popup {
    id: me
    required property string type
    readonly property var it: Addons.widgets[type]
    right: true
    wide: 360
    high: Math.min(640, view.implicitHeight + 40)
    // The addon was turned off or its widget is gone.
    onItChanged: if (!it?.panel)
        done("")
    Flickable {
        anchors.fill: parent
        anchors.margins: 20
        contentHeight: view.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        View {
            id: view
            width: parent.width
            node: me.it?.panel
            type: me.type
        }
    }
}
