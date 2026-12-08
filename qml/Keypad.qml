import QtQuick
import Mosaic.Controls

// The phone keypad of Windows Phone 8.1: flat dark keys with square
// corners, the digit with its letters beside it, accent while pressed.
// `held` fires instead of `typed` when a key is pressed and held.
Grid {
    id: pad

    property real keyHeight: 72
    // Key 1 shows the voicemail glyph (hold it to call voicemail).
    property bool showVoicemail: true
    // Key and text colours: the theme's on the dialer; the call screen,
    // always dark, passes its own.
    property color keyColor: Theme.chrome
    property color textColor: Theme.foreground
    property color lettersColor: Theme.subtle
    signal typed(string key)
    signal held(string key)

    readonly property real keyWidth: (width - spacing * 2) / 3

    columns: 3
    spacing: 4

    Repeater {
        model: [
            { digit: "1", letters: "" }, { digit: "2", letters: "ABC" }, { digit: "3", letters: "DEF" },
            { digit: "4", letters: "GHI" }, { digit: "5", letters: "JKL" }, { digit: "6", letters: "MNO" },
            { digit: "7", letters: "PQRS" }, { digit: "8", letters: "TUV" }, { digit: "9", letters: "WXYZ" },
            { digit: "*", letters: "" }, { digit: "0", letters: "+" }, { digit: "#", letters: "" }
        ]

        delegate: Rectangle {
            id: key
            required property var modelData

            width: pad.keyWidth
            height: pad.keyHeight
            color: area.pressed ? Theme.accent : pad.keyColor

            Row {
                anchors.centerIn: parent
                spacing: 10
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: key.modelData.digit
                    color: area.pressed ? "#ffffff" : pad.textColor
                    font.family: Theme.fontFamily
                    font.pixelSize: 36
                    font.weight: Font.Light
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: key.modelData.letters.length > 0
                    text: key.modelData.letters
                    color: area.pressed ? "#ccffffff" : pad.lettersColor
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
                Icon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: pad.showVoicemail && key.modelData.digit === "1"
                    name: "voicemail"
                    size: 18
                    color: area.pressed ? "#ffffff" : pad.textColor
                    opacity: 0.6
                }
            }

            MouseArea {
                id: area
                anchors.fill: parent
                // After a press-and-hold MouseArea doesn't send `clicked`.
                onClicked: pad.typed(key.modelData.digit)
                onPressAndHold: pad.held(key.modelData.digit)
            }
        }
    }
}
