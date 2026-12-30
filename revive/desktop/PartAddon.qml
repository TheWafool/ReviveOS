import QtQuick

// A widget of an addon on the taskbar.
Part {
    id: me
    required property string type
    readonly property var it: Addons.widgets[type]

    label: it?.name ?? type
    width: Math.min(400, Math.max(36, view.implicitWidth + 18))
    open: bar.panel === type
    onPressed: {
        if (it?.panel)
            bar.toggle(type);
        else if (it?.press)
            Addons.press(type, it.press, null);
    }
    View {
        id: view
        anchors.centerIn: parent
        node: me.it?.view
        type: me.type
        // Without buttons of its own, the whole widget is the button.
        enabled: !me.bar.editing
    }
    Symbol {
        visible: !me.it
        anchors.centerIn: parent
        name: "package-x-generic"
        opacity: 0.5
    }
}
