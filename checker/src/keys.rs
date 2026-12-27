//! Mistyped keys, like `row.prise` where the rest of the program says
//! `row.price`.
//!
//! What keys a dictionary has is only known once the program runs. But a
//! name that's written after a dot once, nowhere else in the file or in the
//! files it uses, and is one slip away from another name there, is most
//! likely a typing mistake. It could still be right, so `rove check` shows a
//! note.

use super::results::{expressions, parts};
use super::*;

/// The names a file uses, to compare a key with.
#[derive(Default)]
struct Names {
    /// Fields of types, names after a dot, and keys.
    keys: HashMap<String, usize>,
    /// Words in text, like the columns in SQL.
    words: HashSet<String>,
    /// The words in text that reads from a database.
    columns: HashSet<String>,
}

pub(super) fn mistyped_keys(statements: &[Stmt], checker: &mut Checker) {
    let mut names = Names::default();
    names.statements(statements);
    let mut elsewhere: HashMap<String, bool> = HashMap::new();
    for import in checker.imports.values() {
        if let Import::Rove(offers) = import {
            for (name, sure) in &offers.keys {
                *elsewhere.entry(name.clone()).or_default() |= *sure;
            }
        }
    }
    for field in &checker.info.fields {
        // The type says it's right.
        *names.keys.entry(field.clone()).or_default() += 2;
    }
    for name in checker.info.types.values().filter(|t| t.dict).flat_map(|t| &t.fields) {
        *names.keys.entry(name.name.clone()).or_default() += 2;
    }
    let mut known: HashMap<&String, usize> = names.keys.iter().map(|(name, times)| (name, *times)).collect();
    known.extend(elsewhere.iter().filter(|(_, sure)| **sure).map(|(name, _)| (name, 2)));
    let mut sorted: Vec<&String> = known.keys().copied().collect();
    sorted.sort_unstable();
    let mut told = HashSet::new();
    for name in std::mem::take(&mut checker.keys_read) {
        if names.keys.get(&name.text).is_some_and(|times| *times > 1)
            || names.words.contains(&name.text)
            || elsewhere.contains_key(&name.text)
        {
            continue;
        }
        let near = sorted.iter().filter(|other| mistyped(&name.text, other));
        if let Some(near) = near.max_by_key(|other| known[**other].min(2)) {
            // When each is there once, either can be the mistake.
            if known[*near] == 1 && !told.insert(name.text.clone()) | told.contains(*near) {
                continue;
            }
            let mut note = error(format!("nothing else here is called \"{}\".", name.text), name.span)
                .with_pointer(format!("did you mean \".{near}\"?"));
            note.when = rove_reader::error::When::Note;
            checker.notes.push(note);
        }
    }
    let sure: Vec<String> = names.keys.into_iter().filter(|(_, times)| *times > 1).map(|(name, _)| name).collect();
    checker.info.keys = elsewhere;
    for word in names.columns {
        checker.info.keys.entry(word).or_default();
    }
    for name in sure {
        checker.info.keys.insert(name, true);
    }
}

impl Names {
    fn key(&mut self, name: &str) {
        *self.keys.entry(name.to_string()).or_default() += 1;
    }

    fn text(&mut self, text: &str) {
        let words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        let words: Vec<String> = words.filter(|w| !w.is_empty()).map(str::to_string).collect();
        if text.contains("SELECT ") {
            self.columns.extend(words.iter().cloned());
        }
        self.words.extend(words);
    }

    fn statements(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            for expr in expressions(stmt) {
                self.expr(expr);
            }
            for block in rove_reader::lower::blocks(stmt) {
                self.statements(block);
            }
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Text(text) => self.text(text),
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Plain(text) = part {
                        self.text(text);
                    }
                }
            }
            ExprKind::Dict(pairs) => {
                for (key, _) in pairs {
                    if let ExprKind::Text(name) = &key.kind {
                        // Here it's made, so it's right.
                        *self.keys.entry(name.clone()).or_default() += 2;
                    }
                }
            }
            ExprKind::Index { index, .. } => {
                if let ExprKind::Text(name) = &index.kind {
                    self.key(name);
                }
            }
            ExprKind::Field { name, .. } | ExprKind::Named { name, .. } => self.key(&name.text),
            ExprKind::Lambda { body, .. } => self.expr(body),
            _ => {}
        }
        for part in parts(expr) {
            self.expr(part);
        }
    }
}

/// Is `word` most likely `name` with one slip, like "scoer" or "scpre" for
/// "score"? One with another ending ("name", "names" and "named", "value1"
/// and "value2") may well be right, and so may a short one, unless it has
/// the same letters, like "nmae".
fn mistyped(word: &str, name: &str) -> bool {
    let start = |word: &str| word.chars().take(word.chars().count() - 1).collect::<String>();
    let letters = |word: &str| {
        let mut letters: Vec<char> = word.chars().collect();
        letters.sort_unstable();
        letters
    };
    let short = word.len() < 5 || name.len() < 5;
    !(short && (word.len() < 3 || letters(word) != letters(name) || REAL_WORDS.contains(&word)))
        && !word.starts_with(&start(name))
        && !name.starts_with(&start(word))
        && edit_distance(word, name) == 1
}

/// Short words that are another word with two letters swapped.
const REAL_WORDS: [&str; 8] = ["form", "from", "own", "won", "two", "tow", "trial", "trail"];
