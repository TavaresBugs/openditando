#pragma once

#include <QLocalServer>
#include <QObject>
#include <QString>

// Keeps one OpenDitando window per user home and forwards CLI page activations
// (and optional XDG_ACTIVATION_TOKEN) to the running instance.
class SingleInstance : public QObject {
    Q_OBJECT

public:
    explicit SingleInstance(QObject *parent = nullptr);
    ~SingleInstance() override;

    static QString defaultSocketPath();
    static bool isValidPage(const QString &page);
    static QString normalizeCliPage(const QString &raw);
    static QString sanitizeToken(const QString &raw);

    // Attempts to hand off an activation to an already-running instance.
    static bool sendActivation(const QString &socketPath, const QString &page, const QString &token = {});

    bool listen(const QString &socketPath);
    void close();
    QString socketPath() const { return m_socketPath; }

signals:
    void activated(const QString &page, const QString &token);

private:
    void handleConnection();

    QLocalServer m_server;
    QString m_socketPath;
};
