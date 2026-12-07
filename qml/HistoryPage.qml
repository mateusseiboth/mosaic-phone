import QtQuick
import Mosaic.Controls

// TELEFONE / histórico: newest call first. Tap an entry to call back,
// press and hold for its menu.
Page {
    id: page

    property var phone
    property var app
    readonly property var entries: phone ? JSON.parse(phone.historyJson) : []
    property bool searching: false
    property string query: ""
    readonly property var shown: query.length > 0 ? entries.filter(e => page.isMatch(e)) : entries
    property var menuEntry: null

    // Arrow per kind; missed calls are drawn in the accent colour.
    readonly property var arrows: ({ "in": "arrow_down_left", "out": "arrow_up_right", "missed": "arrow_down_left" })

    readonly property var menuActions: ({
        "excluir item": e => page.phone.deleteEntry(e.index),
        "copiar número": e => page.app.copyText(e.number),
        "salvar no contato": e => page.phone.openPeople(e.number)
    })
    readonly property var menuLabels: menuEntry ? Object.keys(menuActions).filter(l => page.isMenuAvailable(l, menuEntry)) : []

    function isMatch(entry) {
        const digits = query.replace(/\D/g, "")
        if (entry.title.toLowerCase().includes(query.toLowerCase())) return true
        return digits.length > 0 && entry.number.replace(/\D/g, "").includes(digits)
    }
    function isMenuAvailable(label, entry) {
        if (label === "excluir item") return true
        if (entry.number.length === 0) return false
        return label !== "salvar no contato" || !entry.has_contact
    }
    function showMenuAt(i) {
        if (i >= shown.length) return
        menuEntry = shown[i]
        menu.show()
    }
    function toggleSearch() {
        searching = !searching
        search.text = ""
        query = ""
        if (searching) search.forceActiveFocus()
    }
    // Back: menu, then the open AppBar, then search.
    function closeOverlay() {
        if (menu.open) { menu.close(); return true }
        if (bar.expanded) { bar.expanded = false; return true }
        if (searching) { toggleSearch(); return true }
        return false
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Item {
        id: content
        anchors.fill: parent
        // The page recedes behind the context menu.
        scale: menu.open ? 0.92 : 1
        Behavior on scale { NumberAnimation { duration: Theme.durationNormal; easing.type: Easing.OutCubic } }

        Label { id: title; x: Theme.pageMargin; y: Theme.margin; text: "Telefone"; textStyle: "title" }
        Label {
            id: header
            x: Theme.pageMargin - 2
            anchors.top: title.bottom
            anchors.topMargin: -4
            text: "histórico"
            textStyle: "huge"
        }

        TextBox {
            id: search
            visible: page.searching
            anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
            placeholder: "nome ou número"
            onTextChanged: page.query = text.trim()
        }

        Label {
            visible: page.shown.length === 0
            x: Theme.pageMargin
            width: parent.width - Theme.pageMargin * 2
            anchors.top: page.searching ? search.bottom : header.bottom
            anchors.topMargin: Theme.margin
            text: page.searching && page.query.length > 0 ? "Nenhuma chamada encontrada." : "Nenhuma chamada ainda."
            textStyle: "subtle"
        }

        ListView {
            id: list
            anchors {
                top: page.searching ? search.bottom : header.bottom; topMargin: Theme.margin
                left: parent.left; right: parent.right
                bottom: parent.bottom; bottomMargin: bar.barHeight
            }
            clip: true
            model: page.shown
            spacing: 4
            delegate: Tilt {
                id: row
                required property var modelData
                readonly property bool missed: modelData.kind === "missed"
                width: ListView.view.width
                height: column.height + 14
                onClicked: page.phone.dial(modelData.number)
                onPressAndHold: { page.menuEntry = modelData; menu.show() }

                Column {
                    id: column
                    x: Theme.pageMargin
                    y: 7
                    width: parent.width - Theme.pageMargin * 2
                    spacing: -2
                    Text {
                        width: parent.width
                        text: row.modelData.title
                        elide: Text.ElideRight
                        color: Theme.foreground
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontLarge
                    }
                    Row {
                        spacing: 6
                        Icon {
                            anchors.verticalCenter: parent.verticalCenter
                            name: page.arrows[row.modelData.kind]
                            size: 14
                            color: row.missed ? Theme.accent : Theme.foreground
                            opacity: row.missed ? 1 : 0.6
                        }
                        Text {
                            text: row.modelData.subtitle
                            color: row.missed ? Theme.accent : Theme.subtle
                            font.family: Theme.fontFamily
                            font.pixelSize: Theme.fontSmall
                        }
                    }
                }
            }
        }
    }

    AppBar {
        id: bar
        buttons: [
            AppBarButton { icon: "voicemail"; text: "correio de voz"; onClicked: page.app.callVoicemail() },
            AppBarButton { icon: "dialpad"; text: "teclado"; onClicked: page.app.openDialer("") },
            AppBarButton { icon: "person"; text: "pessoas"; onClicked: page.phone.openPeople("") },
            AppBarButton { icon: "search"; text: "localizar"; onClicked: page.toggleSearch() }
        ]
        menuItems: [
            AppBarMenuItem { text: "excluir tudo"; enabled: page.entries.length > 0; onTriggered: confirmClear.show() },
            AppBarMenuItem { text: "configurações"; onTriggered: page.app.openSettings() }
        ]
    }

    ContextMenu {
        id: menu
        items: page.menuLabels
        onTriggered: (i) => page.menuActions[page.menuLabels[i]](page.menuEntry)
    }

    MessageBox {
        id: confirmClear
        title: "Excluir todo o histórico?"
        message: "As chamadas serão apagadas deste telefone."
        buttons: ["excluir", "cancelar"]
        onClosed: (i) => { if (i === 0) page.phone.clearHistory() }
    }
}
