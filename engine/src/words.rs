//! The person's own words, in `~/.config/ditando/words.json`: names and terms the model does not know
//! and writes as they sound ("Firevalue Gap", "Nazdaq").

use serde_json::Value;
use std::fs;

pub struct Words(Vec<Word>);

struct Word {
    /// As it must be written.
    written: String,
    letters: Vec<char>,
    /// What the model writes in its place, when that is too far from it to be guessed.
    heard: Vec<Vec<char>>,
    /// The most words it, or what is heard, takes.
    length: usize,
}

/// Wrong letters allowed: few enough that no ordinary words come this close.
fn allowed(letters: &[char]) -> usize {
    match letters.len() {
        // "Orca" is one letter away from too many words.
        0..6 => 0,
        6..12 => 1,
        _ => 3,
    }
}

impl Words {
    /// None when there is no list, or it cannot be read: dictating goes on without it.
    pub fn open() -> Self {
        let text = fs::read_to_string(crate::models::config().join("words.json")).unwrap_or_default();
        Self::read(&serde_json::from_str(&text).unwrap_or_default())
    }

    fn read(list: &Value) -> Self {
        let words = list.as_array().into_iter().flatten().filter_map(|entry| {
            let written = entry["word"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
            let letters = letters_of(&written);
            let heard: Vec<&str> =
                entry["heard"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let count = |text: &str| text.split_whitespace().count();
            let length = heard.iter().map(|text| count(text)).fold(count(&written) + 1, usize::max);
            let heard = heard.into_iter().map(letters_of).filter(|letters| !letters.is_empty()).collect();
            (!letters.is_empty()).then_some(Word { written, letters, heard, length })
        });
        Words(words.collect())
    }

    /// Puts the right spelling where the text sounds almost exactly like one of the words.
    pub fn fix(&self, text: &str) -> String {
        let words: Vec<&str> = text.split(' ').collect();
        let mut fixed: Vec<String> = Vec::new();
        let mut at = 0;
        while at < words.len() {
            let mut best: Option<(&Word, usize, usize)> = None;
            for word in &self.0 {
                for count in 1..=word.length.min(words.len() - at) {
                    let said = &words[at..at + count];
                    // A sentence that ends in the middle is not one term.
                    if said[..count - 1].iter().any(|word| word.ends_with(['.', ',', ';', ':', '!', '?'])) {
                        break;
                    }
                    let wrong = word.mistakes(said);
                    if wrong > allowed(&word.letters) || best.is_some_and(|(_, _, least)| wrong >= least) {
                        continue;
                    }
                    // The first word only got in the way: "a stop loss".
                    if count > 1 && word.mistakes(&said[1..]) <= wrong {
                        continue;
                    }
                    best = Some((word, count, wrong));
                }
            }
            let Some((word, count, _)) = best else {
                fixed.push(words[at].to_string());
                at += 1;
                continue;
            };
            let said = words[at..at + count].join(" ");
            let start = said.len() - said.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
            let end = said.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
            let plural = if is_plural(&letters_of(&said), &word.letters) { "s" } else { "" };
            fixed.push(format!("{}{}{plural}{}", &said[..start], word.written, &said[end..]));
            at += count;
        }
        fixed.join(" ")
    }
}

impl Word {
    fn mistakes(&self, said: &[&str]) -> usize {
        let heard = letters_of(&said.concat());
        if is_plural(&heard, &self.letters) || self.heard.contains(&heard) {
            return 0;
        }
        distance(&heard, &self.letters)
    }
}

fn is_plural(heard: &[char], letters: &[char]) -> bool {
    heard.len() == letters.len() + 1 && heard.last() == Some(&'s') && heard.starts_with(letters)
}

fn letters_of(text: &str) -> Vec<char> {
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(plain).collect()
}

fn plain(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Letters to add, drop, change or swap with the next to turn one into the other.
fn distance(from: &[char], to: &[char]) -> usize {
    let mut rows = vec![(0..=to.len()).collect::<Vec<_>>()];
    for i in 1..=from.len() {
        let mut row = vec![i];
        for j in 1..=to.len() {
            let same = usize::from(from[i - 1] != to[j - 1]);
            let mut least = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + same);
            if i > 1 && j > 1 && from[i - 1] == to[j - 2] && from[i - 2] == to[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            row.push(least);
        }
        rows.push(row);
    }
    rows[from.len()][to.len()]
}

#[cfg(test)]
mod tests {
    use super::Words;
    use serde_json::json;

    fn words() -> Words {
        Words::read(&json!([
            { "word": "Fair Value Gap" }, { "word": "Stop Loss" }, { "word": "Take Profit" }, { "word": "Nasdaq" },
            { "word": "Orca" }, { "word": "Groma", "heard": ["Croma", "gro má"] }, { "word": " " }, 7
        ]))
    }

    #[test]
    fn spells_the_words() {
        for (heard, written) in [
            ("comprar Nazdaq neste Firevalue Gap.", "comprar Nasdaq neste Fair Value Gap."),
            ("coloquei o sto loss, e saí", "coloquei o Stop Loss, e saí"),
            ("dois fair value gaps (nazdaq)", "dois Fair Value Gaps (Nasdaq)"),
            ("abre a orca", "abre a Orca"),
            ("usa o Croma, ou o gro má?", "usa o Groma, ou o Groma?"),
        ] {
            assert_eq!(words().fix(heard), written);
        }
    }

    #[test]
    fn leaves_the_rest_alone() {
        for text in ["two stop losses", "take the profit", "Não parei. Loss é loss", "a orla e a arca", "goma", ""] {
            assert_eq!(words().fix(text), text);
        }
    }

    #[test]
    fn goes_on_without_a_list() {
        assert_eq!(Words::read(&json!({ "word": "x" })).fix("Nazdaq  sim"), "Nazdaq  sim");
    }
}
