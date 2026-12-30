import QtQuick

// One setting: { key, name, kind, usual, choices, from, to, unit }.
Column {
    id: me

    required property var option
    property var value
    signal changed(var value)

    spacing: 8

    Switch {
        visible: me.option.kind === "switch"
        width: parent.width
        text: me.option.name
        on: me.value === true
        onPressed: me.changed(!me.value)
    }
    Item {
        visible: me.option.kind !== "switch"
        width: parent.width
        height: 20
        Label {
            text: me.option.name
        }
        Label {
            visible: me.option.kind === "slider"
            anchors.right: parent.right
            text: me.value + (me.option.unit ?? "")
            color: Theme.mist
        }
    }
    Flow {
        visible: me.option.kind === "choice"
        width: parent.width
        spacing: 6
        Repeater {
            model: me.option.choices ?? []
            Press {
                required property var modelData
                text: modelData[1]
                on: me.value === modelData[0]
                back: Theme.raised
                onPressed: me.changed(modelData[0])
            }
        }
    }
    Item {
        id: slider
        visible: me.option.kind === "slider"
        width: parent.width
        height: 24
        readonly property real part: (me.value - me.option.from) / (me.option.to - me.option.from)
        activeFocusOnTab: visible
        Accessible.role: Accessible.Slider
        Accessible.name: me.option.name
        Keys.onLeftPressed: me.changed(Math.max(me.option.from, me.value - 1))
        Keys.onRightPressed: me.changed(Math.min(me.option.to, me.value + 1))
        Rectangle {
            y: 9
            width: parent.width
            height: 6
            radius: 3
            color: Theme.raised
            Rectangle {
                width: knob.x + 9
                height: 6
                radius: 3
                color: Theme.main
            }
        }
        Rectangle {
            id: knob
            x: (parent.width - 18) * Math.max(0, Math.min(1, slider.part || 0))
            y: 3
            width: 18
            height: 18
            radius: 9
            color: Theme.white
            border.width: slider.activeFocus ? 3 : 0
            border.color: Theme.light
        }
        MouseArea {
            anchors.fill: parent
            function set(x: real): void {
                const p = Math.max(0, Math.min(1, (x - 9) / (width - 18)));
                const v = Math.round(me.option.from + p * (me.option.to - me.option.from));
                if (v !== me.value)
                    me.changed(v);
            }
            onPressed: e => set(e.x)
            onPositionChanged: e => set(e.x)
        }
    }
    Rectangle {
        visible: me.option.kind === "text"
        width: parent.width
        height: 40
        radius: Theme.control
        color: Theme.raised
        border.width: input.activeFocus ? 1 : 0
        border.color: Theme.main
        TextInput {
            id: input
            anchors.fill: parent
            anchors.margins: 11
            clip: true
            color: Theme.white
            font.family: Theme.font
            font.pixelSize: Theme.text
            text: me.value ?? ""
            Accessible.name: me.option.name
            onTextEdited: me.changed(text)
        }
    }
}
