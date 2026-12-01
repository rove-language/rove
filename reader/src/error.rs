use std::fmt;

use crate::span::Span;

/// When a problem was found. Rove prints "Error:" for problems caught
/// before the program starts and "Stopped:" for ones hit while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    BeforeRunning,
    WhileRunning,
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
/// another) turn `a` into `b`. This is the classic Levenshtein distance.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    // `row[j]` is the distance between what we've seen of `a` and b[..j].
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let replace = diagonal + usize::from(ca != b[j]);
            diagonal = row[j + 1];
            row[j + 1] = replace.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[b.len()]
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
