import QtQuick
import Quickshell
import Quickshell.Services.Polkit
import Quickshell.Wayland

// Asks for the password when an app wants to change the system.
Scope {
    PolkitAgent {
        id: agent
    }
    LazyLoader {
        active: agent.isActive
        PanelWindow {
            id: win
            readonly property var flow: agent.flow
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            color: "#80060C0E"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive

            MouseArea {
                anchors.fill: parent
            }
            Glass {
                anchors.centerIn: parent
                width: 440
                height: body.height + 44
                cover: 0.85
                area: Qt.size(win.width, win.height)
                origin: Qt.point(0, 0)
                Column {
                    id: body
                    x: 24
                    y: 20
                    width: parent.width - 48
                    spacing: 14
                    Label {
                        width: parent.width
                        text: "Allow this change?"
                        font.pixelSize: Theme.title
                        font.weight: Font.DemiBold
                    }
                    Label {
                        width: parent.width
                        text: win.flow?.message ?? ""
                        wrapMode: Text.Wrap
                        color: Theme.mist
                    }
                    Field {
                        id: field
                        width: parent.width
                        hint: (win.flow?.inputPrompt || "Password").replace(/:\s*$/, "")
                        secret: !(win.flow?.responseVisible ?? false)
                        enabled: win.flow?.isResponseRequired ?? false
                        onEnabledChanged: if (enabled)
                            grab()
                        Component.onCompleted: grab()
                        onEntered: {
                            win.flow?.submit(text);
                            text = "";
                        }
                        onEscaped: win.flow?.cancelAuthenticationRequest()
                    }
                    Label {
                        visible: text !== ""
                        width: parent.width
                        text: win.flow?.supplementaryMessage || (win.flow?.failed ? "Wrong password." : "")
                        color: Theme.amber
                        wrapMode: Text.Wrap
                    }
                    Row {
                        anchors.right: parent.right
                        spacing: 8
                        Press {
                            text: "Cancel"
                            glass: true
                            onPressed: win.flow?.cancelAuthenticationRequest()
                        }
                        Press {
                            text: "Allow"
                            on: true
                            onPressed: field.entered()
                        }
                    }
                }
            }
        }
    }
}
