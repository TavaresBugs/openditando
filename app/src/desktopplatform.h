#pragma once

#include <QLocalSocket>
#include <QObject>
#include <QProcess>
#include <QString>
#include <QTimer>

// Cross-platform desktop integration: paths, clipboard, motion preference, and
// compositor window focusing. Linux/Hyprland specifics live in platform_linux.cpp.
class DesktopPlatform : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool reduceMotion READ reduceMotion NOTIFY reduceMotionChanged)
    Q_PROPERTY(QString homePath READ homePath CONSTANT)
    Q_PROPERTY(QString enginePath READ enginePath CONSTANT)
    Q_PROPERTY(bool hyprlandActive READ hyprlandActive CONSTANT)
    Q_PROPERTY(QString hyprctlPath READ hyprctlPath CONSTANT)

public:
    explicit DesktopPlatform(QObject *parent = nullptr,
                             const QString &hyprctl = {},
                             const QString &hyprlandEvents = {});
    ~DesktopPlatform() override;

    bool reduceMotion() const { return m_reduceMotion; }
    QString homePath() const;
    QString enginePath() const;
    bool hyprlandActive() const { return !m_hyprctl.isEmpty(); }
    QString hyprctlPath() const { return m_hyprctl; }

    Q_INVOKABLE void copyToClipboard(const QString &text) const;
    Q_INVOKABLE void focusWindow(const QString &windowClass);

signals:
    void reduceMotionChanged();

private:
    void refreshAnimations();

    QString m_hyprctl;
    bool m_reduceMotion = false;
    bool m_queryAgain = false;
    QProcess m_animProcess;
    QTimer m_animTimeout;
    QLocalSocket m_events;
    QTimer m_reconnect;
};
