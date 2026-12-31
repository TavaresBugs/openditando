//! Port of `app/src/processrunner.{h,cpp}` to pure Rust (`std::process::Command` + threads).
//!
//! Runs external commands without a shell, streams stdout lines over an `mpsc` channel,
//! allows stdin writes / close, and wakes the Rune UI thread on each update.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub enum ProcessEvent {
    Line(String),
    Finished {
        exit_code: i32,
        crashed: bool,
        output: String,
    },
}

pub struct ProcessRunner {
    child: Option<Arc<Mutex<Child>>>,
    stdin: Option<ChildStdin>,
    pub rx: Option<Receiver<ProcessEvent>>,
    pub running: bool,
}

impl Default for ProcessRunner {
    fn default() -> Self {
        Self {
            child: None,
            stdin: None,
            rx: None,
            running: false,
        }
    }
}

impl ProcessRunner {
    pub fn start(
        &mut self,
        program: &str,
        args: &[&str],
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<()> {
        self.stop();

        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let child_arc = Arc::new(Mutex::new(child));
        let child_wait = Arc::clone(&child_arc);

        let (tx, rx) = mpsc::channel();
        let wake = Arc::new(wake);
        let wake_out = Arc::clone(&wake);
        let tx_out = tx.clone();

        thread::spawn(move || {
            let mut accumulated = String::new();
            if let Some(out) = stdout {
                let reader = BufReader::new(out);
                for line in reader.lines() {
                    match line {
                        Ok(l) => {
                            if !accumulated.is_empty() {
                                accumulated.push('\n');
                            }
                            accumulated.push_str(&l);
                            let _ = tx_out.send(ProcessEvent::Line(l));
                            wake_out();
                        }
                        Err(_) => break,
                    }
                }
            }
            let status = child_wait.lock().ok().and_then(|mut c| c.wait().ok());
            let (exit_code, crashed) = match status {
                Some(s) => (s.code().unwrap_or(-1), !s.success() && s.code().is_none()),
                None => (-1, true),
            };
            let _ = tx.send(ProcessEvent::Finished {
                exit_code,
                crashed,
                output: accumulated,
            });
            wake_out();
        });

        self.child = Some(child_arc);
        self.stdin = stdin;
        self.rx = Some(rx);
        self.running = true;
        Ok(())
    }

    pub fn write(&mut self, data: &str) -> std::io::Result<()> {
        if let Some(stdin) = self.stdin.as_mut() {
            stdin.write_all(data.as_bytes())?;
            stdin.flush()?;
        }
        Ok(())
    }

    pub fn close_stdin(&mut self) {
        self.stdin.take();
    }

    pub fn poll(&mut self) -> Vec<ProcessEvent> {
        let mut events = Vec::new();
        if let Some(rx) = self.rx.as_ref() {
            while let Ok(ev) = rx.try_recv() {
                if matches!(ev, ProcessEvent::Finished { .. }) {
                    self.running = false;
                }
                events.push(ev);
            }
        }
        if !self.running {
            self.child = None;
            self.stdin = None;
        }
        events
    }

    pub fn stop(&mut self) {
        self.stdin.take();
        if let Some(child) = self.child.take() {
            if let Ok(mut c) = child.lock() {
                let _ = c.kill();
            }
        }
        self.running = false;
    }
}

impl Drop for ProcessRunner {
    fn drop(&mut self) {
        self.stop();
    }
}
