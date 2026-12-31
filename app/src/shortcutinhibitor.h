#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickWindow>
#include <memory>

// Inhibits compositor global shortcuts ONLY while `enabled` is true (shortcut recording).
// Uses Wayland keyboard-shortcuts-inhibit-unstable-v1 when available, and degrades
// cleanly to a no-op when the protocol or Wayland is not present.
class ShortcutInhibitor : public QObject {
    Q_OBJECT
    Q_PROPERTY(QQuickWindow *window READ window WRITE setWindow NOTIFY windowChanged)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY enabledChanged)
    Q_PROPERTY(bool active READ active NOTIFY activeChanged)

public:
    explicit ShortcutInhibitor(QObject *parent = nullptr);
    ~ShortcutInhibitor() override;

    QQuickWindow *window() const { return m_window; }
    void setWindow(QQuickWindow *window);

    bool enabled() const { return m_enabled; }
    void setEnabled(bool enabled);

    bool active() const { return m_active; }

signals:
    void windowChanged();
    void enabledChanged();
    void activeChanged();

private:
    struct Impl;

    void sync();
    void setActive(bool active);

    QPointer<QQuickWindow> m_window;
    bool m_enabled = false;
    bool m_active = false;
    std::unique_ptr<Impl> m_impl;
};
