// Drawn without the graphics driver, see shell.qml.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-pinball
import QtQuick
import Quickshell
import "rules/pinball.js" as Rules

ShellRoot {
    Game {
        id: win

        property var state: Rules.start()
        // Changes with every picture, so that everything looks again.
        property int turn: 0
        property bool left: false
        property bool right: false
        property bool pull: false
        property bool paused: false
        property string says: ""
        readonly property real unit: Math.min((roomHigh - 16) / Rules.HIGH, (roomWide - 190) / Rules.WIDE)

        readonly property var words: ({
                word: "PULSE complete. The hole is worth 25,000",
                times: "",
                shock: "Shock! 25,000",
                extra: "Extra ball",
                hole: "The hole holds the ball",
                saved: "Ball saved",
                again: "Your extra ball",
                lost: "Ball lost",
                tilt: "Tilt! The flippers are off"
            })
        function tell(t: string): void {
            says = t;
            quiet.restart();
        }
        function push(x: int, y: int): void {
            Rules.nudge(state, x, y);
        }
        function button(k: int, down: bool): bool {
            if ([Qt.Key_Left, Qt.Key_Z, Qt.Key_Y].includes(k)) {
                if (down && !left)
                    Rules.shift(state, false);
                left = down;
            } else if ([Qt.Key_Right, Qt.Key_M, Qt.Key_Slash].includes(k)) {
                if (down && !right)
                    Rules.shift(state, true);
                right = down;
            } else if ([Qt.Key_Space, Qt.Key_Down, Qt.Key_Return].includes(k)) {
                pull = down;
            } else {
                return false;
            }
            return true;
        }

        game: "pinball"
        name: "Pinball"
        implicitWidth: 640
        implicitHeight: 740
        minimumSize: Qt.size(430, 420)
        status: ["Left and Right: flippers", "Space: hold and let go to shoot", "Up: push the table", "P: pause"]
        onFresh: {
            end.title = "";
            state = Rules.start();
            paused = false;
            turn++;
            tell("Hold Space, then let go");
        }
        onKey: e => {
            if (e.isAutoRepeat)
                e.accepted = true;
            else if (e.key === Qt.Key_P)
                paused = !paused;
            else if (e.key === Qt.Key_Up)
                push(turn % 2 ? 0.7 : -0.7, -1);
            else if (!button(e.key, true))
                return;
            e.accepted = true;
        }
        onKeyUp: e => {
            if (!e.isAutoRepeat && button(e.key, false))
                e.accepted = true;
        }
        // Nothing may stay pressed, and the ball waits, while another window is used.
        Item {
            readonly property bool used: Window.active
            onUsedChanged: if (!used) {
                win.left = win.right = win.pull = false;
                win.paused = !Rules.waiting(win.state) && !win.state.over;
            }
        }

        FrameAnimation {
            running: win.visible && !win.paused && !win.state.over
            onTriggered: {
                Rules.step(win.state, frameTime, {
                    left: win.left,
                    right: win.right,
                    pull: win.pull
                });
                win.turn++;
                for (const e of win.state.events) {
                    if (e.what === "times")
                        win.tell("All points times " + win.state.times);
                    else if (win.words[e.what])
                        win.tell(win.words[e.what]);
                }
                if (win.state.over) {
                    win.over(true, win.state.score, false);
                    end.title = win.state.score >= win.result.best ? "Best score" : "Game over";
                    end.lines = [win.state.score.toLocaleString(Qt.locale("en_US"), "f", 0) + " points", "Best: " + win.result.best.toLocaleString(Qt.locale("en_US"), "f", 0)];
                }
            }
        }
        Timer {
            id: quiet
            interval: 3500
            onTriggered: win.says = ""
        }

        Item {
            id: board
            readonly property real u: win.unit
            x: Math.round((win.roomWide - width - 176) / 2)
            y: 8
            width: Math.round(Rules.WIDE * u)
            height: Math.round(Rules.HIGH * u)
            clip: true
            Image {
                anchors.fill: parent
                source: "games/pinball/table.svg"
                sourceSize: Qt.size(width, height)
            }
            // The letters at the sides.
            Repeater {
                model: Rules.TARGETS
                Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool lit: win.turn >= 0 && win.state.letters[index]
                    x: (modelData.x < 100 ? 17 : 345) * board.u
                    y: modelData.y1 * board.u
                    width: 10 * board.u
                    height: 32 * board.u
                    radius: 2
                    color: lit ? "#FFC93C" : "#14414E"
                    border.color: "#C3D8DD"
                    Text {
                        x: (modelData.x < 100 ? 20 : -10) * board.u - width / 2
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.letter
                        color: parent.lit ? "#FFD25E" : "#9CC5CD"
                        font.family: Theme.font
                        font.weight: Font.Bold
                        font.pixelSize: Math.max(8, 17 * board.u)
                    }
                }
            }
            Repeater {
                model: Rules.LANES
                Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool lit: win.turn >= 0 && win.state.lanes[index]
                    x: modelData.x * board.u - width / 2
                    y: modelData.y * board.u - height / 2
                    width: 15 * board.u
                    height: width
                    radius: width / 2
                    color: lit ? "#FFC93C" : "#30103038"
                    border.width: 2
                    border.color: lit ? "#FFF0B8" : "#7FB6C2"
                }
            }
            // The hole blinks when it is worth a lot.
            Rectangle {
                visible: win.state.lit && win.turn % 40 < 24
                x: Rules.HOLE.x * board.u - width / 2
                y: Rules.HOLE.y * board.u - height / 2
                width: 48 * board.u
                height: width
                radius: width / 2
                color: "transparent"
                border.width: 4
                border.color: "#FFD25E"
            }
            Repeater {
                model: Rules.BUMPERS
                Image {
                    required property var modelData
                    required property int index
                    readonly property bool lit: win.turn >= 0 && win.state.hits[index] > 0
                    x: Math.round(modelData.x * board.u - width / 2)
                    y: Math.round(modelData.y * board.u - height / 2)
                    width: Math.round(58 * board.u)
                    height: width
                    sourceSize: Qt.size(width, width)
                    source: lit ? "games/pinball/bumper-lit.svg" : "games/pinball/bumper.svg"
                }
            }
            Repeater {
                model: Rules.FLIPPERS
                Rectangle {
                    required property var modelData
                    required property int index
                    readonly property real thick: Rules.THICK * board.u
                    x: modelData.x * board.u - thick
                    y: modelData.y * board.u - thick
                    width: Rules.LONG * board.u + 2 * thick
                    height: 2 * thick
                    radius: thick
                    antialiasing: true
                    color: "#F4FAFB"
                    border.width: Math.max(1.5, 2.5 * board.u)
                    border.color: win.state.tilt ? "#6D8087" : "#E8384F"
                    transform: Rotation {
                        origin.x: thick
                        origin.y: thick
                        angle: {
                            const a = (win.turn >= 0 ? win.state.flip[index] : 0) * 180 / Math.PI;
                            return modelData.side > 0 ? a : 180 - a;
                        }
                    }
                }
            }
            // The spring that shoots the ball.
            Rectangle {
                readonly property real down: win.turn >= 0 ? win.state.power * 24 : 0
                x: 363 * board.u
                y: (725 + down) * board.u
                width: 14 * board.u
                height: 60 * board.u
                radius: 3
                color: "#C3D8DD"
                border.color: "#04141A"
            }
            Image {
                visible: !win.state.over
                x: win.turn >= 0 ? win.state.ball.x * board.u - width / 2 : 0
                y: win.turn >= 0 ? win.state.ball.y * board.u - height / 2 : 0
                width: Math.round(19 * board.u)
                height: width
                sourceSize: Qt.size(width, width)
                source: "games/pinball/ball.svg"
            }
            // Also playable by mouse: left and right half are the flippers, the lane is the spring.
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPressed: e => {
                    if (e.x > 350 * board.u && Rules.waiting(win.state))
                        win.pull = true;
                    else
                        win.button(e.button === Qt.RightButton || e.x > 186 * board.u ? Qt.Key_Right : Qt.Key_Left, true);
                }
                onReleased: win.left = win.right = win.pull = false
            }
        }
        // Points and balls.
        Column {
            x: board.x + board.width + 14
            y: 18
            width: 162
            spacing: 4
            Label {
                text: "Points"
                color: Theme.mist
            }
            Label {
                text: win.turn >= 0 ? win.state.score.toLocaleString(Qt.locale("en_US"), "f", 0) : ""
                font.pixelSize: 28
                font.weight: Font.Bold
                height: 38
            }
            Label {
                text: "Best: " + (win.result.best ?? 0).toLocaleString(Qt.locale("en_US"), "f", 0)
                color: Theme.mist
            }
            Item {
                width: 1
                height: 14
            }
            Row {
                spacing: 7
                Repeater {
                    model: win.turn >= 0 ? win.state.balls + (win.state.extra ? 1 : 0) : 0
                    Image {
                        source: "games/pinball/ball.svg"
                        width: 22
                        height: 22
                        sourceSize: Qt.size(22, 22)
                    }
                }
            }
            Label {
                visible: win.turn >= 0 && win.state.times > 1
                text: "Points times " + win.state.times
                color: "#FFD25E"
                font.weight: Font.DemiBold
            }
            Item {
                width: 1
                height: 14
            }
            Label {
                width: parent.width
                height: 90
                verticalAlignment: Text.AlignTop
                wrapMode: Text.Wrap
                text: win.paused ? "Paused. Press P to go on" : win.says
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
        }
        GameOver {
            id: end
            onAgain: win.fresh()
        }
    }
}
