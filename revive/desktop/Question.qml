import QtQuick

// Asks for a name, or whether to go on, over the whole window.
Rectangle {
    id: ask
    // Tells the window to take the keyboard back.
    signal shut
    property string title
    property string about
    property bool naming
    property string yes
    property var then
    // A third answer: [text, function].
    property var other: null
    function show(name: string, text: string, value: var, button: string, act: var, more: var): void {
        other = more ?? null;
        title = name;
        about = text;
        naming = value !== null;
        yes = button;
        then = act;
        visible = true;
        if (naming) {
            answer.text = value;
            answer.grab();
        } else
            fine.forceActiveFocus();
    }
    function close(): void {
        visible = false;
        shut();
    }
    function done(): void {
        const t = answer.text.trim();
        if (naming && !t)
            return;
        close();
        then(t);
    }
    visible: false
    z: 4
    anchors.fill: parent
    color: "#A0060C0E"
    MouseArea {
        anchors.fill: parent
        onClicked: ask.close()
    }
    Rectangle {
        anchors.centerIn: parent
        width: 400
        height: box.height + 40
        radius: Theme.round
        color: "#16323A"
        border.color: Theme.edge
        MouseArea {
            anchors.fill: parent
        }
        Column {
            id: box
            x: 20
            y: 20
            width: parent.width - 40
            spacing: 12
            Label {
                width: parent.width
                text: ask.title
                font.pixelSize: Theme.title
                font.weight: Font.DemiBold
            }
            Label {
                visible: text !== ""
                width: parent.width
                wrapMode: Text.Wrap
                text: ask.about
                color: Theme.mist
            }
            Field {
                id: answer
                visible: ask.naming
                width: parent.width
                hint: "Name"
                onEntered: ask.done()
                onEscaped: ask.close()
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Press {
                    text: "Cancel"
                    back: Theme.raised
                    onPressed: ask.close()
                }
                Press {
                    visible: ask.other !== null
                    text: ask.other?.[0] ?? ""
                    back: Theme.raised
                    onPressed: {
                        const act = ask.other[1];
                        ask.close();
                        act();
                    }
                }
                Press {
                    id: fine
                    text: ask.yes
                    on: true
                    onPressed: ask.done()
                    Keys.onEscapePressed: ask.close()
                }
            }
        }
    }
}
