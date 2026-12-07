use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let files = [
        "qml/Main.qml",
        "qml/HistoryPage.qml",
        "qml/DialerPage.qml",
        "qml/CallPage.qml",
        "qml/SettingsPage.qml",
        "qml/Keypad.qml",
        "qml/CallButton.qml",
        "qml/ContextMenu.qml",
    ]
    .map(QmlFile::from);
    CxxQtBuilder::new_qml_module(QmlModule::new("Mosaic.Phone").qml_files(files))
        .qt_module("Quick")
        .include_dir("include")
        .file("src/bridge.rs")
        .build();
}
