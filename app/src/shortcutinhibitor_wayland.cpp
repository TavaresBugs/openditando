#include "shortcutinhibitor.h"

#include <QGuiApplication>
#include <qpa/qplatformwindow_p.h>
#include <wayland-client.h>
#include <cstring>

#include "keyboard-shortcuts-inhibit-unstable-v1-client-protocol.h"

struct ShortcutInhibitor::Impl {
    ShortcutInhibitor *owner = nullptr;
    wl_display *display = nullptr;
    wl_registry *registry = nullptr;
    zwp_keyboard_shortcuts_inhibit_manager_v1 *manager = nullptr;
    zwp_keyboard_shortcuts_inhibitor_v1 *inhibitor = nullptr;
    bool registryBound = false;

    static void onRegistryGlobal(void *data,
                                 wl_registry *reg,
                                 uint32_t name,
                                 const char *interface,
                                 uint32_t version) {
        auto *self = static_cast<Impl *>(data);
        if (std::strcmp(interface, zwp_keyboard_shortcuts_inhibit_manager_v1_interface.name) == 0 && !self->manager) {
            self->manager = static_cast<zwp_keyboard_shortcuts_inhibit_manager_v1 *>(
                wl_registry_bind(reg, name, &zwp_keyboard_shortcuts_inhibit_manager_v1_interface, std::min(version, 1u)));
        }
    }

    static void onRegistryGlobalRemove(void *, wl_registry *, uint32_t) {}

    static void onInhibitorActive(void *data, zwp_keyboard_shortcuts_inhibitor_v1 *) {
        auto *self = static_cast<Impl *>(data);
        if (self->owner)
            self->owner->setActive(true);
    }

    static void onInhibitorInactive(void *data, zwp_keyboard_shortcuts_inhibitor_v1 *) {
        auto *self = static_cast<Impl *>(data);
        if (self->owner)
            self->owner->setActive(false);
    }

    void ensureManager(wl_display *dpy) {
        if (!dpy || registryBound)
            return;
        display = dpy;
        registry = wl_display_get_registry(display);
        if (!registry)
            return;
        static const wl_registry_listener regListener = {onRegistryGlobal, onRegistryGlobalRemove};
        wl_registry_add_listener(registry, &regListener, this);
        wl_display_roundtrip(display);
        registryBound = true;
    }

    void releaseInhibitor() {
        if (inhibitor) {
            zwp_keyboard_shortcuts_inhibitor_v1_destroy(inhibitor);
            inhibitor = nullptr;
            if (display)
                wl_display_flush(display);
        }
        if (owner)
            owner->setActive(false);
    }

    ~Impl() {
        releaseInhibitor();
        if (manager)
            zwp_keyboard_shortcuts_inhibit_manager_v1_destroy(manager);
        if (registry)
            wl_registry_destroy(registry);
    }
};

ShortcutInhibitor::ShortcutInhibitor(QObject *parent)
    : QObject(parent), m_impl(std::make_unique<Impl>()) {
    m_impl->owner = this;
}

ShortcutInhibitor::~ShortcutInhibitor() {
    m_impl->owner = nullptr;
    m_impl->releaseInhibitor();
}

void ShortcutInhibitor::setWindow(QQuickWindow *window) {
    if (m_window == window)
        return;
    if (m_window)
        disconnect(m_window, nullptr, this, nullptr);
    m_impl->releaseInhibitor();
    m_window = window;
    if (m_window) {
        connect(m_window, &QWindow::visibleChanged, this, &ShortcutInhibitor::sync);
        connect(m_window, &QObject::destroyed, this, [this] { m_impl->releaseInhibitor(); });
        if (auto *wlWin = m_window->nativeInterface<QNativeInterface::Private::QWaylandWindow>()) {
            connect(wlWin, &QNativeInterface::Private::QWaylandWindow::surfaceCreated, this, &ShortcutInhibitor::sync);
            connect(wlWin, &QNativeInterface::Private::QWaylandWindow::surfaceDestroyed, this, [this] {
                m_impl->releaseInhibitor();
            });
        }
    }
    emit windowChanged();
    sync();
}

void ShortcutInhibitor::setEnabled(bool enabled) {
    if (m_enabled == enabled)
        return;
    m_enabled = enabled;
    emit enabledChanged();
    sync();
}

void ShortcutInhibitor::setActive(bool active) {
    if (m_active == active)
        return;
    m_active = active;
    emit activeChanged();
}

void ShortcutInhibitor::sync() {
    if (!m_enabled || !m_window || !m_window->isVisible()) {
        m_impl->releaseInhibitor();
        return;
    }
    if (m_impl->inhibitor)
        return;

    auto *wlApp = qGuiApp ? qGuiApp->nativeInterface<QNativeInterface::QWaylandApplication>() : nullptr;
    auto *wlWin = m_window->nativeInterface<QNativeInterface::Private::QWaylandWindow>();
    if (!wlApp || !wlWin)
        return;

    wl_display *display = wlApp->display();
    wl_seat *seat = wlApp->lastInputSeat();
    if (!seat)
        seat = wlApp->seat();
    wl_surface *surface = wlWin->surface();
    if (!display || !seat || !surface)
        return;

    m_impl->ensureManager(display);
    if (!m_impl->manager)
        return;

    static const zwp_keyboard_shortcuts_inhibitor_v1_listener inhListener = {
        Impl::onInhibitorActive, Impl::onInhibitorInactive
    };
    m_impl->inhibitor = zwp_keyboard_shortcuts_inhibit_manager_v1_inhibit_shortcuts(m_impl->manager, surface, seat);
    if (m_impl->inhibitor) {
        zwp_keyboard_shortcuts_inhibitor_v1_add_listener(m_impl->inhibitor, &inhListener, m_impl.get());
        wl_display_flush(display);
    }
}
