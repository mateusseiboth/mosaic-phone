import QtQuick
import Mosaic.Controls

// Square in-call button: glyph over a lower-case label on a translucent
// square. `checked` (mute, speaker, hold on) fills it white. The call
// screen is always dark, so the colours are fixed in both themes.
Tilt {
    id: button

    property string icon
    property string text
    property bool checked: false
    readonly property bool lit: checked || pressed

    width: parent ? (parent.width - 12) / 3 : 120
    height: 96

    Rectangle {
        anchors.fill: parent
        color: button.lit ? "#ffffff" : "#26ffffff"
    }

    Column {
        anchors.centerIn: parent
        width: parent.width - 8
        spacing: 8
        Icon {
            anchors.horizontalCenter: parent.horizontalCenter
            name: button.icon
            size: 30
            color: button.lit ? "#000000" : "#ffffff"
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            text: button.text
            color: button.lit ? "#000000" : "#ffffff"
            font.family: Theme.fontFamily
            font.pixelSize: 14
        }
    }
}
