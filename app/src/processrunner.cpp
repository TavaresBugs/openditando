#include "processrunner.h"

ProcessRunner::ProcessRunner(QObject *parent) : QObject(parent) {
    connect(&m_process, &QProcess::started, this, [this] {
        if (!m_pendingStdin.isEmpty()) {
            m_process.write(m_pendingStdin);
            m_pendingStdin.clear();
        }
        if (m_closeStdinOnStart) {
            m_closeStdinOnStart = false;
            m_process.closeWriteChannel();
        }
    });

    connect(&m_process, &QProcess::readyReadStandardOutput, this, &ProcessRunner::drainStdout);

    connect(&m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError err) {
        if (err == QProcess::FailedToStart && m_running) {
            m_pendingStdin.clear();
            m_closeStdinOnStart = false;
            m_running = false;
            m_exitCode = -1;
            emit runningChanged();
            emit exitCodeChanged();
            emit finished(-1, true, m_output);
        }
    });

    connect(&m_process, &QProcess::finished, this, [this](int code, QProcess::ExitStatus status) {
        drainStdout();
        if (!m_lineBuffer.isEmpty()) {
            const QString tail = QString::fromUtf8(m_lineBuffer);
            m_lineBuffer.clear();
            emit lineRead(tail);
        }
        const bool crashed = (status != QProcess::NormalExit);
        m_exitCode = code;
        m_running = false;
        emit exitCodeChanged();
        emit runningChanged();
        emit finished(code, crashed, m_output);
    });
}

ProcessRunner::~ProcessRunner() {
    m_process.disconnect();
    if (m_process.state() != QProcess::NotRunning) {
        m_process.terminate();
        if (!m_process.waitForFinished(300)) {
            m_process.kill();
            m_process.waitForFinished(500);
        }
    }
}

void ProcessRunner::setProgram(const QString &program) {
    if (m_program == program)
        return;
    m_program = program;
    emit programChanged();
}

void ProcessRunner::setArguments(const QStringList &arguments) {
    if (m_arguments == arguments)
        return;
    m_arguments = arguments;
    emit argumentsChanged();
}

bool ProcessRunner::start(const QString &program, const QStringList &arguments) {
    if (m_running || m_process.state() != QProcess::NotRunning)
        return false;

    const QString prog = program.isEmpty() ? m_program : program;
    const QStringList args = (program.isEmpty() && arguments.isEmpty()) ? m_arguments : arguments;
    if (prog.isEmpty())
        return false;

    m_activeProgram = prog;
    m_lineBuffer.clear();
    m_pendingStdin.clear();
    m_closeStdinOnStart = false;
    if (!m_output.isEmpty()) {
        m_output.clear();
        emit outputChanged();
    }
    m_running = true;
    emit runningChanged();

    m_process.start(prog, args);
    return true;
}

bool ProcessRunner::write(const QString &data) {
    const QByteArray bytes = data.toUtf8();
    if (m_process.state() == QProcess::Starting) {
        m_pendingStdin.append(bytes);
        return true;
    }
    if (m_process.state() != QProcess::Running)
        return false;
    return m_process.write(bytes) == bytes.size();
}

void ProcessRunner::closeStdin() {
    if (m_process.state() == QProcess::Starting) {
        m_closeStdinOnStart = true;
        return;
    }
    if (m_process.state() == QProcess::Running)
        m_process.closeWriteChannel();
}

void ProcessRunner::stop() {
    if (m_process.state() == QProcess::NotRunning)
        return;
    m_process.terminate();
    if (!m_process.waitForFinished(200))
        m_process.kill();
}

void ProcessRunner::drainStdout() {
    const QByteArray chunk = m_process.readAllStandardOutput();
    if (chunk.isEmpty())
        return;

    m_output.append(QString::fromUtf8(chunk));
    emit outputChanged();

    m_lineBuffer.append(chunk);
    qsizetype pos = 0;
    while (true) {
        const qsizetype nl = m_lineBuffer.indexOf('\n', pos);
        if (nl < 0)
            break;
        QByteArray line = m_lineBuffer.mid(pos, nl - pos);
        if (line.endsWith('\r'))
            line.chop(1);
        pos = nl + 1;
        emit lineRead(QString::fromUtf8(line));
    }
    if (pos > 0)
        m_lineBuffer.remove(0, pos);
}
