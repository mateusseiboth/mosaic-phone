import QtQuick
import Mosaic.Controls

// The call screen. Ringing in: who is calling, "atender" / "ignorar" and
// "responder com mensagem". Otherwise: name, number, time talking, the six
// call buttons and the red "encerrar chamada". When the call ends it shows
// "chamada encerrada" for a moment and closes.
Page {
    id: page

    readonly property bool isCallPage: true
    property var phone
    property var app

    readonly property var live: phone ? JSON.parse(phone.callJson) : ({})
    readonly property bool hasCall: live.path !== undefined
    // The last call seen, kept on screen after it ends.
    property var call: ({})
    onLiveChanged: if (hasCall) call = live
    Component.onCompleted: if (hasCall) call = live

    readonly property bool ringing: hasCall && (call.state === "ringing_in" || call.state === "waiting")
    readonly property bool talking: hasCall && !ringing
    property bool keypadOpen: false
    property bool volumeOpen: false
    property bool repliesOpen: false
    property string tones: ""
    property int elapsed: 0

    readonly property var statusTexts: ({
        "unknown": "conectando…",
        "dialing": "chamando…",
        "ringing_out": "chamando…",
        "ringing_in": "chamada recebida",
        "waiting": "chamada recebida",
        "held": "em espera"
    })
    readonly property string statusText: {
        if (!hasCall) return "chamada encerrada"
        if (call.state === "active") return phone.formatDuration(elapsed)
        return statusTexts[call.state] || ""
    }
    // Sent as an SMS by "responder com mensagem".
    readonly property var replies: [
        "Não posso falar agora.",
        "Ligo para você mais tarde.",
        "Estou a caminho.",
        "Estou em uma reunião."
    ]

    function sendTone(key) {
        tones += key
        phone.sendTone(key)
    }
    function closeOverlay() {
        if (repliesOpen) { repliesOpen = false; return true }
        if (volumeOpen) { volumeOpen = false; return true }
        if (keypadOpen) { keypadOpen = false; return true }
        return false
    }

    onRingingChanged: if (ringing) { keypadOpen = false; volumeOpen = false }
    onHasCallChanged: if (!hasCall) { keypadOpen = false; volumeOpen = false; repliesOpen = false; tones = "" }

    Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: page.hasCall && page.call.since > 0
        onTriggered: page.elapsed = Math.max(0, Math.floor(Date.now() / 1000) - page.call.since)
    }
    // Ended: leave the screen shortly after (only when it's the one showing).
    Timer {
        interval: 1500
        running: !page.hasCall && page.stack !== null && page.stack.currentItem === page
        onTriggered: page.stack.pop()
    }

    // ---- Background: the contact picture, or the accent colour darkened.
    // Always dark, as on the phone: the text stays white in both themes.
    readonly property color callText: "#ffffff"
    readonly property color callSubtle: "#99ffffff"
    Rectangle { anchors.fill: parent; color: Qt.darker(Theme.accent, 2.2) }
    Image {
        id: photo
        anchors.fill: parent
        source: page.call.photo || ""
        fillMode: Image.PreserveAspectCrop
        visible: status === Image.Ready
    }
    Rectangle { anchors.fill: parent; visible: photo.visible; color: "#80000000" }

    // ---- Who
    Column {
        id: header
        x: Theme.pageMargin
        y: Theme.margin * 4
        width: parent.width - Theme.pageMargin * 2
        spacing: 2

        Text {
            width: parent.width
            text: page.call.name || ""
            color: page.callText
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontExtraExtraLarge
            font.weight: Font.Light
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
            lineHeight: 0.9
        }
        Text {
            width: parent.width
            visible: text.length > 0
            text: [page.call.label || "", page.call.number !== page.call.name ? (page.call.number || "") : ""].filter(s => s.length > 0).join(" ")
            color: page.callSubtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontMedium
            elide: Text.ElideRight
        }
        Text {
            width: parent.width
            text: page.statusText
            color: page.callText
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontMediumLarge
        }
        Text {
            width: parent.width
            visible: page.talking && page.call.others > 0
            text: page.call.others === 1 ? "1 chamada em espera" : page.call.others + " chamadas em espera"
            color: page.callSubtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSmall
        }
    }

    // ---- Ringing in
    Column {
        id: incoming
        visible: page.ringing && !page.repliesOpen
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.pageMargin }
        spacing: Theme.margin

        Row {
            width: parent.width
            spacing: Theme.margin
            Button {
                width: (parent.width - parent.spacing) / 2
                height: 64
                accent: true
                text: "atender"
                onClicked: page.phone.accept()
            }
            Button {
                width: (parent.width - parent.spacing) / 2
                height: 64
                text: "ignorar"
                foreground: page.callText
                pressedText: "#000000"
                onClicked: page.phone.hangup()
            }
        }
        Tilt {
            width: parent.width
            height: 48
            visible: page.call.number !== undefined && page.call.number.length > 0
            onClicked: page.repliesOpen = true
            Row {
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10
                Icon { anchors.verticalCenter: parent.verticalCenter; name: "chat"; size: 22; color: page.callText }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: "responder com mensagem"
                    color: page.callText
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontNormal
                }
            }
        }
    }

    // ---- "responder com mensagem": pick a text, it's sent and the call ignored.
    Rectangle {
        visible: page.ringing && page.repliesOpen
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: replyList.height + Theme.margin * 2
        color: Theme.chrome
        Column {
            id: replyList
            y: Theme.margin
            width: parent.width
            Repeater {
                model: page.replies
                delegate: Tilt {
                    id: reply
                    required property string modelData
                    width: replyList.width
                    height: 56
                    onClicked: { page.repliesOpen = false; page.phone.replyWithMessage(reply.modelData) }
                    Text {
                        x: Theme.pageMargin
                        width: parent.width - Theme.pageMargin * 2
                        anchors.verticalCenter: parent.verticalCenter
                        text: reply.modelData
                        elide: Text.ElideRight
                        color: Theme.foreground
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontMedium
                    }
                }
            }
        }
    }

    // ---- In a call: volume, the six buttons (or the keypad), hang up.
    Slider {
        id: volume
        visible: page.talking && page.volumeOpen && !page.keypadOpen
        anchors { left: parent.left; right: parent.right; bottom: buttons.top; margins: Theme.pageMargin }
        from: 0
        to: 1
        thumbColor: "#ffffff"
        value: page.phone ? page.phone.volume : 0
        onMoved: page.phone.changeVolume(value)
    }

    // The slider's own header follows the theme; the call screen is dark.
    Text {
        visible: volume.visible
        anchors { left: volume.left; bottom: volume.top }
        text: "volume"
        color: page.callSubtle
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontSmall
    }

    Grid {
        id: buttons
        visible: page.talking && !page.keypadOpen
        anchors { left: parent.left; right: parent.right; bottom: endCall.top; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin; bottomMargin: Theme.margin }
        columns: 3
        spacing: 6

        CallButton { icon: "speaker_1"; text: "volume"; checked: page.volumeOpen; onClicked: page.volumeOpen = !page.volumeOpen }
        CallButton { icon: "mic_off"; text: "silenciar"; checked: page.phone.muted; onClicked: page.phone.toggleMute() }
        CallButton { icon: "speaker_2"; text: "viva-voz"; checked: page.phone.speaker; onClicked: page.phone.toggleSpeaker() }
        CallButton { icon: "dialpad"; text: "teclado"; onClicked: { page.volumeOpen = false; page.keypadOpen = true } }
        CallButton {
            icon: "call_add"
            text: "adicionar chamada"
            onClicked: page.app.openDialer("")
        }
        CallButton { icon: "pause"; text: "espera"; checked: page.call.state === "held"; onClicked: page.phone.toggleHold() }
    }

    Column {
        id: tonePad
        visible: page.talking && page.keypadOpen
        anchors { left: parent.left; right: parent.right; bottom: endCall.top; leftMargin: Theme.margin; rightMargin: Theme.margin; bottomMargin: Theme.margin }
        spacing: 6

        Text {
            x: Theme.margin
            width: parent.width - Theme.margin * 2
            text: page.tones
            elide: Text.ElideLeft
            color: page.callText
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontExtraLarge
            font.weight: Font.Light
        }
        Keypad {
            width: parent.width
            keyHeight: 64
            showVoicemail: false
            keyColor: "#1f1f1f"
            textColor: page.callText
            lettersColor: page.callSubtle
            onTyped: (key) => page.sendTone(key)
            onHeld: (key) => page.sendTone(key)
        }
        Tilt {
            width: parent.width
            height: 44
            onClicked: page.keypadOpen = false
            Text {
                anchors.centerIn: parent
                text: "ocultar teclado"
                color: page.callText
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontNormal
            }
        }
    }

    Tilt {
        id: endCall
        visible: page.talking
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.pageMargin }
        height: 64
        onClicked: page.phone.hangup()
        Rectangle { anchors.fill: parent; color: endCall.pressed ? "#ff3b2b" : "#e51400" }
        Row {
            anchors.centerIn: parent
            spacing: 12
            Icon { anchors.verticalCenter: parent.verticalCenter; name: "call_end"; size: 28; color: "#ffffff" }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: "encerrar chamada"
                color: "#ffffff"
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontMediumLarge
            }
        }
    }
}
