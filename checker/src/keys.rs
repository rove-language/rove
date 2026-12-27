//! Mistyped keys, like `row.prise` where the rest of the file says
//! `row.price`.
//!
//! What keys a dictionary has is only known once the program runs. But a
//! name that's written after a dot once, nowhere else in the file, and is
//! one slip away from another name in the file, is most likely a typing
//! mistake. It could still be right, so `rove check` shows a note.

use super::results::{expressions, parts};
use super::*;

/// The names a file uses, to compare a key with.
#[derive(Default)]
struct Names {
    /// Fields of types, names after a dot, and keys.
    keys: HashMap<String, usize>,
    /// Words in text, like the columns in SQL.
    words: HashSet<String>,
}

pub(super) fn mistyped_keys(statements: &[Stmt], checker: &mut Checker) {
    if checker.keys_read.is_empty() {
        return;
    }
    let mut names = Names::default();
    names.statements(statements);
    for field in &checker.info.fields {
        // The type says it's right.
        *names.keys.entry(field.clone()).or_default() += 2;
    }
    let mut known: Vec<&String> = names.keys.keys().collect();
    known.sort_unstable();
    let mut told = HashSet::new();
    for name in std::mem::take(&mut checker.keys_read) {
        if names.keys.get(&name.text).is_some_and(|times| *times > 1) || names.words.contains(&name.text) {
            continue;
        }
        let near = known.iter().filter(|other| mistyped(&name.text, other));
        if let Some(near) = near.max_by_key(|other| names.keys[**other].min(2)) {
            // When each is there once, either can be the mistake.
            if names.keys[*near] == 1 && !told.insert(name.text.clone()) | told.contains(*near) {
                continue;
            }
            let mut note = error(format!("nothing else here is called \"{}\".", name.text), name.span)
                .with_pointer(format!("did you mean \".{near}\"?"));
            note.when = rove_reader::error::When::Note;
            checker.notes.push(note);
        }
    }
}

impl Names {
    fn key(&mut self, name: &str) {
        *self.keys.entry(name.to_string()).or_default() += 1;
    }

    fn text(&mut self, text: &str) {
        let words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
        self.words.extend(words.filter(|w| !w.is_empty()).map(str::to_string));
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
/// "score"? A short word, or one with another ending ("name", "names" and
/// "named", "value1" and "value2"), may well be right.
fn mistyped(word: &str, name: &str) -> bool {
    let start = |word: &str| word.chars().take(word.chars().count() - 1).collect::<String>();
    word.len() > 4
        && name.len() > 4
        && !word.starts_with(&start(name))
        && !name.starts_with(&start(word))
        && edit_distance(word, name) == 1
}
