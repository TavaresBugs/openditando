#include "microphones.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSet>
#include <QVariantMap>

QVariantList Microphones::parsePwDumpJson(const QByteArray &data) {
    QVariantList result;
    const QJsonDocument doc = QJsonDocument::fromJson(data);
    if (!doc.isArray())
        return result;

    QSet<QString> seen;
    for (const QJsonValue &item : doc.array()) {
        const QJsonObject obj = item.toObject();
        if (obj.value(QStringLiteral("type")).toString() != QLatin1String("PipeWire:Interface:Node"))
            continue;
        const QJsonObject props = obj.value(QStringLiteral("info")).toObject().value(QStringLiteral("props")).toObject();
        const QString mediaClass = props.value(QStringLiteral("media.class")).toString();
        if (!mediaClass.startsWith(QLatin1String("Audio/Source")))
            continue;
        const QString name = props.value(QStringLiteral("node.name")).toString().trimmed();
        if (name.isEmpty() || seen.contains(name))
            continue;
        seen.insert(name);

        QString description = props.value(QStringLiteral("node.description")).toString().trimmed();
        if (description.isEmpty())
            description = props.value(QStringLiteral("device.description")).toString().trimmed();
        if (description.isEmpty())
            description = props.value(QStringLiteral("node.nick")).toString().trimmed();
        if (description.isEmpty())
            description = name;

        QVariantMap entry;
        entry.insert(QStringLiteral("name"), name);
        entry.insert(QStringLiteral("description"), description);
        result.append(entry);
    }
    return result;
}

QVariantList Microphones::parsePactlSourcesJson(const QByteArray &data) {
    QVariantList result;
    const QJsonDocument doc = QJsonDocument::fromJson(data);
    if (!doc.isArray())
        return result;

    QSet<QString> seen;
    for (const QJsonValue &item : doc.array()) {
        const QJsonObject obj = item.toObject();
        const QJsonObject props = obj.value(QStringLiteral("properties")).toObject();
        if (props.value(QStringLiteral("device.class")).toString() == QLatin1String("monitor"))
            continue;
        if (!obj.value(QStringLiteral("monitor_source")).toString().isEmpty())
            continue;
        const QString name = obj.value(QStringLiteral("name")).toString().trimmed();
        if (name.isEmpty() || seen.contains(name))
            continue;
        seen.insert(name);

        QString description = obj.value(QStringLiteral("description")).toString().trimmed();
        if (description.isEmpty())
            description = name;

        QVariantMap entry;
        entry.insert(QStringLiteral("name"), name);
        entry.insert(QStringLiteral("description"), description);
        result.append(entry);
    }
    return result;
}

void Microphones::setList(const QVariantList &next) {
    if (m_list == next)
        return;
    m_list = next;
    emit changed();
}
