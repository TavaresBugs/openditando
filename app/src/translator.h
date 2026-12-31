#pragma once

#include <QFileSystemWatcher>
#include <QHash>
#include <QLocale>
#include <QObject>
#include <QString>
#include <QTimer>

// Follows Omarchy's language file (~/.config/omarchy/language) live, and falls
// back to the system language when Omarchy is not present.
class Translator : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString language READ language NOTIFY changed)
    Q_PROPERTY(int revision READ revision NOTIFY changed)

public:
    explicit Translator(const QString &languageFile = {},
                        const QString &catalogDirectory = QStringLiteral(":/qt/qml/OpenDitando/i18n"),
                        const QString &systemFallback = {},
                        QObject *parent = nullptr);

    QString language() const { return m_language; }
    int revision() const { return m_revision; }

    Q_INVOKABLE QString t(const QString &key) const;

    static QString readLanguage(const QString &path, const QString &systemFallback = {});
    static QString normalizeCode(const QString &raw);
    static QLocale formatLocale(const QString &language);

signals:
    void changed();

private:
    void reload();

    QString m_languageFile;
    QString m_catalogDirectory;
    QString m_systemFallback;
    QString m_language;
    int m_revision = 0;
    QHash<QString, QString> m_strings;
    QFileSystemWatcher m_watcher;
    QTimer m_debounce;
};
