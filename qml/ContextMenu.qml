import QtQuick
import Mosaic.Controls

// Press-and-hold menu as on Windows Phone 8: a panel in the foreground
// colour (light on the dark theme, dark on the light one) swings down from
// the top with lower-case entries, the rest dims. The page makes its
// own content recede while `open` (see HistoryPage).
Item {
    id: menu

    property var items: []
    property bool open: false
    signal triggered(int index)

    function show() { open = true }
    function close() { open = false }

    anchors.fill: parent
    z: 100
    visible: opacity > 0
    opacity: open ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.durationFast } }

    Rectangle {
        anchors.fill: parent
        color: "#99000000"
        MouseArea { anchors.fill: parent; onClicked: menu.close() }
    }

    Rectangle {
        id: panel
        width: parent.width
        height: entries.height + Theme.margin * 2
        // The foreground brush, opaque: the light theme's is translucent
        // black and would let the page show through the menu.
        color: Theme.light ? "#000000" : Theme.foreground
        transform: Rotation {
            origin.y: 0
            axis { x: 1; y: 0; z: 0 }
            angle: menu.open ? 0 : -60
            Behavior on angle { NumberAnimation { duration: Theme.durationNormal; easing.type: Easing.OutCubic } }
        }
        MouseArea { anchors.fill: parent }

        Column {
            id: entries
            y: Theme.margin
            width: parent.width
            Repeater {
                model: menu.items
                delegate: Tilt {
                    id: entry
                    required property string modelData
                    required property int index
                    width: entries.width
                    height: 52
                    onClicked: { menu.close(); menu.triggered(entry.index) }
                    Text {
                        x: Theme.pageMargin
                        anchors.verticalCenter: parent.verticalCenter
                        text: entry.modelData.toLowerCase()
                        color: Theme.background
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontMediumLarge
                    }
                }
            }
        }
    }
}
