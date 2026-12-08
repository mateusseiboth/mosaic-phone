import QtQuick
import QtQuick.Window
import QtCore
import Mosaic.Controls
import Mosaic.Phone

Window {
    id: win
    width: 432
    height: 960
    visible: true
    visibility: Qt.platform.pluginName === "eglfs" ? Window.FullScreen : Window.Windowed
    color: Theme.background
    title: "Telefone"

    Phone { id: phone }

    // The modem doesn't tell the voicemail number, so it's asked once in
    // "configurações" and kept here.
    Settings {
        id: settings
        location: StandardPaths.writableLocation(StandardPaths.ConfigLocation) + "/mosaic/phone.ini"
        category: "phone"
        property string voicemail: ""
    }

    readonly property var call: JSON.parse(phone.callJson)
    readonly property bool inCall: call.path !== undefined
    readonly property bool showingCall: stack.currentItem !== null && stack.currentItem.isCallPage === true
    property alias voicemailNumber: settings.voicemail

    // Times in the history are local; Rust has no time zone database.
    function syncClock() { phone.refresh(-new Date().getTimezoneOffset() * 60) }
    Component.onCompleted: syncClock()
    onActiveChanged: if (active) syncClock()

    function showCall() {
        if (!showingCall) stack.push(Qt.resolvedUrl("CallPage.qml"), { phone: phone, app: win })
    }
    // A call coming in or going out takes the screen.
    onInCallChanged: if (inCall) showCall()

    function openDialer(number) {
        stack.push(Qt.resolvedUrl("DialerPage.qml"), { phone: phone, app: win, number: number })
    }
    function openSettings() {
        stack.push(Qt.resolvedUrl("SettingsPage.qml"), { app: win })
    }
    function callVoicemail() {
        if (settings.voicemail.length === 0) {
            voicemailMissing.show()
            return
        }
        phone.dial(settings.voicemail)
    }
    function copyText(text) {
        clipboard.text = text
        clipboard.selectAll()
        clipboard.copy()
    }

    // Back closes what is open on the page (menu, search, keypad) before
    // leaving it. Shortcuts run before the PageStack's own key handler.
    function goBack() {
        if (failure.open) { failure.close(-1); return }
        if (voicemailMissing.open) { voicemailMissing.close(-1); return }
        const page = stack.currentItem
        if (page && page.closeOverlay && page.closeOverlay()) return
        stack.back()
    }
    Shortcut {
        sequences: ["Back", "Esc"]
        onActivated: win.goBack()
    }

    PageStack {
        id: stack
        anchors.fill: parent
        anchors.topMargin: (Qt.platform.pluginName === "wayland" ? 0 : 26) + (callBanner.visible ? callBanner.height : 0)
        Component.onCompleted: push(Qt.resolvedUrl("HistoryPage.qml"), { phone: phone, app: win })
    }

    // Away from the call screen during a call: a bar to go back to it.
    Rectangle {
        id: callBanner
        visible: win.inCall && !win.showingCall
        anchors { left: parent.left; right: parent.right; top: parent.top }
        anchors.topMargin: Qt.platform.pluginName === "wayland" ? 0 : 26
        height: 40
        color: Theme.accent
        Text {
            anchors.verticalCenter: parent.verticalCenter
            x: Theme.pageMargin
            width: parent.width - Theme.pageMargin * 2
            elide: Text.ElideRight
            text: "Toque para voltar à chamada"
            color: "#ffffff"
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSmall
        }
        MouseArea { anchors.fill: parent; onClicked: win.showCall() }
    }

    // Clipboard without C++: a hidden editor copies its own selection.
    TextEdit { id: clipboard; visible: false }

    MessageBox {
        id: failure
        buttons: ["ok"]
    }
    Connections {
        target: phone
        function onFailed(message) { failure.title = message; failure.show() }
    }

    MessageBox {
        id: voicemailMissing
        title: "Correio de voz"
        message: "Informe o número do correio de voz em configurações."
        buttons: ["configurações", "cancelar"]
        onClosed: (i) => { if (i === 0) win.openSettings() }
    }

    // Development: `--screenshots=<dir>` (with MOSAIC_PHONE_DEMO=1) saves the
    // history, its menu, the keypad, an incoming call and a call (with its
    // volume and keypad).
    Timer {
        readonly property string dir: {
            const a = Qt.application.arguments.find(s => s.startsWith("--screenshots="))
            return a ? a.split("=")[1] : ""
        }
        property int step: 0
        interval: 1300
        repeat: true
        running: dir.length > 0
        onTriggered: {
            const save = n => win.contentItem.grabToImage(r => r.saveToFile(dir + "/" + n + ".png"))
            const steps = [
                () => save("history"),
                () => stack.currentItem.showMenuAt(0),
                () => save("menu"),
                () => { stack.currentItem.closeOverlay(); win.openDialer("67991234") },
                () => save("dialer"),
                () => { stack.pop(); phone.simulateIncoming("+55 67 99123-4567") },
                () => save("incoming"),
                () => phone.accept(),
                () => {},
                () => save("call"),
                () => { stack.currentItem.volumeOpen = true },
                () => save("call-volume"),
                () => { stack.currentItem.volumeOpen = false; stack.currentItem.keypadOpen = true },
                () => save("call-keypad"),
                () => phone.hangup(),
            ]
            if (step < steps.length) steps[step]()
            else Qt.quit()
            step++
        }
    }
}
