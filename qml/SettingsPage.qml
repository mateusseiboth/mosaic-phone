import QtQuick
import Mosaic.Controls

// TELEFONE / configurações: the voicemail number (the modem doesn't
// report it). Saved as soon as it's typed.
Page {
    id: page

    property var app

    function closeOverlay() { return false }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label { id: title; x: Theme.pageMargin; y: Theme.margin; text: "Telefone"; textStyle: "title" }
    Label {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -4
        text: "configurações"
        textStyle: "huge"
    }

    Column {
        anchors { top: header.bottom; topMargin: Theme.margin * 2; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        spacing: Theme.margin

        TextBox {
            id: voicemail
            width: parent.width
            header: "Número do correio de voz"
            placeholder: "número"
            inputMethodHints: Qt.ImhDialableCharactersOnly
            Component.onCompleted: text = page.app ? page.app.voicemailNumber : ""
            onTextChanged: if (page.app) page.app.voicemailNumber = text.trim()
        }
        Label {
            width: parent.width
            text: "Segure a tecla 1 do teclado para ligar para o correio de voz."
            textStyle: "subtle"
        }
    }
}
