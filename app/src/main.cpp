#include <QElapsedTimer>
#include <QEvent>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QTextStream>
#include <QTimer>
#include <QUrl>

#include "desktopplatform.h"
#include "microphones.h"
#include "processrunner.h"
#include "shortcutinhibitor.h"
#include "singleinstance.h"
#include "translator.h"
#include "watchedfile.h"

// Follows the window from a screen to another with a different scale.
class PixelRatio : public QObject {
public:
    explicit PixelRatio(QQuickWindow *window) : QObject(window), m_window(window) {
        window->installEventFilter(this);
        update();
    }

private:
    bool eventFilter(QObject *watched, QEvent *event) override {
        if (event->type() == QEvent::DevicePixelRatioChange || event->type() == QEvent::Expose)
            update();
        return QObject::eventFilter(watched, event);
    }
    void update() { m_window->setProperty("pixelRatio", m_window->effectiveDevicePixelRatio()); }

    QQuickWindow *m_window;
};

int main(int argc, char *argv[]) {
    QElapsedTimer startTimer;
    startTimer.start();

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("openditando"));
    app.setApplicationDisplayName(QStringLiteral("OpenDitando"));
    app.setApplicationVersion(QStringLiteral("0.1.0"));
    app.setDesktopFileName(QStringLiteral("openditando"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("openditando"),
                                       QIcon(QStringLiteral(":/qt/qml/OpenDitando/share/openditando.svg"))));
    app.setQuitOnLastWindowClosed(true);

    const QStringList args = app.arguments();
    const QString initialPage = SingleInstance::normalizeCliPage(args.size() > 1 ? args.at(1) : QString());
    const QString screenshotPath = qEnvironmentVariable("OMARCHY_LOOK_SCREENSHOT");
    const bool useSingleInstance = screenshotPath.isEmpty() && !qEnvironmentVariableIsSet("DITANDO_NO_SINGLE_INSTANCE");
    const QString socketPath = SingleInstance::defaultSocketPath();

    if (useSingleInstance) {
        const QString token = qEnvironmentVariable("XDG_ACTIVATION_TOKEN");
        if (SingleInstance::sendActivation(socketPath, initialPage, token))
            return 0;
    }

    SingleInstance singleInstance;
    if (useSingleInstance)
        singleInstance.listen(socketPath);

    qmlRegisterType<WatchedFile>("OpenDitandoCore", 1, 0, "WatchedFile");
    qmlRegisterType<ProcessRunner>("OpenDitandoCore", 1, 0, "ProcessRunner");
    qmlRegisterType<ShortcutInhibitor>("OpenDitandoCore", 1, 0, "ShortcutInhibitor");

    Translator translator;
    DesktopPlatform desktopPlatform;
    Microphones microphones;
    microphones.refresh();

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("appTranslator"), &translator);
    engine.rootContext()->setContextProperty(QStringLiteral("desktopPlatform"), &desktopPlatform);
    engine.rootContext()->setContextProperty(QStringLiteral("microphoneSource"), &microphones);
    engine.rootContext()->setContextProperty(QStringLiteral("appInitialPage"), initialPage);

    engine.load(QUrl(QStringLiteral("qrc:/qt/qml/OpenDitando/src/Main.qml")));
    if (engine.rootObjects().isEmpty())
        return 1;

    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
    if (!window)
        return 1;

    new PixelRatio(window);

    if (qEnvironmentVariableIsSet("DITANDO_FIRST_FRAME_LOG")) {
        auto *logged = new bool(false);
        QObject::connect(window, &QQuickWindow::frameSwapped, window, [startTimer, logged] {
            if (*logged)
                return;
            *logged = true;
            QTextStream(stdout) << "FIRST_FRAME_MS=" << startTimer.elapsed() << "\n";
        });
    }

    QObject::connect(&app, &QGuiApplication::applicationStateChanged, &microphones, [&microphones](Qt::ApplicationState state) {
        if (state == Qt::ApplicationActive)
            microphones.refresh();
    });

    QObject::connect(&singleInstance, &SingleInstance::activated, window, [window, &desktopPlatform](const QString &page, const QString &token) {
        QMetaObject::invokeMethod(window, "activatePage", Q_ARG(QVariant, page));
        if (!token.isEmpty()) {
            qputenv("XDG_ACTIVATION_TOKEN", token.toUtf8());
            window->show();
            window->raise();
            window->requestActivate();
        } else {
            window->show();
            window->raise();
            window->requestActivate();
            desktopPlatform.focusWindow(QStringLiteral("openditando"));
        }
    });

    if (!screenshotPath.isEmpty()) {
        const QStringList size = qEnvironmentVariable("OMARCHY_LOOK_SIZE").split(QLatin1Char('x'));
        if (size.size() == 2)
            window->resize(size.at(0).toInt(), size.at(1).toInt());
        const int delay = qEnvironmentVariableIsSet("OMARCHY_LOOK_DELAY_MS")
                              ? qEnvironmentVariableIntValue("OMARCHY_LOOK_DELAY_MS")
                              : 350;
        QTimer::singleShot(delay, &app, [window, screenshotPath] {
            window->grabWindow().save(screenshotPath);
            QCoreApplication::quit();
        });
    }

    return app.exec();
}
