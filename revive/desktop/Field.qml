import QtQuick

// A text field.
Rectangle {
    id: me
    property alias text: input.text
    property string hint
    property bool secret: false
    signal entered
    signal escaped
    signal typed

    function grab(): void {
        input.forceActiveFocus();
    }

    implicitWidth: 240
    implicitHeight: 38
    radius: 4
    color: enabled ? "#F4FBFC" : "#B8C6CA"
    border.width: input.activeFocus ? 2 : 1
    border.color: input.activeFocus ? "#5ADDEA" : "#021217"
    TextInput {
        id: input
        anchors.fill: parent
        anchors.leftMargin: 11
        anchors.rightMargin: 11
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        activeFocusOnTab: true
        echoMode: me.secret ? TextInput.Password : TextInput.Normal
        passwordCharacter: "●"
        color: "#10262C"
        selectionColor: Theme.main
        font.family: Theme.font
        font.pixelSize: 15
        Accessible.name: me.hint
        onAccepted: me.entered()
        onTextEdited: me.typed()
        Keys.onEscapePressed: me.escaped()
        Label {
            anchors.fill: parent
            visible: input.text === ""
            text: me.hint
            color: "#55707A"
            font.pixelSize: 15
        }
    }
}
