//! Cuts what is said at the pauses and writes each phrase in the language it was spoken in: the
//! model takes only one language at a time. Until the pause, the words so far come as they are said.

use crate::models::Model;
use tinyasr::{Event, Models, Options, Session, Transcription, Word, lid};

pub const SAMPLE_RATE: usize = 16_000;

/// How often the sound is checked for a pause.
const STEP: usize = SAMPLE_RATE * 3 / 10;
/// Silence that ends a phrase. A breath in the middle of a sentence is shorter.
const PAUSE: usize = SAMPLE_RATE;
/// A phrase with no pause at all is written after this long.
const LONGEST: usize = 60 * SAMPLE_RATE;
/// Less sure than this, the language of the phrase before is the better guess.
const ENOUGH_PROBABILITY: f32 = 0.7;
/// The live text waits to be sure of the language, but no longer than this much speech.
const LIVE_LANGUAGE_SECONDS: f32 = 2.0;
/// How sure it must be before that: "E aí, testando" begins like English.
const EARLY_PROBABILITY: f32 = 0.85;
/// Seconds of speech at which it listens for the language again: the first second can mislead.
const LANGUAGE_CHECKS: [f32; 4] = [1.0, 2.0, 3.0, 5.0];

pub struct Ears<'m> {
    pub detector: &'m lid::Model,
    pub packs: &'m [Models],
    pub languages: &'m [String],
    pub live: bool,
    /// Writes the finished phrases in place of TinyASR, which still gives the live text.
    pub model: Option<&'m Model>,
}

impl<'m> Ears<'m> {
    fn speech_seconds(&self, sound: &[f32]) -> f32 {
        let ranges = self.detector.speech_ranges(sound).unwrap_or_default();
        ranges.iter().map(|(start, end)| end - start).sum::<usize>() as f32 / SAMPLE_RATE as f32
    }

    fn pack(&self, language: &str) -> Result<&'m Models, String> {
        let has = |pack: &&Models| pack.langs().contains(&language);
        self.packs.iter().find(has).ok_or_else(|| format!("no pack for {language}"))
    }

    fn transcribe(&self, sound: &[f32], language: &str) -> Result<String, String> {
        let mut file = Transcription::new(self.pack(language)?, language, tinyasr::DEFAULT_BEAM)?;
        file.push(sound);
        file.finish();
        Ok(file.map(|words| text_of(&words)).collect::<String>().trim().to_string())
    }
}

/// What to show: the words of the phrase still being said, or a phrase that is ready.
pub enum Heard {
    Interim(String),
    Text(String),
    /// The chosen model did not answer (with the reason code): TinyASR wrote the phrase.
    Fallback(String),
}

struct Live<'m> {
    session: Session<'m>,
    language: String,
    fed: usize,
    settled: String,
    changing: String,
}

impl Live<'_> {
    fn push(&mut self, sound: &[f32]) -> String {
        for event in self.session.push(sound) {
            match event {
                Event::Commit(words) => {
                    self.settled += &text_of(&words);
                    self.changing.clear();
                }
                // It closes every guess with a period, also in the middle of the sentence.
                Event::Partial { open, tail } => {
                    self.changing = text_of(&open).trim_end_matches('.').to_string() + &text_of(&tail)
                }
                _ => {}
            }
        }
        format!("{}{}", self.settled, self.changing).trim().to_string()
    }
}

pub struct PhraseWriter<'m, F: FnMut(Heard)> {
    ears: Ears<'m>,
    tell: F,
    sound: Vec<f32>,
    unchecked: usize,
    speaking: bool,
    language: String,
    live: Option<Live<'m>>,
    checks: usize,
    interim: String,
}

impl<'m, F: FnMut(Heard)> PhraseWriter<'m, F> {
    pub fn new(ears: Ears<'m>, tell: F) -> Self {
        let language = ears.languages[0].clone();
        PhraseWriter {
            ears,
            tell,
            sound: Vec::new(),
            unchecked: 0,
            speaking: false,
            language,
            live: None,
            checks: 0,
            interim: String::new(),
        }
    }

    pub fn push(&mut self, samples: &[f32]) -> Result<(), String> {
        self.sound.extend_from_slice(samples);
        self.unchecked += samples.len();
        if self.unchecked < STEP {
            return Ok(());
        }
        self.unchecked = 0;
        let last = &self.sound[self.sound.len().saturating_sub(PAUSE)..];
        let quiet = self.ears.speech_seconds(last) == 0.0;
        self.speaking |= !quiet;
        if self.speaking && (quiet || self.sound.len() >= LONGEST) {
            self.write()
        } else if self.speaking {
            self.follow()
        } else {
            // Before the voice starts, only the last moment is kept: a first word may be in it.
            self.sound.drain(..self.sound.len().saturating_sub(PAUSE));
            Ok(())
        }
    }

    /// Forgets the phrase being said and goes on listening.
    pub fn clear(&mut self) {
        self.sound.clear();
        self.unchecked = 0;
        self.speaking = false;
        self.live = None;
        self.checks = 0;
        self.interim.clear();
    }

    pub fn finish(&mut self) -> Result<(), String> {
        if self.speaking || self.ears.speech_seconds(&self.sound) > 0.0 { self.write() } else { Ok(()) }
    }

    fn write(&mut self) -> Result<(), String> {
        let phrase = std::mem::take(&mut self.sound);
        self.speaking = false;
        self.live = None;
        self.checks = 0;
        let said = self.ears.speech_seconds(&phrase);
        self.hear_language(&phrase, said, ENOUGH_PROBABILITY);
        let text = match self.ears.model.map(|model| model.transcribe(&phrase, &self.language)) {
            Some(Ok(text)) => text,
            Some(Err(code)) => {
                let text = self.ears.transcribe(&phrase, &self.language).map_err(|_| code.clone())?;
                (self.tell)(Heard::Fallback(code));
                text
            }
            None => self.ears.transcribe(&phrase, &self.language)?,
        };
        self.interim.clear();
        (self.tell)(if text.is_empty() { Heard::Interim(text) } else { Heard::Text(text) });
        Ok(())
    }

    fn follow(&mut self) -> Result<(), String> {
        if !self.ears.live {
            return Ok(());
        }
        if self.ears.languages.len() > 1 && self.checks < LANGUAGE_CHECKS.len() {
            let sound = std::mem::take(&mut self.sound);
            let said = self.ears.speech_seconds(&sound);
            // With enough speech its best guess will do to begin: the next checks set it right.
            let early = if said < LIVE_LANGUAGE_SECONDS { EARLY_PROBABILITY } else { 0.0 };
            let enough = if self.live.is_some() { ENOUGH_PROBABILITY } else { early };
            let due = said >= LANGUAGE_CHECKS[self.checks];
            let sure = due && self.hear_language(&sound, said, enough);
            self.sound = sound;
            if self.live.is_none() && !sure && said < LIVE_LANGUAGE_SECONDS {
                return Ok(());
            }
            if due {
                self.checks = LANGUAGE_CHECKS.iter().filter(|seconds| **seconds <= said).count();
            }
        }
        // Taken for another language at first ("E aí, testando"): the phrase is written anew.
        if self.live.as_ref().is_some_and(|live| live.language != self.language) {
            self.live = None;
        }
        if self.live.is_none() {
            // Another model may write a language that has no pack for the live text.
            if self.ears.model.is_some() && self.ears.pack(&self.language).is_err() {
                return Ok(());
            }
            let options = Options { beam: 1, low_cpu: true, ..Options::default() };
            self.live = Some(Live {
                session: Session::new(self.ears.pack(&self.language)?, &self.language, options)?,
                language: self.language.clone(),
                fed: 0,
                settled: String::new(),
                changing: String::new(),
            });
        }
        let Some(live) = &mut self.live else { return Ok(()) };
        let text = live.push(&self.sound[live.fed..]);
        live.fed = self.sound.len();
        if !text.is_empty() && text != self.interim {
            self.interim.clone_from(&text);
            (self.tell)(Heard::Interim(text));
        }
        Ok(())
    }

    /// Moves to the language of the phrase; false when it is too short or unclear to tell.
    fn hear_language(&mut self, phrase: &[f32], said: f32, enough: f32) -> bool {
        if self.ears.languages.len() == 1 {
            return true;
        }
        if said < LANGUAGE_CHECKS[0] {
            return false;
        }
        let candidates: Vec<&str> = self.ears.languages.iter().map(String::as_str).collect();
        match self.ears.detector.detect(phrase, &candidates) {
            Some((language, probability)) if probability >= enough => {
                self.language = language;
                true
            }
            _ => false,
        }
    }
}

fn text_of(words: &[Word]) -> String {
    words.iter().map(|word| format!("{}{}", if word.join { "" } else { " " }, word.text)).collect()
}
