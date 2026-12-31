#include "shortcutinhibitor.h"

struct ShortcutInhibitor::Impl {};

ShortcutInhibitor::ShortcutInhibitor(QObject *parent)
    : QObject(parent), m_impl(std::make_unique<Impl>()) {}

ShortcutInhibitor::~ShortcutInhibitor() = default;

void ShortcutInhibitor::setWindow(QQuickWindow *window) {
    if (m_window == window)
        return;
    m_window = window;
    emit windowChanged();
}

void ShortcutInhibitor::setEnabled(bool enabled) {
    if (m_enabled == enabled)
        return;
    m_enabled = enabled;
    emit enabledChanged();
}

void ShortcutInhibitor::setActive(bool active) {
    if (m_active == active)
        return;
    m_active = active;
    emit activeChanged();
}

void ShortcutInhibitor::sync() {}
