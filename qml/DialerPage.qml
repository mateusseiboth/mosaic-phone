import QtQuick
import Mosaic.Controls

// The keypad page: the number in large light type at the top, the keys,
// and "salvar" / "chamar" along the bottom.
Page {
    id: page

    property var phone
    property var app
    property string number: ""

    // "chamar" with nothing typed brings back the last number called, as on the phone.
    readonly property string lastDialed: {
        const entry = page.phone ? JSON.parse(page.phone.historyJson).find(e => e.kind === "out") : undefined
        return entry ? entry.number : ""
    }

    // Press and hold: 0 types "+", 1 calls voicemail, the rest type themselves.
    readonly property var holdActions: ({
        "0": () => page.type("+"),
        "1": () => page.app.callVoicemail()
    })

    function type(key) { number += key }
    function hold(key) { (holdActions[key] || (() => page.type(key)))() }
    function erase() { number = number.slice(0, -1) }
    function placeCall() {
        if (number.length === 0) {
            number = lastDialed
            return
        }
        phone.dial(number)
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label { id: title; x: Theme.pageMargin; y: Theme.margin; text: "Telefone"; textStyle: "title" }

    Item {
        id: display
        anchors { top: title.bottom; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.margin }
        height: 120

        Text {
            anchors { left: parent.left; right: backspace.left; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
            text: page.number
            color: Theme.foreground
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontExtraExtraLarge
            font.weight: Font.Light
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Theme.fontLarge
            elide: Text.ElideLeft
        }

        Tilt {
            id: backspace
            visible: page.number.length > 0
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: 60
            height: 60
            // Tap erases a digit; press and hold erases everything.
            onClicked: page.erase()
            onPressAndHold: page.number = ""
            Icon { anchors.centerIn: parent; name: "backspace"; size: 30 }
        }
    }

    Keypad {
        id: keypad
        anchors { left: parent.left; right: parent.right; bottom: actions.top; leftMargin: Theme.margin; rightMargin: Theme.margin; bottomMargin: 4 }
        onTyped: (key) => page.type(key)
        onHeld: (key) => page.hold(key)
    }

    Row {
        id: actions
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.margin }
        height: 64
        spacing: 4

        Tilt {
            id: save
            width: (actions.width - actions.spacing) / 3
            height: actions.height
            enabled: page.number.length > 0
            opacity: enabled ? 1 : 0.4
            onClicked: page.phone.openPeople(page.number)
            Rectangle { anchors.fill: parent; color: save.pressed ? Theme.accent : Theme.chrome }
            Row {
                anchors.centerIn: parent
                spacing: 8
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "person_add"; size: 22; color: save.pressed ? "#ffffff" : Theme.foreground }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "salvar"
                    color: save.pressed ? "#ffffff" : Theme.foreground
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontNormal
                }
            }
        }

        Tilt {
            id: dial
            width: (actions.width - actions.spacing) * 2 / 3
            height: actions.height
            onClicked: page.placeCall()
            Rectangle { anchors.fill: parent; color: dial.pressed ? Qt.lighter(Theme.accent, 1.25) : Theme.accent }
            Row {
                anchors.centerIn: parent
                spacing: 10
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "call"; size: 24; color: "#ffffff" }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "chamar"
                    color: "#ffffff"
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontMediumLarge
                }
            }
        }
    }
}
