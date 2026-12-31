#include "watchedfile.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QSaveFile>

#ifdef Q_OS_WIN
#include <windows.h>
#else
#include <cerrno>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

namespace {

// Advisory lock on a companion lock file so atomic renames of the target file
// still serialize read-modify-write sequences across independent processes.
class AdvisoryLock {
public:
    explicit AdvisoryLock(const QString &targetPath) {
        const QFileInfo info(targetPath);
        const QString dirPath = info.absolutePath();
        QDir().mkpath(dirPath);
        const QString lockPath = QDir(dirPath).filePath(QStringLiteral(".") + info.fileName() + QStringLiteral(".lock"));

#ifdef Q_OS_WIN
        m_handle = CreateFileW(reinterpret_cast<const wchar_t *>(lockPath.utf16()),
                               GENERIC_READ | GENERIC_WRITE,
                               FILE_SHARE_READ | FILE_SHARE_WRITE,
                               nullptr,
                               OPEN_ALWAYS,
                               FILE_ATTRIBUTE_HIDDEN,
                               nullptr);
        if (m_handle != INVALID_HANDLE_VALUE) {
            OVERLAPPED ov{};
            m_locked = LockFileEx(m_handle, LOCK_EX, 0, MAXDWORD, MAXDWORD, &ov) != 0;
        }
#else
        const QByteArray native = QFile::encodeName(lockPath);
        m_fd = ::open(native.constData(), O_CREAT | O_RDWR | O_CLOEXEC, 0600);
        if (m_fd >= 0) {
            int rc = 0;
            do {
                rc = ::flock(m_fd, LOCK_EX);
            } while (rc < 0 && errno == EINTR);
            m_locked = (rc == 0);
        }
#endif
    }

    ~AdvisoryLock() {
#ifdef Q_OS_WIN
        if (m_handle != INVALID_HANDLE_VALUE) {
            if (m_locked) {
                OVERLAPPED ov{};
                UnlockFileEx(m_handle, 0, MAXDWORD, MAXDWORD, &ov);
            }
            CloseHandle(m_handle);
        }
#else
        if (m_fd >= 0) {
            if (m_locked)
                ::flock(m_fd, LOCK_UN);
            ::close(m_fd);
        }
#endif
    }

    bool isLocked() const { return m_locked; }

private:
#ifdef Q_OS_WIN
    HANDLE m_handle = INVALID_HANDLE_VALUE;
#else
    int m_fd = -1;
#endif
    bool m_locked = false;
};

QString readDirectorySignature(const QString &path, bool *existsOut) {
    QDir dir(path);
    if (!dir.exists()) {
        if (existsOut)
            *existsOut = false;
        return {};
    }
    if (existsOut)
        *existsOut = true;
    QStringList lines;
    const QFileInfoList entries = dir.entryInfoList(QDir::Files | QDir::Dirs | QDir::NoDotAndDotDot, QDir::Name);
    lines.reserve(entries.size());
    for (const QFileInfo &entry : entries) {
        if (entry.fileName().startsWith(QLatin1Char('.')))
            continue;
        lines.append(entry.fileName() + QLatin1Char(':') + QString::number(entry.size()) + QLatin1Char(':')
                     + QString::number(entry.lastModified().toMSecsSinceEpoch()));
    }
    return lines.join(QLatin1Char('\n'));
}

QString readFileContent(const QString &path, bool *existsOut) {
    QFile file(path);
    if (!file.exists()) {
        if (existsOut)
            *existsOut = false;
        return {};
    }
    if (!file.open(QIODevice::ReadOnly)) {
        if (existsOut)
            *existsOut = true;
        return {};
    }
    if (existsOut)
        *existsOut = true;
    return QString::fromUtf8(file.readAll());
}

} // namespace

WatchedFile::WatchedFile(QObject *parent) : QObject(parent) {
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(30);
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_debounce.start(); });
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] { m_debounce.start(); });
    connect(&m_debounce, &QTimer::timeout, this, &WatchedFile::reload);
}

WatchedFile::WatchedFile(const QString &path, bool ownerOnly, QObject *parent)
    : WatchedFile(parent) {
    m_ownerOnly = ownerOnly;
    setPath(path);
}

void WatchedFile::setPath(const QString &path) {
    if (m_path == path)
        return;
    m_path = path;
    emit pathChanged();
    reload();
}

void WatchedFile::setOwnerOnly(bool ownerOnly) {
    if (m_ownerOnly == ownerOnly)
        return;
    m_ownerOnly = ownerOnly;
    emit ownerOnlyChanged();
}

void WatchedFile::setDirectory(bool directory) {
    if (m_directory == directory)
        return;
    m_directory = directory;
    emit directoryChanged();
    reload();
}

QString WatchedFile::readNow() const {
    if (m_path.isEmpty())
        return {};
    return m_directory ? readDirectorySignature(m_path, nullptr) : readFileContent(m_path, nullptr);
}

bool WatchedFile::writeLocked(const QString &content) {
    const QFileInfo info(m_path);
    if (!QDir().mkpath(info.absolutePath()))
        return false;

    QSaveFile save(m_path);
    save.setDirectWriteFallback(false);
    if (!save.open(QIODevice::WriteOnly))
        return false;

    if (m_ownerOnly) {
#ifndef Q_OS_WIN
        if (save.handle() >= 0)
            ::fchmod(save.handle(), S_IRUSR | S_IWUSR);
#endif
        save.setPermissions(QFileDevice::ReadOwner | QFileDevice::WriteOwner);
    }

    const QByteArray bytes = content.toUtf8();
    if (save.write(bytes) != bytes.size()) {
        save.cancelWriting();
        return false;
    }
    if (!save.commit())
        return false;

    if (m_ownerOnly) {
#ifndef Q_OS_WIN
        const QByteArray native = QFile::encodeName(m_path);
        ::chmod(native.constData(), S_IRUSR | S_IWUSR);
#else
        QFile::setPermissions(m_path, QFileDevice::ReadOwner | QFileDevice::WriteOwner);
#endif
    }
    return true;
}

bool WatchedFile::writeAtomic(const QString &content) {
    if (m_path.isEmpty() || m_directory)
        return false;
    {
        AdvisoryLock lock(m_path);
        if (!lock.isLocked() || !writeLocked(content))
            return false;
    }
    armWatcher();
    applyLoadedState(content, true);
    return true;
}

bool WatchedFile::update(QJSValue mutator) {
    if (m_path.isEmpty() || !mutator.isCallable())
        return false;
    return updateWith([&mutator](const QString &current) -> std::optional<QString> {
        const QJSValue result = mutator.call({QJSValue(current)});
        if (result.isError() || result.isNull() || result.isUndefined())
            return std::nullopt;
        return result.toString();
    });
}

bool WatchedFile::updateWith(const std::function<std::optional<QString>(const QString &)> &mutator) {
    if (m_path.isEmpty() || m_directory || !mutator)
        return false;
    bool fileExists = false;
    QString result;
    {
        AdvisoryLock lock(m_path);
        if (!lock.isLocked())
            return false;
        result = readFileContent(m_path, &fileExists);
        if (const std::optional<QString> next = mutator(result)) {
            if (!writeLocked(*next))
                return false;
            result = *next;
            fileExists = true;
        }
    }
    // Only without the lock: whoever hears the change may write this same file again.
    armWatcher();
    applyLoadedState(result, fileExists);
    return true;
}

void WatchedFile::reload() {
    if (m_path.isEmpty()) {
        applyLoadedState({}, false);
        return;
    }
    armWatcher();
    bool fileExists = false;
    const QString next = m_directory ? readDirectorySignature(m_path, &fileExists)
                                     : readFileContent(m_path, &fileExists);
    applyLoadedState(next, fileExists);
}

void WatchedFile::armWatcher() {
    const QStringList existing = m_watcher.files() + m_watcher.directories();
    if (!existing.isEmpty())
        m_watcher.removePaths(existing);
    if (m_path.isEmpty())
        return;

    QString ancestor = QFileInfo(m_path).absolutePath();
    while (!QFileInfo::exists(ancestor) && ancestor != QLatin1String("/") && !ancestor.isEmpty()) {
        const QString parent = QFileInfo(ancestor).absolutePath();
        if (parent == ancestor)
            break;
        ancestor = parent;
    }

    QStringList candidates{ancestor, QFileInfo(m_path).absolutePath(), m_path};
    candidates.removeDuplicates();
    for (const QString &candidate : candidates) {
        if (!candidate.isEmpty() && QFileInfo::exists(candidate))
            m_watcher.addPath(candidate);
    }
}

void WatchedFile::applyLoadedState(const QString &nextText, bool nextExists) {
    const bool textDiff = (nextText != m_text);
    const bool existsDiff = (nextExists != m_exists);
    m_text = nextText;
    m_exists = nextExists;
    if (existsDiff)
        emit existsChanged();
    if (textDiff)
        emit textChanged();
    if (textDiff || existsDiff)
        emit changed();
}
