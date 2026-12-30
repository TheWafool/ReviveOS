import QtQuick
import Quickshell

// Who is logging in, and the field for the password.
Item {
    id: me

    property var people: []
    property int chosen: 0
    property bool busy: false
    property string note
    signal enter(string password)
    signal typed

    function wrong(): void {
        field.text = "";
        field.forceActiveFocus();
        no.restart();
    }

    Column {
        id: who
        property real shake: 0
        x: (parent.width - width) / 2 + shake
        y: Math.round((parent.height - height) * 0.46)
        width: 300
        spacing: 12

        SequentialAnimation {
            id: no
            loops: 2
            NumberAnimation {
                target: who
                property: "shake"
                to: 9
                duration: 55
            }
            NumberAnimation {
                target: who
                property: "shake"
                to: -9
                duration: 90
            }
            NumberAnimation {
                target: who
                property: "shake"
                to: 0
                duration: 55
            }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 24
            Repeater {
                model: me.people
                Item {
                    id: face
                    required property var modelData
                    required property int index
                    readonly property bool on: index === me.chosen
                    width: on ? 156 : 96
                    height: 156
                    Glass {
                        anchors.centerIn: parent
                        width: parent.width
                        height: width
                        radius: 10
                        cover: 0.15
                        shine: height * 0.5
                        area: Qt.size(me.width, me.height)
                        origin: Qt.point(who.x, who.y)
                        Image {
                            anchors.fill: parent
                            anchors.margins: face.on ? 13 : 9
                            source: "face.svg"
                            sourceSize: Qt.size(260, 260)
                        }
                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: face.on ? 12 : 8
                            radius: 3
                            color: "transparent"
                            border.color: "#C0021217"
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: {
                            me.chosen = face.index;
                            me.typed();
                            field.forceActiveFocus();
                        }
                    }
                }
            }
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: me.people[me.chosen]?.full ?? ""
            font.pixelSize: 26
            style: Text.Raised
            styleColor: "#A0021217"
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10
            Rectangle {
                width: 230
                height: 34
                radius: 4
                color: "#F4FBFC"
                border.width: field.activeFocus ? 2 : 1
                border.color: field.activeFocus ? "#5ADDEA" : "#021217"
                TextInput {
                    id: field
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    verticalAlignment: TextInput.AlignVCenter
                    echoMode: TextInput.Password
                    passwordCharacter: "●"
                    enabled: !me.busy
                    focus: true
                    clip: true
                    color: "#10262C"
                    selectionColor: Theme.main
                    font.family: Theme.font
                    font.pixelSize: 15
                    Accessible.name: "Password"
                    onAccepted: me.enter(text)
                    onTextEdited: me.typed()
                    Component.onCompleted: forceActiveFocus()

                    Label {
                        anchors.fill: parent
                        visible: field.text === ""
                        text: me.busy ? "One moment..." : "Password"
                        color: "#55707A"
                        font.pixelSize: 15
                    }
                }
            }
            Press {
                implicitWidth: 40
                implicitHeight: 34
                icon: Quickshell.iconPath("go-next")
                on: true
                Accessible.name: "Log in"
                onPressed: me.enter(field.text)
            }
        }
        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            text: me.note || " "
            font.weight: Font.Medium
            style: Text.Raised
            styleColor: "#A0021217"
        }
    }
}
