#include "desktopplatform.h"
#include "microphones.h"

#include <QClipboard>
#include <QDir>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>
#include <QStandardPaths>
#include <algorithm>

namespace {

bool isOffscreenPlatform() {
    return qEnvironmentVariable("QT_QPA_PLATFORM") == QLatin1String("offscreen");
}

QString resolveEnginePath() {
    const QString env = qEnvironmentVariable("DITANDO_ENGINE");
    if (!env.isEmpty())
        return env;
    const QString local = QDir::homePath() + QStringLiteral("/.local/bin/ditando");
    if (QFile::exists(local))
        return local;
    const QString inPath = QStandardPaths::findExecutable(QStringLiteral("ditando"));
    return inPath.isEmpty() ? local : inPath;
}

} // namespace

DesktopPlatform::DesktopPlatform(QObject *parent, const QString &hyprctl, const QString &hyprlandEvents)
    : QObject(parent) {
    const bool liveHyprland =
        hyprctl.isEmpty() && !isOffscreenPlatform() && !qEnvironmentVariableIsEmpty("HYPRLAND_INSTANCE_SIGNATURE");
    m_hyprctl = !hyprctl.isEmpty() ? hyprctl
              : liveHyprland       ? QStandardPaths::findExecutable(QStringLiteral("hyprctl"))
                                   : QString();

    m_animTimeout.setSingleShot(true);
    m_animTimeout.setInterval(500);
    connect(&m_animTimeout, &QTimer::timeout, &m_animProcess, &QProcess::kill);
    connect(&m_animProcess, &QProcess::errorOccurred, this, [this] { m_animTimeout.stop(); });
    connect(&m_animProcess, &QProcess::finished, this, [this](int code, QProcess::ExitStatus status) {
        m_animTimeout.stop();
        if (code == 0 && status == QProcess::NormalExit) {
            const QJsonObject obj = QJsonDocument::fromJson(m_animProcess.readAllStandardOutput()).object();
            bool nextReduce = m_reduceMotion;
            if (obj.contains(QStringLiteral("bool")))
                nextReduce = !obj.value(QStringLiteral("bool")).toBool(true);
            else if (obj.contains(QStringLiteral("int")))
                nextReduce = (obj.value(QStringLiteral("int")).toInt(1) == 0);
            if (nextReduce != m_reduceMotion) {
                m_reduceMotion = nextReduce;
                emit reduceMotionChanged();
            }
        }
        if (m_queryAgain) {
            m_queryAgain = false;
            refreshAnimations();
        }
    });

    const QString events = !hyprlandEvents.isEmpty()
                             ? hyprlandEvents
                             : (liveHyprland ? qEnvironmentVariable("XDG_RUNTIME_DIR") + QStringLiteral("/hypr/")
                                                   + qEnvironmentVariable("HYPRLAND_INSTANCE_SIGNATURE")
                                                   + QStringLiteral("/.socket2.sock")
                                             : QString());

    connect(&m_events, &QLocalSocket::readyRead, this, [this] {
        while (m_events.canReadLine()) {
            if (m_events.readLine().startsWith("configreloaded>>"))
                refreshAnimations();
        }
    });
    connect(&m_events, &QLocalSocket::connected, this, [this] {
        m_reconnect.setInterval(1000);
        refreshAnimations();
    });

    m_reconnect.setSingleShot(true);
    m_reconnect.setInterval(1000);
    connect(&m_events, &QLocalSocket::disconnected, &m_reconnect, qOverload<>(&QTimer::start));
    connect(&m_events, &QLocalSocket::errorOccurred, &m_reconnect, qOverload<>(&QTimer::start));
    connect(&m_reconnect, &QTimer::timeout, this, [this, events] {
        m_reconnect.setInterval(std::min(m_reconnect.interval() * 2, 60000));
        m_events.abort();
        m_events.connectToServer(events, QIODevice::ReadOnly);
    });

    if (!events.isEmpty())
        m_events.connectToServer(events, QIODevice::ReadOnly);
    refreshAnimations();
}

DesktopPlatform::~DesktopPlatform() {
    m_events.disconnect();
    m_animProcess.disconnect();
    if (m_animProcess.state() != QProcess::NotRunning) {
        m_animProcess.kill();
        m_animProcess.waitForFinished(500);
    }
}

QString DesktopPlatform::homePath() const {
    return QDir::homePath();
}

QString DesktopPlatform::enginePath() const {
    return resolveEnginePath();
}

void DesktopPlatform::copyToClipboard(const QString &text) const {
    if (text.isEmpty())
        return;
    // On Wayland what a window copied goes away with the window; wl-copy keeps it.
    const QString wlCopy = QStandardPaths::findExecutable(QStringLiteral("wl-copy"));
    if (qEnvironmentVariableIsSet("WAYLAND_DISPLAY") && !wlCopy.isEmpty()
        && QProcess::startDetached(wlCopy, {QStringLiteral("--"), text}))
        return;
    if (QClipboard *cb = QGuiApplication::clipboard())
        cb->setText(text, QClipboard::Clipboard);
}

void DesktopPlatform::focusWindow(const QString &windowClass) {
    if (m_hyprctl.isEmpty())
        return;
    static const QRegularExpression safeClass(QStringLiteral("^[a-zA-Z0-9._-]+$"));
    if (!safeClass.match(windowClass).hasMatch())
        return;

    // Omarchy's Hyprland uses Lua dispatch; fall back to standard focuswindow if rejected.
    const QString luaExpr = QStringLiteral("hl.dsp.focus({ window = \"class:^%1$\" })").arg(windowClass);
    const QString legacyTarget = QStringLiteral("class:^%1$").arg(windowClass);
    const QString hyprctl = m_hyprctl;

    auto *proc = new QProcess(this);
    connect(proc, &QProcess::finished, this, [this, proc, hyprctl, legacyTarget](int code, QProcess::ExitStatus status) {
        proc->deleteLater();
        if (code == 0 && status == QProcess::NormalExit)
            return;
        auto *fallback = new QProcess(this);
        connect(fallback, &QProcess::finished, fallback, &QObject::deleteLater);
        connect(fallback, &QProcess::errorOccurred, fallback, &QObject::deleteLater);
        fallback->start(hyprctl, {QStringLiteral("dispatch"), QStringLiteral("focuswindow"), legacyTarget});
    });
    connect(proc, &QProcess::errorOccurred, proc, &QObject::deleteLater);
    proc->start(hyprctl, {QStringLiteral("dispatch"), luaExpr});
}

void DesktopPlatform::refreshAnimations() {
    if (m_hyprctl.isEmpty())
        return;
    if (m_animProcess.state() != QProcess::NotRunning) {
        m_queryAgain = true;
        return;
    }
    m_animProcess.start(m_hyprctl, {QStringLiteral("-j"), QStringLiteral("getoption"), QStringLiteral("animations:enabled")});
    m_animTimeout.start();
}

// --- Linux PipeWire microphone discovery ---

Microphones::Microphones(QObject *parent, const QString &pwDumpCommand)
    : QObject(parent),
      m_pwDumpCommand(!pwDumpCommand.isEmpty() ? pwDumpCommand : qEnvironmentVariable("DITANDO_PW_DUMP")) {
    connect(&m_process, &QProcess::finished, this, [this](int code, QProcess::ExitStatus status) {
        const QByteArray out = m_process.readAllStandardOutput();
        if (code == 0 && status == QProcess::NormalExit) {
            setList(m_usingPactl ? parsePactlSourcesJson(out) : parsePwDumpJson(out));
        } else if (!m_usingPactl) {
            const QString pactl = QStandardPaths::findExecutable(QStringLiteral("pactl"));
            if (!pactl.isEmpty()) {
                m_usingPactl = true;
                m_process.start(pactl, {QStringLiteral("-f"), QStringLiteral("json"), QStringLiteral("list"), QStringLiteral("sources")});
                return;
            }
        }
        m_usingPactl = false;
        if (m_pending) {
            m_pending = false;
            refresh();
        }
    });
    connect(&m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError err) {
        if (err != QProcess::FailedToStart)
            return;
        if (!m_usingPactl) {
            const QString pactl = QStandardPaths::findExecutable(QStringLiteral("pactl"));
            if (!pactl.isEmpty()) {
                m_usingPactl = true;
                m_process.start(pactl, {QStringLiteral("-f"), QStringLiteral("json"), QStringLiteral("list"), QStringLiteral("sources")});
                return;
            }
        }
        m_usingPactl = false;
        m_pending = false;
    });
}

Microphones::~Microphones() {
    m_process.disconnect();
    if (m_process.state() != QProcess::NotRunning) {
        m_process.kill();
        m_process.waitForFinished(500);
    }
}

void Microphones::refresh() {
    if (m_process.state() != QProcess::NotRunning) {
        m_pending = true;
        return;
    }
    const QString pwDump = !m_pwDumpCommand.isEmpty() ? m_pwDumpCommand
                                                      : QStandardPaths::findExecutable(QStringLiteral("pw-dump"));
    if (!pwDump.isEmpty()) {
        m_usingPactl = false;
        m_process.start(pwDump, {QStringLiteral("Node")});
        return;
    }
    const QString pactl = QStandardPaths::findExecutable(QStringLiteral("pactl"));
    if (!pactl.isEmpty()) {
        m_usingPactl = true;
        m_process.start(pactl, {QStringLiteral("-f"), QStringLiteral("json"), QStringLiteral("list"), QStringLiteral("sources")});
    }
}
