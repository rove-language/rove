use std::fmt;

use crate::span::Span;

/// When a problem was found. Rove prints "Error:" for problems caught
/// before the program starts and "Stopped:" for ones hit while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    BeforeRunning,
    WhileRunning,
    /// Not a mistake, but worth a look: the program still runs.
    Note,
}

/// A mistake in a Rove program, explained in plain English.
///
/// The message should make sense to someone who has never seen a compiler
/// error before. `pointer` is a short note drawn after the ^^^ marks (we use
/// it for "did you mean ...?"), and `fix` is a suggestion printed underneath.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoveError {
    pub when: When,
    pub message: String,
    pub span: Option<Span>,
    pub pointer: Option<String>,
    pub fix: Option<String>,
}

impl RoveError {
    /// An error found while reading, so always `When::BeforeRunning`.
    pub fn new(message: impl Into<String>, span: Span) -> RoveError {
        RoveError {
            when: When::BeforeRunning,
            message: message.into(),
            span: Some(span),
            pointer: None,
            fix: None,
        }
    }

    pub fn with_fix(mut self, fix: impl Into<String>) -> RoveError {
        self.fix = Some(fix.into());
        self
    }

    pub fn with_pointer(mut self, pointer: impl Into<String>) -> RoveError {
        self.pointer = Some(pointer.into());
        self
    }

    /// The full report, with the line of code and marks under the problem:
    ///
    /// ```text
    /// Error: a single = stores a value. To compare two values, use ==.
    ///   --> missing_colon.rv, line 2
    ///    |
    ///  2 | if age = 12:
    ///    |        ^
    /// ```
    pub fn report(&self, filename: &str, source: &str) -> String {
        let label = match self.when {
            When::BeforeRunning => "Error",
            When::WhileRunning => "Stopped",
            When::Note => "Note",
        };
        let mut out = vec![format!("{label}: {}", self.message)];

        if let Some(span) = self.span {
            out.push(format!("  --> {filename}, line {}", span.line));
            if let Some(code) = source.split('\n').nth(span.line - 1) {
                let num = span.line.to_string();
                let pad = " ".repeat(num.len());
                let mut marks = " ".repeat(span.col - 1) + &"^".repeat(span.len);
                if let Some(pointer) = &self.pointer {
                    marks.push(' ');
                    marks.push_str(pointer);
                }
                out.push(format!(" {pad} |"));
                out.push(format!(" {num} | {}", code.trim_end()));
                out.push(format!(" {pad} | {marks}"));
            }
        }

        if let Some(fix) = &self.fix {
            let mut lines = fix.lines();
            out.push(String::new());
            out.push(format!("  Fix: {}", lines.next().unwrap_or("")));
            for more in lines {
                out.push(format!("       {more}"));
            }
        }
        out.join("\n")
    }
}

impl fmt::Display for RoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for RoveError {}

/// Pick the option that looks most like `word`, to catch typos.
///
/// Two words count as close when it takes at most one edit for every three
/// letters to turn one into the other: "frut" -> "fruit", "retrun" -> "return".
pub fn did_you_mean<'a>(word: &str, options: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut best: Option<(usize, &str)> = None;
    for option in options {
        if option == word {
            continue;
        }
        let distance = edit_distance(word, option);
        let longest = word.chars().count().max(option.chars().count());
        let close_enough = distance * 3 <= longest;
        if close_enough && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, option));
        }
    }
    best.map(|(_, option)| option.to_string())
}

/// How many single-letter changes (add, remove or swap one letter for
/// another, or swap two letters next to each other) turn `a` into `b`.
/// This is the "optimal string alignment" distance, so "srot" is one
/// change away from "sort".
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    // `d[i][j]` is the distance between a[..i] and b[..j].
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    d[0] = (0..=b.len()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_close_words() {
        assert_eq!(did_you_mean("frut", ["fruits", "fruit"]), Some("fruit".into()));
        assert_eq!(did_you_mean("hihg_first", ["low_first", "high_first"]), Some("high_first".into()));
        assert_eq!(did_you_mean("retrun", ["return", "let"]), Some("return".into()));
    }

    #[test]
    fn ignores_words_that_are_too_different() {
        assert_eq!(did_you_mean("banana", ["return", "let"]), None);
        assert_eq!(did_you_mean("x", ["y"]), None);
    }

    #[test]
    fn edit_distance_basics() {
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("same", "same"), 0);
        assert_eq!(edit_distance("srot", "sort"), 1);
    }

    #[test]
    fn report_points_at_the_problem() {
        let source = "let age = 12\nif age = 12:\n    print(age)\n";
        let err = RoveError::new("a single = stores a value.", Span::new(2, 8, 1))
            .with_fix("use ==\nlike this: if age == 12:");
        let expected = "\
Error: a single = stores a value.
  --> test.rv, line 2
   |
 2 | if age = 12:
   |        ^

  Fix: use ==
       like this: if age == 12:";
        assert_eq!(err.report("test.rv", source), expected);
    }
}
