#pragma once
#include <QtCore/QString>
#include <QtGui/QGuiApplication>

// The Wayland app id the shell sees (it matches it to our .desktop file).
inline void set_desktop_file_name(const QString &name)
{
    QGuiApplication::setDesktopFileName(name);
}
