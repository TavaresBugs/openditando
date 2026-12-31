#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QStringList>

// Runs an external command asynchronously using an argument list (no shell),
// supporting stdin writes, streaming stdout lines, accumulated output, and exit status.
class ProcessRunner : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString program READ program WRITE setProgram NOTIFY programChanged)
    Q_PROPERTY(QStringList arguments READ arguments WRITE setArguments NOTIFY argumentsChanged)
    Q_PROPERTY(bool running READ running NOTIFY runningChanged)
    Q_PROPERTY(int exitCode READ exitCode NOTIFY exitCodeChanged)
    Q_PROPERTY(QString output READ output NOTIFY outputChanged)

public:
    explicit ProcessRunner(QObject *parent = nullptr);
    ~ProcessRunner() override;

    QString program() const { return m_program; }
    void setProgram(const QString &program);

    QStringList arguments() const { return m_arguments; }
    void setArguments(const QStringList &arguments);

    bool running() const { return m_running; }
    int exitCode() const { return m_exitCode; }
    QString output() const { return m_output; }

    Q_INVOKABLE bool start(const QString &program = {}, const QStringList &arguments = {});
    Q_INVOKABLE bool write(const QString &data);
    Q_INVOKABLE void closeStdin();
    Q_INVOKABLE void stop();

signals:
    void programChanged();
    void argumentsChanged();
    void runningChanged();
    void exitCodeChanged();
    void outputChanged();
    void lineRead(const QString &line);
    void finished(int exitCode, bool crashed, const QString &output);

private:
    void drainStdout();

    QProcess m_process;
    QString m_program;
    QString m_activeProgram;
    QStringList m_arguments;
    QByteArray m_lineBuffer;
    QByteArray m_pendingStdin;
    bool m_closeStdinOnStart = false;
    QString m_output;
    bool m_running = false;
    int m_exitCode = 0;
};
