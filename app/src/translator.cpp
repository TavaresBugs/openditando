#include "translator.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QRegularExpression>

Translator::Translator(const QString &languageFile,
                       const QString &catalogDirectory,
                       const QString &systemFallback,
                       QObject *parent)
    : QObject(parent),
      m_languageFile(languageFile.isEmpty() ? QDir::homePath() + QStringLiteral("/.config/omarchy/language") : languageFile),
      m_catalogDirectory(catalogDirectory),
      m_systemFallback(systemFallback) {
    m_debounce.setSingleShot(true);
    m_debounce.setInterval(80);
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this] { m_debounce.start(); });
    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this] { m_debounce.start(); });
    connect(&m_debounce, &QTimer::timeout, this, &Translator::reload);
    reload();
}

QString Translator::normalizeCode(const QString &raw) {
    QString code = raw.trimmed();
    code.replace(QLatin1Char('_'), QLatin1Char('-'));
    const int dot = code.indexOf(QLatin1Char('.'));
    if (dot >= 0)
        code = code.left(dot);
    const int at = code.indexOf(QLatin1Char('@'));
    if (at >= 0)
        code = code.left(at);

    const QStringList parts = code.split(QLatin1Char('-'), Qt::SkipEmptyParts);
    if (parts.isEmpty())
        return QStringLiteral("en");
    const QString lang = parts.at(0).toLower();
    static const QRegularExpression validLang(QStringLiteral("^[a-z]{2,3}$"));
    if (!validLang.match(lang).hasMatch())
        return QStringLiteral("en");

    if (parts.size() >= 2) {
        const QString region = parts.at(1).toUpper();
        static const QRegularExpression validRegion(QStringLiteral("^[A-Z]{2}$"));
        if (validRegion.match(region).hasMatch())
            return lang + QLatin1Char('-') + region;
    }
    return lang;
}

QString Translator::readLanguage(const QString &path, const QString &systemFallback) {
    QFile file(path);
    if (file.open(QIODevice::ReadOnly)) {
        const QString code = QString::fromUtf8(file.readLine()).trimmed();
        static const QRegularExpression valid(QStringLiteral("^[a-z]{2,3}(-[A-Za-z]{2})?$"));
        return valid.match(code).hasMatch() ? normalizeCode(code) : QStringLiteral("en");
    }
    if (!systemFallback.isEmpty())
        return normalizeCode(systemFallback);
    return normalizeCode(QLocale::system().bcp47Name());
}

QLocale Translator::formatLocale(const QString &language) {
    const QString omarchyPath = qEnvironmentVariable("OMARCHY_PATH", QStringLiteral("/usr/share/omarchy"));
    QFile registry(omarchyPath + QStringLiteral("/default/i18n/locales.json"));
    if (registry.open(QIODevice::ReadOnly)) {
        const QString name = QJsonDocument::fromJson(registry.readAll())
                                 .object()
                                 .value(language)
                                 .toObject()
                                 .value(QStringLiteral("formatLocale"))
                                 .toString();
        if (!name.isEmpty())
            return QLocale(name);
    }
    return QLocale(language);
}

QString Translator::t(const QString &key) const {
    return m_strings.value(key, key);
}

void Translator::reload() {
    const QStringList paths = m_watcher.files() + m_watcher.directories();
    if (!paths.isEmpty())
        m_watcher.removePaths(paths);

    // Watch the nearest existing directory so creating ~/.config/omarchy/language later is seen.
    QString directory = QFileInfo(m_languageFile).absolutePath();
    while (!QFileInfo::exists(directory) && directory != QLatin1String("/") && !directory.isEmpty()) {
        const QString parent = QFileInfo(directory).absolutePath();
        if (parent == directory)
            break;
        directory = parent;
    }
    if (!directory.isEmpty() && QFileInfo::exists(directory))
        m_watcher.addPath(directory);
    if (QFileInfo::exists(m_languageFile))
        m_watcher.addPath(m_languageFile);

    const QString nextLang = readLanguage(m_languageFile, m_systemFallback);
    if (nextLang == m_language && !m_strings.isEmpty())
        return;

    // Layer English -> base language -> regional language (e.g. en -> pt -> pt-BR).
    QHash<QString, QString> loaded;
    QStringList codes{QStringLiteral("en"), nextLang.section(QLatin1Char('-'), 0, 0), nextLang};
    codes.removeDuplicates();
    for (const QString &code : codes) {
        QFile catalog(m_catalogDirectory + QLatin1Char('/') + code + QStringLiteral(".json"));
        if (!catalog.open(QIODevice::ReadOnly))
            continue;
        const QJsonObject obj = QJsonDocument::fromJson(catalog.readAll()).object();
        for (auto it = obj.begin(); it != obj.end(); ++it) {
            if (it.value().isString())
                loaded.insert(it.key(), it.value().toString());
        }
    }

    m_language = nextLang;
    m_strings = loaded;
    ++m_revision;

    const QLocale locale = formatLocale(m_language);
    QLocale::setDefault(locale);
    if (QGuiApplication::instance())
        QGuiApplication::setLayoutDirection(locale.textDirection());

    emit changed();
}
