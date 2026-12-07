# mosaic-phone

The phone app of **Mosaic**, a Linux phone shell with the look of Windows Phone 8.1 / 10 Mobile: the "histórico" call history, the keypad, and the incoming and in-call screens.

| Histórico | Teclado | Em chamada | Chamada recebida |
|---|---|---|---|
| ![Histórico](docs/screenshots/history.png) | ![Teclado](docs/screenshots/dialer.png) | ![Em chamada](docs/screenshots/call.png) | ![Chamada recebida](docs/screenshots/incoming.png) |

(Screenshots use demo data: `MOSAIC_PHONE_DEMO=1 cargo run -- --screenshots=docs/screenshots`.)

## What works

- **Histórico**, newest first: name (or number) in large type, and under it an arrow (in, out) with the phone type and time ("celular, 14:32", "ontem", the weekday, or the date). Missed calls have the arrow and that line in the accent colour. Consecutive calls from the same number and of the same kind are one entry ("Ana Souza (2)"). Tap an entry to call back.
- **Press and hold** an entry: a menu swings down from the top (the list recedes behind it) with "excluir item", "copiar número" and, for numbers that aren't a contact, "salvar no contato".
- **AppBar**: "correio de voz", "teclado", "pessoas", "localizar" (filters the history by name or number); menu: "excluir tudo", "configurações".
- **Keypad**: the number in large light type, flat dark keys with the letters beside the digit (accent while pressed), hold 0 for "+", hold 1 for voicemail, backspace (hold to clear), "salvar" and a wide accent "chamar". "chamar" with nothing typed brings back the last number called.
- **Incoming call**: full screen on the accent colour darkened (or the contact's picture), the name in large light type, "atender" / "ignorar", and "responder com mensagem" with a few ready texts (the SMS is sent and the call turned down).
- **In a call**: name, phone type and number, time talking; "volume" (a slider), "silenciar", "viva-voz", "teclado" (DTMF tones), "adicionar chamada", "espera"; the red "encerrar chamada". When the call ends the screen says "chamada encerrada" and closes. Leaving the call screen during a call shows an accent bar at the top to go back to it.
- **Configurações**: the voicemail number (the modem doesn't report it), kept in `~/.config/mosaic/phone.ini`.
- Back closes the open menu, search, keypad or AppBar before leaving the page.

## How it talks to the modem

Through ModemManager on the system bus, `org.freedesktop.ModemManager1.Modem.Voice` of the first modem that has it:

- Calling: `Voice.CreateCall({"number": …})` and `Call.Start()` (a call that fails to start is deleted).
- Answering: `Call.Accept()`; a call waiting behind another one: `Voice.HoldAndAccept()`, which is also "espera". Hanging up and "ignorar": `Call.Hangup()`. Keypad during a call: `Call.SendDtmf()`.
- The app listens to `CallAdded`, `CallDeleted` and `StateChanged` (a match rule on `/org/freedesktop/ModemManager1`) and reads `Voice.ListCalls()` with each call's `State`, `Direction` and `Number`; it also reads them every 3 s (every second during a call) in case a signal is missed.
- Ended calls are written to the history and then removed from the modem with `Voice.DeleteCall()`.
- "responder com mensagem" sends the SMS like the Messaging app: `Messaging.Create({number, text})` and `Sms.Send()`.

Call audio goes through [callaudiod](https://gitlab.com/mobian1/callaudiod) on the session bus (`org.mobian_project.CallAudio`: `SelectMode` when a call starts and ends, `EnableSpeaker` for "viva-voz", `MuteMic` for "silenciar"). Without callaudiod, "silenciar" mutes the default microphone with `wpctl`. The volume slider uses `wpctl set-volume @DEFAULT_AUDIO_SINK@`, like the shell.

Incoming calls show only while the app is running; the shell does not start it on `CallAdded` yet.

## Files

- History: `~/.local/share/mosaic/calls.json`

  ```json
  {"version":1,"calls":[{"number":"+5567991234567","direction":"in","missed":true,"start":1796668320,"duration":0}]}
  ```

  `direction` is `"in"` or `"out"`, `start` is Unix seconds, `duration` is the seconds talking (0 when not answered).

- Contacts: read from `~/.local/share/mosaic/contacts.json`, which belongs to the People app (`org.mosaic.People`); this app never writes it and re-reads it when it changes. Numbers are compared by their last 8 to 11 digits, so "+55 67 99123-4567", "(67) 99123-4567" and "991234567" are the same line; numbers shorter than 8 digits must match exactly.

## Opening People

"pessoas" and "salvar" / "salvar no contato" run

```sh
gtk-launch org.mosaic.People [tel:<number>] || mosaic-people [tel:<number>]
```

so People opens inside the shell (it inherits the app's `WAYLAND_DISPLAY`). The number to save goes along as a `tel:` URI argument.

Part of Mosaic, see [mosaic-shell](https://github.com/mateusseiboth/mosaic-shell), [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls), [mosaic-messaging](https://github.com/mateusseiboth/mosaic-messaging) and [mosaic-settings](https://github.com/mateusseiboth/mosaic-settings).

## Building

Needs Rust, Qt 6 (Base, Declarative) and [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls) next to this repository:

```sh
git clone https://github.com/mateusseiboth/mosaic-controls
git clone https://github.com/mateusseiboth/mosaic-phone
cd mosaic-phone
cargo run                        # real modem
MOSAIC_PHONE_DEMO=1 cargo run    # made-up history and contacts, a pretend modem; nothing is saved
cargo test                       # history file, number matching, times, call states
```

In demo mode a call is answered after about three seconds of ringing.

Install `target/release/mosaic-phone` in `PATH` and `dist/org.mosaic.Phone.desktop` in `/usr/share/applications`.

## Not affiliated with Microsoft

Independent project inspired by the Windows Phone design; not affiliated with or endorsed by Microsoft. Windows Phone is a trademark of Microsoft Corporation.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
