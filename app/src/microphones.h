#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QVariantList>

// Lists available audio input devices without loading Qt Multimedia / FFmpeg.
// On Linux, returns PipeWire Audio/Source nodes using node.name (matching --mic).
class Microphones : public QObject {
    Q_OBJECT
    Q_PROPERTY(QVariantList list READ list NOTIFY changed)

public:
    explicit Microphones(QObject *parent = nullptr, const QString &pwDumpCommand = {});
    ~Microphones() override;

    QVariantList list() const { return m_list; }

    Q_INVOKABLE void refresh();

    static QVariantList parsePwDumpJson(const QByteArray &data);
    static QVariantList parsePactlSourcesJson(const QByteArray &data);

signals:
    void changed();

private:
    void setList(const QVariantList &next);

    QVariantList m_list;
    QString m_pwDumpCommand;
    QProcess m_process;
    bool m_usingPactl = false;
    bool m_pending = false;
};
