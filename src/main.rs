mod audio;
mod backend;
mod bridge;
mod clock;
mod contacts;
mod dbus;
mod demo;
mod history;
mod modem;
mod number;
mod people;
mod storage;
mod tracker;
mod view;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    // Lets the shared Theme re-read ~/.config/mosaic/theme.ini (live accent changes).
    // SAFETY: set before any other thread starts.
    unsafe { std::env::set_var("QML_XHR_ALLOW_FILE_READ", "1") };
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(app) = app.as_mut() {
        app.set_application_name(&QString::from("mosaic-phone"));
    }
    bridge::qobject::set_desktop_file_name(&QString::from("org.mosaic.Phone"));
    if let Some(mut engine) = engine.as_mut() {
        engine.as_mut().add_import_path(&QString::from(controls_path().as_str()));
        engine.load(&QUrl::from("qrc:/qt/qml/Mosaic/Phone/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        std::process::exit(app.exec());
    }
}

/// Where the shared `Mosaic.Controls` QML module lives: $MOSAIC_QML_PATH,
/// a mosaic-controls checkout next to this one (development), or the
/// installed copy.
fn controls_path() -> String {
    if let Ok(p) = std::env::var("MOSAIC_QML_PATH") {
        return p;
    }
    let dev = concat!(env!("CARGO_MANIFEST_DIR"), "/../mosaic-controls/qml");
    if std::path::Path::new(dev).join("Mosaic/Controls/qmldir").exists() {
        return dev.to_string();
    }
    "/usr/share/mosaic/qml".to_string()
}
