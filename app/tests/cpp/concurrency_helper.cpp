#include <QCoreApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QThread>

#include "watchedfile.h"

int main(int argc, char *argv[]) {
    QCoreApplication app(argc, argv);
    const QStringList args = app.arguments();
    if (args.size() < 6)
        return 2;

    const QString mode = args.at(1);
    const QString path = args.at(2);
    const QString prefix = args.at(3);
    const int count = args.at(4).toInt();
    const qint64 baseAt = args.at(5).toLongLong();

    WatchedFile file(path, true);
    for (int i = 0; i < count; ++i) {
        const QString text = prefix + QLatin1Char('-') + QString::number(i);
        const qint64 at = baseAt + i;
        const bool ok = file.updateWith([&](const QString &raw) -> std::optional<QString> {
            QJsonArray arr;
            if (!raw.trimmed().isEmpty()) {
                const QJsonDocument doc = QJsonDocument::fromJson(raw.toUtf8());
                if (doc.isArray())
                    arr = doc.array();
            }
            if (mode == QLatin1String("append")) {
                QJsonObject entry;
                entry.insert(QStringLiteral("text"), text);
                entry.insert(QStringLiteral("at"), at);
                entry.insert(QStringLiteral("seconds"), 1.5);
                arr.prepend(entry);
            } else if (mode == QLatin1String("remove")) {
                QJsonArray next;
                bool removed = false;
                for (const QJsonValue &val : arr) {
                    const QJsonObject obj = val.toObject();
                    if (!removed && obj.value(QStringLiteral("at")).toInteger() == at
                        && obj.value(QStringLiteral("text")).toString() == text) {
                        removed = true;
                        continue;
                    }
                    next.append(val);
                }
                arr = next;
            } else {
                return std::nullopt;
            }
            return QString::fromUtf8(QJsonDocument(arr).toJson(QJsonDocument::Compact));
        });
        if (!ok)
            return 3;
        if ((i % 5) == 0)
            QThread::msleep(1);
    }
    return 0;
}
