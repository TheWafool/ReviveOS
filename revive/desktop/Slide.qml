import QtQuick

// A thin line with a handle, from 0 to 1. `moved` follows the mouse, `left` is where it let go.
Item {
    id: me
    property real value: 0
    property string label
    property real step: 0.05
    property bool live: false
    signal moved(to: real)
    readonly property bool held: mouse.pressed
    property real hand: 0
    readonly property real shown: Math.max(0, Math.min(1, held ? hand : value || 0))

    height: 24
    activeFocusOnTab: enabled
    Accessible.role: Accessible.Slider
    Accessible.name: label
    Keys.onLeftPressed: moved(Math.max(0, value - step))
    Keys.onRightPressed: moved(Math.min(1, value + step))
    Rectangle {
        y: 9
        width: parent.width
        height: 6
        radius: 3
        color: "#80021217"
        border.color: "#40FFFFFF"
        Rectangle {
            x: 1
            y: 1
            width: Math.max(0, (parent.width - 2) * me.shown)
            height: 4
            radius: 2
            color: Theme.main
        }
    }
    Rectangle {
        visible: me.enabled
        x: (parent.width - width) * me.shown
        y: 5
        width: 14
        height: 14
        radius: 7
        color: mouse.containsMouse || me.held ? "#FFFFFF" : Theme.white
        border.width: me.activeFocus ? 3 : 1
        border.color: me.activeFocus ? Theme.main : "#021217"
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        function set(x: real): void {
            me.hand = Math.max(0, Math.min(1, (x - 7) / (width - 14)));
            if (me.live)
                me.moved(me.hand);
        }
        onPressed: e => set(e.x)
        onPositionChanged: e => {
            if (pressed)
                set(e.x);
        }
        onReleased: if (!me.live)
            me.moved(me.hand)
        onWheel: e => me.moved(Math.max(0, Math.min(1, me.value + e.angleDelta.y / 120 * me.step)))
    }
}
