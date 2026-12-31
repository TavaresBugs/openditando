#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalServer>
#include <QLocalSocket>
#include <QProcess>
#include <QProcessEnvironment>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickWindow>
#include <QSignalSpy>
#include <QTemporaryDir>
#include <QThread>
#include <QtTest>

#include "desktopplatform.h"
#include "microphones.h"
#include "processrunner.h"
#include "shortcutinhibitor.h"
#include "singleinstance.h"
#include "translator.h"
#include "watchedfile.h"

namespace {

bool writeBytes(const QString &path, const QByteArray &data) {
    QDir().mkpath(QFileInfo(path).absolutePath());
    QFile file(path);
    return file.open(QIODevice::WriteOnly) && file.write(data) == data.size();
}

QByteArray readBytes(const QString &path) {
    QFile file(path);
    return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
}

QString makeFakeScript(const QString &path, const QByteArray &script) {
    writeBytes(path, script);
    QFile::setPermissions(path, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    return path;
}

} // namespace

class OpenDitandoTests : public QObject {
    Q_OBJECT

private slots:
    void initTestCase() {
        qmlRegisterType<WatchedFile>("OpenDitandoCore", 1, 0, "WatchedFile");
        qmlRegisterType<ProcessRunner>("OpenDitandoCore", 1, 0, "ProcessRunner");
        qmlRegisterType<ShortcutInhibitor>("OpenDitandoCore", 1, 0, "ShortcutInhibitor");
    }

    void singleInstanceCliAndSocketValidation() {
        QCOMPARE(SingleInstance::normalizeCliPage(QString()), QStringLiteral("home"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("home")), QStringLiteral("home"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("words")), QStringLiteral("words"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("models")), QStringLiteral("models"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("languages")), QStringLiteral("languages"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("settings")), QStringLiteral("settings"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("unknown")), QStringLiteral("home"));
        QCOMPARE(SingleInstance::normalizeCliPage(QStringLiteral("../evil")), QStringLiteral("home"));

        QTemporaryDir dir;
        const QString sock = dir.filePath(QStringLiteral("openditando-test.sock"));
        SingleInstance server;
        QVERIFY(server.listen(sock));

        QSignalSpy spy(&server, &SingleInstance::activated);

        // Valid activation via helper API with XDG_ACTIVATION_TOKEN (from another thread so server event loop runs).
        bool sentOk = false;
        QThread *clientThread = QThread::create([&] {
            sentOk = SingleInstance::sendActivation(sock, QStringLiteral("settings"), QStringLiteral("tok-abc-123"));
        });
        clientThread->start();
        QTRY_COMPARE(spy.count(), 1);
        QVERIFY(clientThread->wait(2000));
        delete clientThread;
        QVERIFY(sentOk);
        QCOMPARE(spy.at(0).at(0).toString(), QStringLiteral("settings"));
        QCOMPARE(spy.at(0).at(1).toString(), QStringLiteral("tok-abc-123"));

        // Invalid texts on the raw socket must be rejected and emit nothing.
        const QByteArrayList badPayloads = {
            "unknown\n",
            "../etc/passwd\n",
            "HOME\n",
            "settings;id\n",
            "\n",
        };
        for (const QByteArray &payload : badPayloads) {
            QByteArray reply;
            QThread *badThread = QThread::create([&] {
                QLocalSocket raw;
                raw.connectToServer(sock, QIODevice::ReadWrite);
                if (raw.waitForConnected(500)) {
                    raw.write(payload);
                    raw.waitForBytesWritten(500);
                    if (raw.waitForReadyRead(500))
                        reply = raw.readLine(16);
                    raw.disconnectFromServer();
                }
            });
            badThread->start();
            QTRY_VERIFY(badThread->isFinished());
            delete badThread;
            QCOMPARE(reply, QByteArray("err\n"));
        }
        QTest::qWait(80);
        QCOMPARE(spy.count(), 1);

        // Real second process hands off CLI page + XDG_ACTIVATION_TOKEN and exits 0.
        QProcess second;
        QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
        env.insert(QStringLiteral("HOME"), dir.path());
        env.insert(QStringLiteral("DITANDO_SOCKET"), sock);
        env.insert(QStringLiteral("XDG_ACTIVATION_TOKEN"), QStringLiteral("xdg-tok-99"));
        env.insert(QStringLiteral("QT_QPA_PLATFORM"), QStringLiteral("offscreen"));
        env.remove(QStringLiteral("WAYLAND_DISPLAY"));
        second.setProcessEnvironment(env);
        second.start(QStringLiteral(OPENDITANDO_APP_PATH), {QStringLiteral("languages")});
        QTRY_VERIFY_WITH_TIMEOUT(second.state() == QProcess::NotRunning, 5000);
        QCOMPARE(second.exitStatus(), QProcess::NormalExit);
        QCOMPARE(second.exitCode(), 0);
        QTRY_COMPARE(spy.count(), 2);
        QCOMPARE(spy.at(1).at(0).toString(), QStringLiteral("languages"));
        QCOMPARE(spy.at(1).at(1).toString(), QStringLiteral("xdg-tok-99"));
    }

    void watchedFileOwnerOnlyAndAtomicWatch() {
        QTemporaryDir dir;
        const QString path = dir.filePath(QStringLiteral("nested/state/history.json"));
        WatchedFile watcher(path, true);
        QVERIFY(!watcher.exists());

        QSignalSpy changedSpy(&watcher, &WatchedFile::changed);

        // External write creates missing parent directory and file.
        WatchedFile writer(path, true);
        QVERIFY(writer.writeAtomic(QStringLiteral("[{\"text\":\"oi\",\"at\":1000}]")));

        // Owner-only file permissions (0600).
        const QFileDevice::Permissions perms = QFileInfo(path).permissions();
        QVERIFY(perms & QFileDevice::ReadOwner);
        QVERIFY(perms & QFileDevice::WriteOwner);
        QVERIFY(!(perms & QFileDevice::ReadGroup));
        QVERIFY(!(perms & QFileDevice::WriteGroup));
        QVERIFY(!(perms & QFileDevice::ReadOther));
        QVERIFY(!(perms & QFileDevice::WriteOther));

        QTRY_VERIFY(changedSpy.count() >= 1);
        QCOMPARE(watcher.text(), QStringLiteral("[{\"text\":\"oi\",\"at\":1000}]"));
        QVERIFY(watcher.exists());
    }

    // The history does this when an entry expires while another is being removed.
    void whoHearsAChangeMayWriteAgain() {
        QTemporaryDir dir;
        WatchedFile file(dir.filePath(QStringLiteral("list.json")));
        connect(&file, &WatchedFile::changed, this, [&file] {
            if (file.text() == QStringLiteral("first"))
                file.updateWith([](const QString &) { return std::optional<QString>(QStringLiteral("second")); });
        });
        QVERIFY(file.updateWith([](const QString &) { return std::optional<QString>(QStringLiteral("first")); }));
        QCOMPARE(file.text(), QStringLiteral("second"));
        QVERIFY(file.writeAtomic(QStringLiteral("first")));
        QCOMPARE(file.text(), QStringLiteral("second"));
    }

    void twoProcess200AlternatedWritesNothingLost() {
        QTemporaryDir dir;
        const QString historyPath = dir.filePath(QStringLiteral(".local/state/ditando/history.json"));
        WatchedFile parentFile(historyPath, true);
        QVERIFY(parentFile.writeAtomic(QStringLiteral("[]")));

        // Phase A: 100 appends from child process + 100 appends from parent process = 200 concurrent writes.
        QProcess child;
        child.start(QStringLiteral(CONCURRENCY_HELPER_PATH),
                    {QStringLiteral("append"), historyPath, QStringLiteral("child"), QStringLiteral("100"),
                     QStringLiteral("200000")});
        QVERIFY(child.waitForStarted(3000));

        for (int i = 0; i < 100; ++i) {
            const QString text = QStringLiteral("parent-%1").arg(i);
            const qint64 at = 100000 + i;
            QVERIFY(parentFile.updateWith([&](const QString &raw) -> std::optional<QString> {
                QJsonArray arr = QJsonDocument::fromJson(raw.toUtf8()).array();
                QJsonObject entry;
                entry.insert(QStringLiteral("text"), text);
                entry.insert(QStringLiteral("at"), at);
                entry.insert(QStringLiteral("seconds"), 2.0);
                arr.prepend(entry);
                return QString::fromUtf8(QJsonDocument(arr).toJson(QJsonDocument::Compact));
            }));
            if ((i % 5) == 0)
                QThread::msleep(1);
        }

        QVERIFY(child.waitForFinished(15000));
        QCOMPARE(child.exitCode(), 0);

        const QJsonArray combined = QJsonDocument::fromJson(readBytes(historyPath)).array();
        QCOMPARE(combined.size(), 200);
        QSet<QString> seen;
        for (const QJsonValue &val : combined)
            seen.insert(val.toObject().value(QStringLiteral("text")).toString());
        for (int i = 0; i < 100; ++i) {
            QVERIFY(seen.contains(QStringLiteral("parent-%1").arg(i)));
            QVERIFY(seen.contains(QStringLiteral("child-%1").arg(i)));
        }

        // Permissions must remain owner-only after 200 atomic renames.
        const QFileDevice::Permissions perms = QFileInfo(historyPath).permissions();
        QVERIFY(!(perms & (QFileDevice::ReadGroup | QFileDevice::WriteGroup | QFileDevice::ReadOther | QFileDevice::WriteOther)));

        // Phase B: 100 removes by {at, text} from child + 100 new appends from parent = 200 more concurrent writes.
        QProcess remover;
        remover.start(QStringLiteral(CONCURRENCY_HELPER_PATH),
                      {QStringLiteral("remove"), historyPath, QStringLiteral("child"), QStringLiteral("100"),
                       QStringLiteral("200000")});
        QVERIFY(remover.waitForStarted(3000));

        for (int i = 0; i < 100; ++i) {
            const QString text = QStringLiteral("keep-%1").arg(i);
            const qint64 at = 300000 + i;
            QVERIFY(parentFile.updateWith([&](const QString &raw) -> std::optional<QString> {
                QJsonArray arr = QJsonDocument::fromJson(raw.toUtf8()).array();
                QJsonObject entry;
                entry.insert(QStringLiteral("text"), text);
                entry.insert(QStringLiteral("at"), at);
                arr.prepend(entry);
                return QString::fromUtf8(QJsonDocument(arr).toJson(QJsonDocument::Compact));
            }));
            if ((i % 5) == 0)
                QThread::msleep(1);
        }

        QVERIFY(remover.waitForFinished(15000));
        QCOMPARE(remover.exitCode(), 0);

        const QJsonArray afterRemove = QJsonDocument::fromJson(readBytes(historyPath)).array();
        QCOMPARE(afterRemove.size(), 200);
        QSet<QString> seenAfter;
        for (const QJsonValue &val : afterRemove)
            seenAfter.insert(val.toObject().value(QStringLiteral("text")).toString());
        for (int i = 0; i < 100; ++i) {
            QVERIFY(seenAfter.contains(QStringLiteral("parent-%1").arg(i)));
            QVERIFY(seenAfter.contains(QStringLiteral("keep-%1").arg(i)));
            QVERIFY(!seenAfter.contains(QStringLiteral("child-%1").arg(i)));
        }
    }

    void microphonesParsesPipeWireNodes() {
        QTemporaryDir dir;
        const QString jsonFile = dir.filePath(QStringLiteral("pw.json"));
        QVERIFY(writeBytes(jsonFile,
            "["
            "{\"type\":\"PipeWire:Interface:Node\",\"info\":{\"props\":{\"media.class\":\"Audio/Sink\",\"node.name\":\"alsa_output.spk\",\"node.description\":\"Speakers\"}}},"
            "{\"type\":\"PipeWire:Interface:Node\",\"info\":{\"props\":{\"media.class\":\"Stream/Input/Audio\",\"node.name\":\"pw-record\",\"node.description\":\"Stream\"}}},"
            "{\"type\":\"PipeWire:Interface:Node\",\"info\":{\"props\":{\"media.class\":\"Audio/Source\",\"node.name\":\"alsa_input.usb-shure-mv7\",\"node.description\":\"Shure MV7\"}}},"
            "{\"type\":\"PipeWire:Interface:Node\",\"info\":{\"props\":{\"media.class\":\"Audio/Source/Virtual\",\"node.name\":\"virt_mic\",\"device.description\":\"Virtual Mic\"}}}"
            "]"));
        const QString fakePwDump = makeFakeScript(
            dir.filePath(QStringLiteral("pw-dump")),
            "#!/bin/bash\ncat '" + jsonFile.toUtf8() + "'\n");

        Microphones mics(nullptr, fakePwDump);
        mics.refresh();
        QTRY_COMPARE(mics.list().size(), 2);
        QCOMPARE(mics.list().at(0).toMap().value(QStringLiteral("name")).toString(),
                 QStringLiteral("alsa_input.usb-shure-mv7"));
        QCOMPARE(mics.list().at(0).toMap().value(QStringLiteral("description")).toString(),
                 QStringLiteral("Shure MV7"));
        QCOMPARE(mics.list().at(1).toMap().value(QStringLiteral("name")).toString(),
                 QStringLiteral("virt_mic"));
        QCOMPARE(mics.list().at(1).toMap().value(QStringLiteral("description")).toString(),
                 QStringLiteral("Virtual Mic"));
    }

    void translatorFollowsOmarchyAndSystemFallback() {
        QTemporaryDir dir;
        const QString langFile = dir.filePath(QStringLiteral("omarchy/language"));

        // Without Omarchy file: falls back to system language.
        Translator trSystem(langFile, QStringLiteral(":/qt/qml/OpenDitando/i18n"), QStringLiteral("pt_BR.UTF-8"));
        QCOMPARE(trSystem.language(), QStringLiteral("pt-BR"));
        QCOMPARE(trSystem.t(QStringLiteral("nav.settings")), QStringLiteral("Configurações"));

        // Creating Omarchy language file switches live to English.
        QVERIFY(writeBytes(langFile, "en\n"));
        QTRY_COMPARE(trSystem.language(), QStringLiteral("en"));
        QCOMPARE(trSystem.t(QStringLiteral("nav.settings")), QStringLiteral("Settings"));

        // Switching back to pt-BR updates live again.
        QVERIFY(writeBytes(langFile, "pt-BR\n"));
        QTRY_COMPARE(trSystem.language(), QStringLiteral("pt-BR"));
        QCOMPARE(trSystem.t(QStringLiteral("nav.settings")), QStringLiteral("Configurações"));
    }

    void hyprlandAnimationsFollowConfigReload() {
        QTemporaryDir dir;
        const QString responseFile = dir.filePath(QStringLiteral("resp.json"));
        QVERIFY(writeBytes(responseFile, "{\"option\":\"animations:enabled\",\"bool\":true,\"set\":true}\n"));
        const QString fakeHyprctl = makeFakeScript(
            dir.filePath(QStringLiteral("hyprctl")),
            "#!/bin/bash\ncat '" + responseFile.toUtf8() + "'\n");

        QLocalServer events;
        QVERIFY(events.listen(dir.filePath(QStringLiteral("socket2.sock"))));

        DesktopPlatform platform(nullptr, fakeHyprctl, events.fullServerName());
        QTRY_VERIFY(events.hasPendingConnections());
        QLocalSocket *hypr = events.nextPendingConnection();
        QVERIFY(!platform.reduceMotion());

        QVERIFY(writeBytes(responseFile, "{\"option\":\"animations:enabled\",\"bool\":false,\"set\":true}\n"));
        hypr->write("configreloaded>>\n");
        hypr->flush();
        QTRY_VERIFY(platform.reduceMotion());
    }

    void mainWindowSettingsRoundTripAndExternalModelWatch() {
        QTemporaryDir fakeHome;
        const QByteArray prevHome = qgetenv("HOME");
        const QByteArray prevEngine = qgetenv("DITANDO_ENGINE");
        const QByteArray prevModelsDir = qgetenv("DITANDO_MODELS_DIR");
        const QByteArray prevXdgConfig = qgetenv("XDG_CONFIG_HOME");
        const QByteArray prevXdgData = qgetenv("XDG_DATA_HOME");

        const QString labEngine =
            QStringLiteral("/home/jhontavares/.config/orca/chat-scratch/9080d89cfeae7ce83fc17da964a0f7db/obra/lab/app/bin/ditando");
        QVERIFY2(QFileInfo::exists(labEngine), "Lab engine binary must exist for integration test");

        qputenv("HOME", fakeHome.path().toUtf8());
        qputenv("XDG_CONFIG_HOME", (fakeHome.path() + QStringLiteral("/.config")).toUtf8());
        qputenv("XDG_DATA_HOME", (fakeHome.path() + QStringLiteral("/.local/share")).toUtf8());
        qputenv("DITANDO_ENGINE", labEngine.toUtf8());
        qputenv("DITANDO_MODELS_DIR", (fakeHome.path() + QStringLiteral("/.local/share/ditando/models")).toUtf8());

        auto restoreEnv = qScopeGuard([&] {
            if (prevHome.isNull()) qunsetenv("HOME"); else qputenv("HOME", prevHome);
            if (prevEngine.isNull()) qunsetenv("DITANDO_ENGINE"); else qputenv("DITANDO_ENGINE", prevEngine);
            if (prevModelsDir.isNull()) qunsetenv("DITANDO_MODELS_DIR"); else qputenv("DITANDO_MODELS_DIR", prevModelsDir);
            if (prevXdgConfig.isNull()) qunsetenv("XDG_CONFIG_HOME"); else qputenv("XDG_CONFIG_HOME", prevXdgConfig);
            if (prevXdgData.isNull()) qunsetenv("XDG_DATA_HOME"); else qputenv("XDG_DATA_HOME", prevXdgData);
        });

        // Pre-seed settings.json with unknown keys + history.json with 2 entries + Omarchy pt-BR language.
        const QString settingsPath = fakeHome.filePath(QStringLiteral(".config/ditando/settings.json"));
        const QString historyPath = fakeHome.filePath(QStringLiteral(".local/state/ditando/history.json"));
        const QString langPath = fakeHome.filePath(QStringLiteral(".config/omarchy/language"));
        QVERIFY(writeBytes(langPath, "pt-BR\n"));
        QVERIFY(writeBytes(settingsPath,
            "{\n"
            "  \"on\": true,\n"
            "  \"live\": true,\n"
            "  \"edge\": \"bottom\",\n"
            "  \"languages\": [\"pt\", \"en\"],\n"
            "  \"unknownFlag\": true,\n"
            "  \"unknownNested\": { \"version\": 7, \"tags\": [\"a\", \"b\"] }\n"
            "}\n"));
        const qint64 now = QDateTime::currentMSecsSinceEpoch();
        QVERIFY(writeBytes(historyPath, QStringLiteral(
            "[{\"text\":\"primeira frase\",\"at\":%1,\"seconds\":3.2},{\"text\":\"segunda frase\",\"at\":%2,\"seconds\":4.1}]")
            .arg(now - 1000).arg(now - 5000).toUtf8()));

        Translator translator(langPath, QStringLiteral(":/qt/qml/OpenDitando/i18n"));
        DesktopPlatform platform;
        Microphones microphones(nullptr, QStringLiteral("/nonexistent-pw-dump"));

        QQmlApplicationEngine engine;
        QStringList warnings;
        connect(&engine, &QQmlEngine::warnings, this, [&](const QList<QQmlError> &errors) {
            for (const QQmlError &err : errors)
                warnings << err.toString();
        });

        engine.rootContext()->setContextProperty(QStringLiteral("appTranslator"), &translator);
        engine.rootContext()->setContextProperty(QStringLiteral("desktopPlatform"), &platform);
        engine.rootContext()->setContextProperty(QStringLiteral("microphoneSource"), &microphones);
        engine.rootContext()->setContextProperty(QStringLiteral("appInitialPage"), QStringLiteral("home"));

        engine.load(QUrl(QStringLiteral("qrc:/qt/qml/OpenDitando/src/Main.qml")));
        QVERIFY2(!engine.rootObjects().isEmpty(), qPrintable(warnings.join('\n')));

        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().constFirst());
        QVERIFY(window);
        QCOMPARE(window->width(), 1100);
        QCOMPARE(window->height(), 720);
        QCOMPARE(window->minimumWidth(), 760);
        QCOMPARE(window->minimumHeight(), 520);
        QCOMPARE(window->color(), QColor("#0d0d0f"));
        QCOMPARE(window->title(), QStringLiteral("OpenDitando"));

        QObject *service = window->findChild<QObject *>(QStringLiteral("appService"));
        QVERIFY(service);
        QCOMPARE(service->property("engine").toString(), labEngine);

        // Packs loaded from real `ditando packs`.
        QTRY_VERIFY_WITH_TIMEOUT(service->property("packs").toList().size() > 0, 5000);

        // Settings round-trip keeps unknown keys.
        QMetaObject::invokeMethod(service, "setOn", Q_ARG(QVariant, false));
        QMetaObject::invokeMethod(service, "setLive", Q_ARG(QVariant, false));
        QMetaObject::invokeMethod(service, "setEdge", Q_ARG(QVariant, QStringLiteral("top")));
        QMetaObject::invokeMethod(service, "setMicrophone", Q_ARG(QVariant, QStringLiteral("alsa_input.usb-mic")));
        QMetaObject::invokeMethod(service, "setSaveHistory", Q_ARG(QVariant, false));
        QMetaObject::invokeMethod(service, "setHistoryRetention", Q_ARG(QVariant, QStringLiteral("1m")), Q_ARG(QVariant, now));
        QMetaObject::invokeMethod(service, "setLanguage", Q_ARG(QVariant, QStringLiteral("es")), Q_ARG(QVariant, true));

        const QJsonObject saved = QJsonDocument::fromJson(readBytes(settingsPath)).object();
        QCOMPARE(saved.value(QStringLiteral("on")).toBool(true), false);
        QCOMPARE(saved.value(QStringLiteral("live")).toBool(true), false);
        QCOMPARE(saved.value(QStringLiteral("edge")).toString(), QStringLiteral("top"));
        QCOMPARE(saved.value(QStringLiteral("microphone")).toString(), QStringLiteral("alsa_input.usb-mic"));
        QCOMPARE(saved.value(QStringLiteral("saveHistory")).toBool(true), false);
        QCOMPARE(saved.value(QStringLiteral("historyRetention")).toString(), QStringLiteral("1m"));
        QCOMPARE(saved.value(QStringLiteral("unknownFlag")).toBool(false), true);
        QCOMPARE(saved.value(QStringLiteral("unknownNested")).toObject().value(QStringLiteral("version")).toInt(), 7);

        // removeHistory({ at, text }) removes exact entry, not by index.
        QVariantMap targetEntry;
        targetEntry.insert(QStringLiteral("at"), now - 5000);
        targetEntry.insert(QStringLiteral("text"), QStringLiteral("segunda frase"));
        QMetaObject::invokeMethod(service, "removeHistory", Q_ARG(QVariant, targetEntry));
        const QJsonArray remaining = QJsonDocument::fromJson(readBytes(historyPath)).array();
        QCOMPARE(remaining.size(), 1);
        QCOMPARE(remaining.at(0).toObject().value(QStringLiteral("text")).toString(), QStringLiteral("primeira frase"));

        // External agent drops a model JSON into ~/.config/ditando/models: open window refreshes live!
        const QString extModelFile = fakeHome.filePath(QStringLiteral(".config/ditando/models/agent-model.json"));
        QVERIFY(writeBytes(extModelFile, "{\"name\":\"Agent Whisper\",\"run\":\"http://127.0.0.1:8000\",\"model\":\"whisper-1\"}"));
        auto hasAgentModel = [&]() {
            const QVariantList models = service->property("models").toList();
            for (const QVariant &v : models) {
                if (v.toMap().value(QStringLiteral("id")).toString() == QStringLiteral("agent-model"))
                    return true;
            }
            return false;
        };
        QTRY_VERIFY_WITH_TIMEOUT(hasAgentModel(), 5000);

        // Removing the model file externally also updates the open window live!
        QVERIFY(QFile::remove(extModelFile));
        QTRY_VERIFY_WITH_TIMEOUT(!hasAgentModel(), 5000);

        // Navigate across every page with zero QML warnings or binding loops.
        for (const QString &page : {QStringLiteral("words"), QStringLiteral("models"),
                                    QStringLiteral("languages"), QStringLiteral("settings"), QStringLiteral("home")}) {
            QMetaObject::invokeMethod(window, "activatePage", Q_ARG(QVariant, page));
            QTest::qWait(40);
        }

        QVERIFY2(warnings.isEmpty(), qPrintable(QStringLiteral("QML warnings:\n") + warnings.join('\n')));
    }
};

QTEST_MAIN(OpenDitandoTests)
#include "openditando_tests.moc"
