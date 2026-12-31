//! Runs only while someone dictates: `ditando listen` hears the microphone, tells what it hears on
//! standard output, one JSON object per line, and ends with the whole text.

mod catalog;
mod discover;
mod download;
mod models;
mod packs;
mod phrases;
#[cfg(test)]
mod tests;
mod words;

use download::{Control, Options, Outcome};
use models::AddOutcome;
use phrases::{Ears, Heard, PhraseWriter, SAMPLE_RATE};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Read, Write},
    process::{Child, Command, ExitCode, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    thread,
};
use tinyasr::{Models, lid};

#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;

/// The wave takes one bar from each moment.
const MOMENT: usize = SAMPLE_RATE * 8 / 100;
const THREADS: usize = 4;

enum Input {
    Sound(Vec<f32>),
    /// Forgets one finished phrase.
    Erase(usize),
    /// Forgets the phrase being said, and the finished ones from this one on.
    Back(usize),
    Stop,
    Lost,
}

fn tell(message: Value) {
    let mut out = std::io::stdout().lock();
    // Nobody is listening any more: there is no reason to go on.
    if writeln!(out, "{message}").and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["download", id] => return run_download(id),
        // From the standard input: a key is not for the arguments, and "pause"/"cancel" may follow.
        ["add-model"] => return run_add_model(),
        _ => {}
    }
    let result = match words.as_slice() {
        ["listen", options @ ..] => listen(options),
        ["packs"] => {
            tell(packs::all());
            Ok(())
        }
        ["cancel", id] => packs::cancel(id),
        ["remove", id] => packs::remove(id),
        ["suggest"] => packs::suggest().map(tell),
        ["models"] => {
            tell(models::all());
            Ok(())
        }
        ["find-models"] => {
            tell(discover::find_all());
            Ok(())
        }
        ["remove-model", id] => models::remove(id),
        ["test-model", id, recording] => models::test(id, recording, "").map(tell),
        ["test-model", id, recording, language] => models::test(id, recording, language).map(tell),
        // The steps for the person's own agent to plug a model in.
        ["guide"] => {
            print!("{}", include_str!("../AGENT-GUIDE.md").replace("{ARCHITECTURES}", &discover::ASR_ARCHS.join(", ")));
            Ok(())
        }
        _ => {
            eprintln!("ditando listen [--languages pt,en] [--mic NAME] [--model ID] [--no-live]\nditando packs\nditando download ID\nditando cancel ID\nditando remove ID\nditando suggest\nditando models\nditando find-models\nditando add-model < recipe.json\nditando remove-model ID\nditando test-model ID RECORDING.wav [LANGUAGE]\nditando guide");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => {
            tell(json!({ "type": "error", "code": code }));
            ExitCode::FAILURE
        }
    }
}

fn watch_download_orders<R: BufRead + Send + 'static>(mut reader: R, orders: Control) {
    // Stdin orders: "pause" keeps the part, "cancel" removes it. EOF does not stop the download.
    thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => match line.trim() {
                    "pause" => {
                        orders.pause();
                        break;
                    }
                    "cancel" => {
                        orders.cancel();
                        break;
                    }
                    _ => {}
                },
            }
        }
    });
}

fn run_download(id: &str) -> ExitCode {
    let control = Control::new();
    watch_download_orders(BufReader::new(std::io::stdin()), control.clone());
    match packs::download(id, &control, &Options::default(), |p| {
        tell(json!({
            "type": "progress",
            "value": p.value,
            "bytes": p.bytes,
            "total": p.total,
            "rate": p.rate,
        }));
    }) {
        Ok(Outcome::Finished) => ExitCode::SUCCESS,
        Ok(Outcome::Paused { bytes, total }) => {
            tell(json!({ "type": "paused", "bytes": bytes, "total": total }));
            ExitCode::from(3)
        }
        Ok(Outcome::Cancelled) => {
            tell(json!({ "type": "cancelled" }));
            ExitCode::from(4)
        }
        Err(code) => {
            tell(json!({ "type": "error", "code": code }));
            ExitCode::FAILURE
        }
    }
}

/// Reads a single JSON object from `reader` (either one line or pretty-printed across lines)
/// without waiting for EOF once a complete JSON value has arrived, leaving remaining lines for orders.
pub(crate) fn read_recipe_json(reader: &mut impl BufRead) -> Result<String, String> {
    let mut raw = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                raw.push_str(&line);
                if !raw.trim().is_empty() && serde_json::from_str::<Value>(&raw).is_ok() {
                    return Ok(raw);
                }
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(raw)
}

fn run_add_model() -> ExitCode {
    let mut reader = BufReader::new(std::io::stdin());
    let recipe = match read_recipe_json(&mut reader) {
        Ok(recipe) => recipe,
        Err(code) => {
            tell(json!({ "type": "error", "code": code }));
            return ExitCode::FAILURE;
        }
    };
    let control = Control::new();
    watch_download_orders(reader, control.clone());
    match models::add_with_control(&recipe, &control, &Options::default(), |p| {
        tell(json!({
            "type": "progress",
            "value": p.value,
            "bytes": p.bytes,
            "total": p.total,
            "rate": p.rate,
        }));
    }) {
        Ok(AddOutcome::Added(id)) => {
            tell(json!({ "type": "added", "id": id }));
            ExitCode::SUCCESS
        }
        Ok(AddOutcome::Paused { bytes, total }) => {
            tell(json!({ "type": "paused", "bytes": bytes, "total": total }));
            ExitCode::from(3)
        }
        Ok(AddOutcome::Cancelled) => {
            tell(json!({ "type": "cancelled" }));
            ExitCode::from(4)
        }
        Err(code) => {
            tell(json!({ "type": "error", "code": code }));
            ExitCode::FAILURE
        }
    }
}

fn listen(options: &[&str]) -> Result<(), String> {
    let mut languages = vec!["pt".to_string(), "en".to_string()];
    let (mut microphone, mut model, mut live) = (None, None, true);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match *option {
            "--languages" => {
                languages = options.next().unwrap_or(&"").split(',').map(String::from).collect();
            }
            "--mic" => microphone = options.next().copied(),
            "--model" => model = options.next().filter(|id| !id.is_empty()).copied(),
            "--no-live" => live = false,
            other => return Err(format!("unknown option {other}")),
        }
    }
    let model = model.map(models::Model::open).transpose()?.map(Arc::new);
    let files = packs::covering(&languages, model.is_none())?;
    if !packs::shared_ready() {
        return Err("no-pack".into());
    }

    // The microphone opens first, and a file model warms up in the background while the person speaks.
    let (sender, inputs) = channel();
    let recorder = Arc::new(Mutex::new(Some(record(microphone, sender.clone())?)));
    if let Some(model) = &model {
        model.warm_up();
    }
    follow_orders(sender, model.clone(), Arc::clone(&recorder));

    let result = (|| {
        let voice = std::fs::read(packs::folder().join(packs::VOICE)).map_err(|_| "no-pack")?;
        let mut detector = lid::Model::from_file(packs::folder().join(packs::LANGUAGE))?;
        detector.set_vad(&voice)?;
        detector.set_threads(THREADS);
        let mut models = Vec::new();
        for file in files {
            let mut model = Models::load_file(file, packs::folder().join(packs::VOICE))?;
            model.set_threads(THREADS);
            models.push(model);
        }

        let whole: RefCell<Vec<String>> = RefCell::default();
        let words = words::Words::open();
        let ears = Ears {
            detector: &detector,
            packs: &models,
            languages: &languages,
            live,
            model: model.as_deref(),
        };
        let mut writer = PhraseWriter::new(ears, |heard| match heard {
            Heard::Interim(text) => tell(json!({ "type": "interim", "text": words.fix(&text) })),
            Heard::Fallback(code) => tell(json!({ "type": "fallback", "code": code })),
            Heard::Text(text) => {
                let text = words.fix(&text);
                tell(json!({ "type": "text", "text": text }));
                whole.borrow_mut().push(text);
            }
        });
        for input in inputs {
            match input {
                Input::Sound(samples) => writer.push(&samples)?,
                Input::Erase(phrase) => {
                    let mut whole = whole.borrow_mut();
                    if phrase < whole.len() {
                        whole.remove(phrase);
                    }
                }
                Input::Back(phrases) => {
                    writer.clear();
                    whole.borrow_mut().truncate(phrases);
                    tell(json!({ "type": "back" }));
                }
                Input::Stop => break,
                Input::Lost => return Err("microphone".to_string()),
            }
        }
        writer.finish()?;
        drop(writer);
        tell(json!({ "type": "done", "text": whole.borrow().join(" ") }));
        Ok(())
    })();
    if let Some(model) = &model {
        model.close();
    }
    stop_child(&recorder);
    result
}

fn stop_child(slot: &Mutex<Option<Child>>) {
    if let Some(mut child) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// "erase N" and "back N" forget phrases and go on; "stop" writes what is left; anything else, or whoever started it going away, throws it out.
fn follow_orders(sender: Sender<Input>, model: Option<Arc<models::Model>>, recorder: Arc<Mutex<Option<Child>>>) {
    thread::spawn(move || {
        for order in std::io::stdin().lock().lines() {
            let Ok(order) = order else { break };
            if order == "stop" {
                let _ = sender.send(Input::Stop);
                return;
            }
            let input = match order.split_once(' ').map(|(name, phrase)| (name, phrase.parse())) {
                Some(("erase", Ok(phrase))) => Input::Erase(phrase),
                Some(("back", Ok(phrases))) => Input::Back(phrases),
                _ => break,
            };
            let _ = sender.send(input);
        }
        // Clean up child processes before exiting so neither ditando-model nor pw-record lingers.
        if let Some(model) = model {
            model.close();
        }
        stop_child(&recorder);
        let _ = std::fs::remove_file(models::recording());
        std::process::exit(0);
    });
}

fn record(microphone: Option<&str>, sender: Sender<Input>) -> Result<Child, String> {
    let mut command = Command::new("pw-record");
    command.args(["--raw", "--rate", "16000", "--channels", "1", "--format", "f32", "--latency", "20ms"]);
    if let Some(name) = microphone.filter(|name| !name.is_empty()) {
        command.args(["--target", name]);
    }
    #[cfg(target_os = "linux")]
    {
        let parent_pid = unsafe { libc::getpid() };
        unsafe {
            command.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if libc::getppid() != parent_pid {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    let mut recorder = command
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "microphone")?;
    let mut sound = recorder.stdout.take().ok_or("microphone")?;
    thread::spawn(move || {
        let mut bytes = [0; MOMENT * 4];
        while sound.read_exact(&mut bytes).is_ok() {
            let samples: Vec<f32> =
                bytes.as_chunks::<4>().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
            tell(json!({ "type": "level", "value": loudness(&samples) }));
            if sender.send(Input::Sound(samples)).is_err() {
                return;
            }
        }
        let _ = sender.send(Input::Lost);
    });
    Ok(recorder)
}

/// From the noise of a quiet room (-45 dB) to a clear voice (-17 dB).
fn loudness(samples: &[f32]) -> f32 {
    let power = samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    let level = (10.0 * (power + 1e-10).log10() + 45.0) / 28.0;
    (level.clamp(0.0, 1.0) * 100.0).round() / 100.0
}
