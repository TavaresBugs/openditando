#include "desktopplatform.h"
#include "microphones.h"

#include <QClipboard>
#include <QDir>
#include <QGuiApplication>
#include <QStandardPaths>

DesktopPlatform::DesktopPlatform(QObject *parent, const QString &, const QString &)
    : QObject(parent) {}

DesktopPlatform::~DesktopPlatform() = default;

QString DesktopPlatform::homePath() const {
    return QDir::homePath();
}

QString DesktopPlatform::enginePath() const {
    const QString env = qEnvironmentVariable("DITANDO_ENGINE");
    if (!env.isEmpty())
        return env;
    const QString inPath = QStandardPaths::findExecutable(QStringLiteral("ditando"));
    return inPath.isEmpty() ? QDir::homePath() + QStringLiteral("/.local/bin/ditando") : inPath;
}

void DesktopPlatform::copyToClipboard(const QString &text) const {
    if (text.isEmpty())
        return;
    if (QClipboard *cb = QGuiApplication::clipboard())
        cb->setText(text, QClipboard::Clipboard);
}

void DesktopPlatform::focusWindow(const QString &) {}

void DesktopPlatform::refreshAnimations() {}

Microphones::Microphones(QObject *parent, const QString &) : QObject(parent) {}

Microphones::~Microphones() = default;

void Microphones::refresh() {}
