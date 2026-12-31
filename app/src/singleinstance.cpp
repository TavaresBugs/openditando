#include "singleinstance.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFileInfo>
#include <QLocalSocket>
#include <QTimer>

namespace {

constexpr qint64 kMaxMessageBytes = 512;

bool isPrintableAsciiToken(const QString &s) {
    if (s.size() > 256)
        return false;
    for (QChar ch : s) {
        const ushort u = ch.unicode();
        if (u < 0x21 || u > 0x7e)
            return false;
    }
    return true;
}

} // namespace

SingleInstance::SingleInstance(QObject *parent) : QObject(parent) {
    connect(&m_server, &QLocalServer::newConnection, this, &SingleInstance::handleConnection);
}

SingleInstance::~SingleInstance() {
    close();
}

QString SingleInstance::defaultSocketPath() {
    if (const QString overridePath = qEnvironmentVariable("DITANDO_SOCKET"); !overridePath.isEmpty())
        return overridePath;

    // Hash the home path so tests with a fake HOME never collide with a real session.
    const QByteArray homeHash =
        QCryptographicHash::hash(QDir::homePath().toUtf8(), QCryptographicHash::Sha256).toHex().left(16);

#ifdef Q_OS_WIN
    return QStringLiteral("openditando-") + QString::fromLatin1(homeHash);
#else
    QString dir = qEnvironmentVariable("XDG_RUNTIME_DIR");
    if (dir.isEmpty() || !QFileInfo(dir).isDir() || !QFileInfo(dir).isWritable())
        dir = QDir::tempPath();
    return QDir(dir).filePath(QStringLiteral("openditando-") + QString::fromLatin1(homeHash) + QStringLiteral(".sock"));
#endif
}

bool SingleInstance::isValidPage(const QString &page) {
    return page == QLatin1String("home") || page == QLatin1String("words") || page == QLatin1String("models")
        || page == QLatin1String("languages") || page == QLatin1String("settings");
}

QString SingleInstance::normalizeCliPage(const QString &raw) {
    return isValidPage(raw) ? raw : QStringLiteral("home");
}

QString SingleInstance::sanitizeToken(const QString &raw) {
    const QString trimmed = raw.trimmed();
    return isPrintableAsciiToken(trimmed) ? trimmed : QString();
}

bool SingleInstance::sendActivation(const QString &socketPath, const QString &page, const QString &token) {
    if (socketPath.isEmpty() || !isValidPage(page))
        return false;

    QLocalSocket socket;
    socket.connectToServer(socketPath, QIODevice::ReadWrite);
    if (!socket.waitForConnected(300))
        return false;

    QByteArray payload = page.toUtf8();
    const QString cleanToken = sanitizeToken(token);
    if (!cleanToken.isEmpty()) {
        payload.append('\t');
        payload.append(cleanToken.toUtf8());
    }
    payload.append('\n');

    if (socket.write(payload) != payload.size() || !socket.waitForBytesWritten(300))
        return false;

    // Wait briefly for the primary instance to acknowledge receipt.
    if (socket.waitForReadyRead(500)) {
        const QByteArray reply = socket.readLine(16);
        return reply.startsWith("ok");
    }
    return false;
}

bool SingleInstance::listen(const QString &socketPath) {
    close();
    if (socketPath.isEmpty())
        return false;

    m_server.setSocketOptions(QLocalServer::UserAccessOption);
    if (m_server.listen(socketPath)) {
        m_socketPath = socketPath;
        return true;
    }

    // Recover from a stale socket left behind after a crash.
    if (m_server.serverError() == QAbstractSocket::AddressInUseError) {
        QLocalSocket probe;
        probe.connectToServer(socketPath);
        if (!probe.waitForConnected(200)) {
            QLocalServer::removeServer(socketPath);
            if (m_server.listen(socketPath)) {
                m_socketPath = socketPath;
                return true;
            }
        }
    }
    return false;
}

void SingleInstance::close() {
    if (m_server.isListening())
        m_server.close();
    if (!m_socketPath.isEmpty()) {
        QLocalServer::removeServer(m_socketPath);
        m_socketPath.clear();
    }
}

void SingleInstance::handleConnection() {
    while (QLocalSocket *client = m_server.nextPendingConnection()) {
        auto *buffer = new QByteArray;
        auto *timeout = new QTimer(client);
        timeout->setSingleShot(true);
        timeout->setInterval(1000);
        connect(timeout, &QTimer::timeout, client, &QLocalSocket::disconnectFromServer);
        connect(client, &QLocalSocket::disconnected, client, [client, buffer] {
            delete buffer;
            client->deleteLater();
        });
        connect(client, &QLocalSocket::readyRead, this, [this, client, buffer, timeout] {
            buffer->append(client->read(kMaxMessageBytes - buffer->size()));
            const int nl = buffer->indexOf('\n');
            if (nl < 0 && buffer->size() < kMaxMessageBytes)
                return;

            timeout->stop();
            const QByteArray rawLine = (nl >= 0 ? buffer->left(nl) : *buffer).trimmed();
            const QString line = QString::fromUtf8(rawLine);
            const int sep = line.indexOf(QLatin1Char('\t'));
            const QString page = sep >= 0 ? line.left(sep) : line;
            const QString token = sep >= 0 ? sanitizeToken(line.mid(sep + 1)) : QString();

            if (isValidPage(page)) {
                client->write("ok\n");
                client->flush();
                client->disconnectFromServer();
                emit activated(page, token);
            } else {
                client->write("err\n");
                client->flush();
                client->disconnectFromServer();
            }
        });
        timeout->start();
    }
}
