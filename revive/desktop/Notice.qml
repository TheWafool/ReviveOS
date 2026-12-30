import QtQuick
import Quickshell
import Quickshell.Services.Notifications

// One message.
Item {
    id: me

    required property var notice
    signal gone

    readonly property var buttons: (notice?.actions ?? []).filter(a => a.identifier !== "default")
    implicitHeight: body.height + 24

    HoverHandler {
        id: hover
    }
    readonly property bool hovered: hover.hovered

    MouseArea {
        anchors.fill: parent
        onClicked: Notices.open(me.notice)
    }
    Image {
        id: picture
        x: 14
        y: 14
        width: 36
        height: 36
        sourceSize: Qt.size(72, 72)
        fillMode: Image.PreserveAspectFit
        source: {
            const n = me.notice, sent = n?.image ?? "";
            // A name of an icon, sent as a picture.
            const name = sent.startsWith("image://icon/") ? sent.slice(13) : n?.appIcon ?? "";
            if (sent && !sent.startsWith("image://icon/"))
                return sent;
            if (name.startsWith("/"))
                return "file://" + name;
            const app = DesktopEntries.heuristicLookup(n?.desktopEntry || n?.appName || "")?.icon ?? "";
            return Quickshell.iconPath([name, app].find(i => i && Quickshell.hasThemeIcon(i)) ?? "dialog-information");
        }
    }
    Column {
        id: body
        x: 62
        y: 12
        width: parent.width - 62 - 40
        spacing: 3
        Label {
            width: parent.width
            text: me.notice?.summary || me.notice?.appName || ""
            font.weight: Font.DemiBold
        }
        Label {
            visible: text !== ""
            width: parent.width
            // Some apps send HTML although we say that we do not show it.
            text: (me.notice?.body ?? "").replace(/<[^>]*>/g, "").trim()
            color: Theme.mist
            wrapMode: Text.Wrap
            maximumLineCount: 4
        }
        Row {
            visible: me.buttons.length > 0
            topPadding: 6
            spacing: 6
            Repeater {
                model: me.buttons.slice(0, 3)
                Press {
                    required property var modelData
                    implicitHeight: 32
                    text: modelData.text
                    glass: true
                    onPressed: {
                        modelData.invoke();
                        Notices.hide(me.notice);
                    }
                }
            }
        }
    }
    Round {
        anchors.right: parent.right
        anchors.rightMargin: 6
        y: 6
        size: 30
        picture: 14
        name: "window-close"
        label: "Close"
        onPressed: {
            me.gone();
            me.notice?.dismiss();
        }
    }
}
