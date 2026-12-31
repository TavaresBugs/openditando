#pragma once

#include <QFileSystemWatcher>
#include <QJSValue>
#include <QObject>
#include <QString>
#include <QTimer>
#include <functional>
#include <optional>

// Reads and writes a UTF-8 file atomically (QSaveFile + cross-process advisory lock)
// and watches both the file and its parent directory so atomic renames and first-time
// creations from other processes are picked up live.
class WatchedFile : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString path READ path WRITE setPath NOTIFY pathChanged)
    Q_PROPERTY(QString text READ text NOTIFY textChanged)
    Q_PROPERTY(bool exists READ exists NOTIFY existsChanged)
    Q_PROPERTY(bool ownerOnly READ ownerOnly WRITE setOwnerOnly NOTIFY ownerOnlyChanged)
    Q_PROPERTY(bool directory READ directory WRITE setDirectory NOTIFY directoryChanged)

public:
    explicit WatchedFile(QObject *parent = nullptr);
    explicit WatchedFile(const QString &path, bool ownerOnly = false, QObject *parent = nullptr);

    QString path() const { return m_path; }
    void setPath(const QString &path);

    QString text() const { return m_text; }
    bool exists() const { return m_exists; }

    bool ownerOnly() const { return m_ownerOnly; }
    void setOwnerOnly(bool ownerOnly);

    bool directory() const { return m_directory; }
    void setDirectory(bool directory);

    Q_INVOKABLE QString readNow() const;
    Q_INVOKABLE bool writeAtomic(const QString &content);
    Q_INVOKABLE bool update(QJSValue mutator);
    Q_INVOKABLE void reload();

    bool updateWith(const std::function<std::optional<QString>(const QString &)> &mutator);

signals:
    void pathChanged();
    void textChanged();
    void existsChanged();
    void ownerOnlyChanged();
    void directoryChanged();
    void changed();

private:
    void armWatcher();
    bool writeLocked(const QString &content);
    void applyLoadedState(const QString &nextText, bool nextExists);

    QString m_path;
    QString m_text;
    bool m_exists = false;
    bool m_ownerOnly = false;
    bool m_directory = false;
    QFileSystemWatcher m_watcher;
    QTimer m_debounce;
};
