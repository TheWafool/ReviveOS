import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland

// New messages, at the bottom right above the taskbar.
PanelWindow {
    id: me

    visible: Notices.popups.length > 0
    anchors {
        right: true
        bottom: Settings.look.place !== "top"
        top: Settings.look.place === "top"
    }
    implicitWidth: 380 + 2 * 20
    implicitHeight: Math.max(1, list.height + 40)
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "notices"

    Column {
        id: list
        x: 20
        y: 20
        spacing: 10
        Repeater {
            model: ScriptModel {
                values: Notices.popups
            }
            Item {
                id: card
                required property var modelData
                width: 380
                height: notice.implicitHeight
                Glass {
                    anchors.fill: parent
                    cover: 0.8
                }
                Notice {
                    id: notice
                    anchors.fill: parent
                    notice: card.modelData
                }
                Timer {
                    running: !notice.hovered && card.modelData?.urgency !== NotificationUrgency.Critical
                    interval: card.modelData?.expireTimeout > 0 ? Math.min(30000, Math.max(2000, card.modelData.expireTimeout)) : 6000
                    onTriggered: Notices.hide(card.modelData)
                }
            }
        }
    }
}
