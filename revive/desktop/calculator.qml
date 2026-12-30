// Drawn without the graphics driver: less than half the memory, and bad drivers cannot break it.
//@ pragma Env QT_QUICK_BACKEND=software
//@ pragma AppId revive-calculator
import QtQuick
import Quickshell
import Quickshell.Io
import "rules/calc.js" as Calc

ShellRoot {
    App {
        id: win
        title: "Calculator"
        implicitWidth: 380
        implicitHeight: 600
        minimumSize: Qt.size(320, 480)

        property bool degrees: true
        property real last: 0
        // The answer stands in the field: a digit starts again, a sign goes on with it.
        property bool done: false
        property string problem: ""
        // [question, answer], newest first.
        property var before: []
        readonly property string live: {
            if (!/[-+*/^×÷−%!(a-z√π]/i.test(field.text.slice(1)) && !/^[a-z√π(]/i.test(field.text))
                return "";
            try {
                return Calc.show(Calc.work(field.text, last, degrees));
            } catch (e) {
                return "";
            }
        }

        function type(t: string): void {
            problem = "";
            if (done && /^[\d.(a-z√π]/i.test(t))
                field.text = "";
            done = false;
            if (field.selectedText)
                field.remove(field.selectionStart, field.selectionEnd);
            field.insert(field.cursorPosition, t);
        }
        function clear(): void {
            field.text = "";
            problem = "";
            done = false;
        }
        function solve(): void {
            if (!field.text.trim())
                return;
            try {
                const v = Calc.work(field.text, last, degrees);
                before = [[field.text, Calc.show(v)], ...before].slice(0, 50);
                last = v;
                field.text = Calc.show(v, true);
                done = true;
                problem = "";
                keep.setText(JSON.stringify({
                    before: before,
                    last: last,
                    degrees: degrees
                }));
            } catch (e) {
                problem = String(e);
            }
        }
        FileView {
            id: keep
            path: Quickshell.env("HOME") + "/.local/state/revive/calculator.json"
            printErrors: false
            onLoaded: {
                try {
                    const k = JSON.parse(text());
                    win.before = k.before ?? [];
                    win.last = k.last ?? 0;
                    win.degrees = k.degrees ?? true;
                } catch (e) {}
            }
        }

        // ---- What was worked out before, then the field ----
        Rectangle {
            id: display
            x: 10
            y: 10
            width: parent.width - 20
            height: parent.height - keys.height - 30
            radius: Theme.control
            color: "#F4FBFC"
            border.color: "#021217"
            clip: true
            ListView {
                id: history
                anchors.fill: parent
                anchors.margins: 10
                anchors.bottomMargin: 92
                clip: true
                verticalLayoutDirection: ListView.BottomToTop
                model: win.before
                boundsBehavior: Flickable.StopAtBounds
                delegate: Item {
                    id: old
                    required property var modelData
                    width: ListView.view.width
                    height: 44
                    Rectangle {
                        anchors.fill: parent
                        radius: 4
                        color: "#C9E9EE"
                        visible: over.containsMouse
                    }
                    Label {
                        x: 6
                        y: 4
                        width: parent.width - 12
                        horizontalAlignment: Text.AlignRight
                        text: old.modelData[0]
                        color: "#4A626B"
                        font.pixelSize: Theme.small
                    }
                    Label {
                        x: 6
                        y: 20
                        width: parent.width - 12
                        horizontalAlignment: Text.AlignRight
                        text: old.modelData[1]
                        color: "#10262C"
                        font.pixelSize: 16
                    }
                    MouseArea {
                        id: over
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            win.type(old.modelData[1].replace(/,/g, ""));
                            field.forceActiveFocus();
                        }
                    }
                }
            }
            Rectangle {
                y: parent.height - 86
                x: 10
                width: parent.width - 20
                height: 1
                color: "#B5CBD1"
            }
            TextInput {
                id: field
                x: 14
                y: parent.height - 78
                width: parent.width - 28
                height: 44
                horizontalAlignment: TextInput.AlignRight
                verticalAlignment: TextInput.AlignVCenter
                clip: true
                focus: true
                color: "#10262C"
                selectionColor: Theme.main
                selectByMouse: true
                font.family: Theme.font
                font.weight: Font.Medium
                // Long sums get smaller letters.
                font.pixelSize: text.length > 24 ? 18 : text.length > 14 ? 24 : 32
                Accessible.name: "What to work out"
                Component.onCompleted: forceActiveFocus()
                onTextEdited: win.problem = ""
                Keys.onPressed: e => {
                    if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.text === "=")
                        win.solve();
                    else if (e.key === Qt.Key_Escape)
                        win.clear();
                    else if (e.text.length === 1 && e.text > " " && e.key !== Qt.Key_Delete && !(e.modifiers & (Qt.ControlModifier | Qt.AltModifier)))
                        win.type(e.text === "*" ? "×" : e.text === "/" ? "÷" : e.text);
                    else {
                        win.done = false;
                        return;
                    }
                    e.accepted = true;
                }
            }
            Label {
                x: 14
                y: parent.height - 34
                width: parent.width - 28
                height: 26
                horizontalAlignment: Text.AlignRight
                text: win.problem || (win.live ? "= " + win.live : "")
                color: win.problem ? "#B3261E" : "#1B6F80"
                font.pixelSize: 15
            }
        }

        // ---- Keys ----
        Column {
            id: keys
            x: 10
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10
            width: parent.width - 20
            spacing: 5
            component Key: Rectangle {
                id: key
                property string text
                property string say: text
                // 0 digits, 1 signs, 2 the answer
                property int kind: 0
                property bool on: false
                signal pressed
                readonly property bool lit: mouse.containsMouse || activeFocus
                radius: 5
                border.color: activeFocus ? Theme.light : "#021217"
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: say
                Keys.onSpacePressed: pressed()
                Keys.onReturnPressed: pressed()
                gradient: Gradient {
                    GradientStop {
                        position: 0
                        color: ["#5D7A83", "#3C6E7B", "#8FE9F2"][key.kind]
                    }
                    GradientStop {
                        position: 0.49
                        color: ["#40606A", "#24535F", "#4CC4D3"][key.kind]
                    }
                    GradientStop {
                        position: 0.51
                        color: ["#30505A", "#17444F", "#23A5B8"][key.kind]
                    }
                    GradientStop {
                        position: 1
                        color: ["#3D606B", "#225460", "#5ADDEA"][key.kind]
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: 4
                    color: mouse.pressed ? "#50021217" : key.lit ? "#28FFFFFF" : "transparent"
                    border.color: "#48FFFFFF"
                }
                Label {
                    anchors.centerIn: parent
                    text: key.text
                    color: key.kind === 2 ? Theme.ink : Theme.white
                    font.pixelSize: key.height < 40 ? 14 : 20
                    font.weight: Font.Medium
                }
                MouseArea {
                    id: mouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: {
                        key.pressed();
                        field.forceActiveFocus();
                    }
                }
            }
            Row {
                spacing: 5
                Repeater {
                    model: ["sin", "cos", "tan", "ln", "log"]
                    Key {
                        required property string modelData
                        width: (keys.width - 25) / 6
                        height: 32
                        kind: 1
                        text: modelData
                        onPressed: win.type(modelData + "(")
                    }
                }
                Key {
                    width: (keys.width - 25) / 6
                    height: 32
                    kind: 1
                    text: win.degrees ? "deg" : "rad"
                    say: win.degrees ? "Angles in degrees" : "Angles in radians"
                    onPressed: win.degrees = !win.degrees
                }
            }
            Grid {
                columns: 5
                spacing: 5
                Repeater {
                    // [on the key, what it types, name for screen readers]
                    model: [["C", "", "Clear"], ["(", "("], [")", ")"], ["%", "%"], ["⌫", "", "Delete"], ["7", "7"], ["8", "8"], ["9", "9"], ["÷", "÷", "Divided by"], ["√", "√(", "Square root"], ["4", "4"], ["5", "5"], ["6", "6"], ["×", "×", "Times"], ["xʸ", "^", "To the power of"], ["1", "1"], ["2", "2"], ["3", "3"], ["−", "−", "Minus"], ["π", "π", "Pi"], ["0", "0"], [".", "."], ["ans", "ans", "The last answer"], ["+", "+", "Plus"], ["=", "", "Work it out"]]
                    Key {
                        required property var modelData
                        width: (keys.width - 20) / 5
                        height: Math.max(42, Math.min(62, (win.height - 260) / 5.6))
                        text: modelData[0]
                        say: modelData[2] ?? modelData[0]
                        kind: modelData[0] === "=" ? 2 : /[\d.]/.test(modelData[0]) ? 0 : 1
                        onPressed: {
                            if (modelData[0] === "C")
                                win.clear();
                            else if (modelData[0] === "=")
                                win.solve();
                            else if (modelData[0] === "⌫") {
                                win.done = false;
                                win.problem = "";
                                if (field.selectedText)
                                    field.remove(field.selectionStart, field.selectionEnd);
                                else
                                    field.remove(field.cursorPosition - 1, field.cursorPosition);
                            } else
                                win.type(modelData[1]);
                        }
                    }
                }
            }
        }
    }
}
