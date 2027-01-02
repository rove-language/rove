//! `rove check --fix`: write what was meant.
//!
//! Most mistakes in new Rove code are habits from another language: `None`,
//! `elif`, `len(x)`, `x in xs`. What those mean is never in doubt, so Rove can
//! put them right itself. Each change starts at a mistake that `rove check`
//! found, so a program without mistakes is never touched, and a change that
//! leaves the mistake where it was is taken back.
//!
//! Only what has one meaning is changed. `sorted(xs)`, for one, is left
//! alone: it makes a copy, and Rove's `sort(xs)` can change `xs` itself.

use std::collections::BTreeSet;

use rove_reader::error::did_you_mean;
use rove_reader::RoveError;

/// Most rounds of changes to one file. A round changes every line that has a
/// mistake, and a line seldom has more than a few.
const ROUNDS: usize = 60;

/// Changes `text` until `mistakes_in` finds nothing more to change. Gives
/// back nothing when there was nothing.
pub fn fix(text: &str, mistakes_in: impl Fn(&str) -> Vec<RoveError>) -> Option<String> {
    let mut file = File { lines: text.split('\n').map(|l| l.chars().collect()).collect() };
    let mut left_alone: BTreeSet<(String, String, usize)> = BTreeSet::new();
    let mut mistakes = mistakes_in(text);
    for _ in 0..ROUNDS {
        // From the bottom up, so that a new line doesn't move the places of
        // the mistakes still to come.
        let mut places: Vec<(usize, usize, &RoveError)> =
            mistakes.iter().filter_map(|m| m.span.map(|s| (s.line - 1, s.col - 1, m))).collect();
        places.sort_by_key(|&(line, col, _)| (line, col));
        places.dedup_by_key(|&mut (line, ..)| line);
        let before = file.clone();
        let mut tried = Vec::new();
        for (row, col, mistake) in places.into_iter().rev() {
            let Some(line) = file.lines.get(row) else { continue };
            // Changed already, by what was meant on another line: the next round
            // looks at it again.
            if before.lines.get(row) != Some(line) {
                continue;
            }
            let key = (string(line), mistake.message.clone(), col);
            if left_alone.contains(&key) {
                continue;
            }
            let was = file.clone();
            if file.change(row, col, mistake).is_some() && file.text() != was.text() {
                tried.push(key);
            } else {
                file = was;
            }
        }
        if tried.is_empty() {
            break;
        }
        let after = mistakes_in(&file.text());
        // A change that only moved the trouble isn't what was meant.
        let still: Vec<_> = tried
            .iter()
            .filter(|(line, message, col)| {
                after.iter().any(|m| {
                    m.message == *message
                        && m.span.is_some_and(|s| {
                            s.col - 1 == *col
                                && file.lines.get(s.line - 1).is_some_and(|l| string(l) == *line)
                        })
                })
            })
            .cloned()
            .collect();
        if !still.is_empty() {
            file = before;
            left_alone.extend(still);
            continue;
        }
        mistakes = after;
    }
    (file.text() != text).then(|| file.text())
}

/// The file being changed, each line as its characters.
#[derive(Clone)]
struct File {
    lines: Vec<Vec<char>>,
}

/// Names from other languages that are the same thing in Rove.
const NAMES: [(&str, &str); 6] = [
    ("None", "nothing"),
    ("null", "nothing"),
    ("undefined", "nothing"),
    ("nil", "nothing"),
    ("True", "true"),
    ("False", "false"),
];

/// Built-ins that are called the same way.
const CALLS: [(&str, &str); 6] = [
    ("str", "text"),
    ("String", "text"),
    ("int", "number"),
    ("float", "number"),
    ("Number", "number"),
    ("parseFloat", "number"),
];

/// Python's libraries that a program in Rove does without.
const ONLY_PYTHON: [&str; 6] = ["typing", "collections", "dataclasses", "__future__", "enum", "abc"];

/// What JavaScript's Math and Rove's math call the same.
const MATH: [&str; 6] = ["abs", "floor", "ceil", "sqrt", "pow", "exp"];

const KINDS: [(&str, &str); 7] = [
    ("str", "text"),
    ("string", "text"),
    ("String", "text"),
    ("int", "number"),
    ("float", "number"),
    ("boolean", "bool"),
    ("object", "dict"),
];

const ACTIONS: [(&str, &str); 18] = [
    ("append", "add"),
    ("push", "add"),
    ("startswith", "starts_with"),
    ("startsWith", "starts_with"),
    ("endswith", "ends_with"),
    ("endsWith", "ends_with"),
    ("toUpperCase", "upper"),
    ("toLowerCase", "lower"),
    ("to_upper", "upper"),
    ("to_lower", "lower"),
    ("strip", "trim"),
    ("includes", "contains"),
    ("has", "contains"),
    ("has_key", "contains"),
    ("hasOwnProperty", "contains"),
    ("replaceAll", "replace"),
    ("entries", "items"),
    ("splitlines", "lines"),
];

fn look_up(table: &[(&str, &'static str)], word: &str) -> Option<&'static str> {
    table.iter().find(|(from, _)| *from == word).map(|(_, to)| *to)
}

fn string(chars: &[char]) -> String {
    chars.iter().collect()
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The name that starts at `at`.
fn word_at(line: &[char], at: usize) -> String {
    line.iter().skip(at).take_while(|c| is_word(**c)).collect()
}

fn starts(line: &[char], at: usize, with: &str) -> bool {
    at <= line.len()
        && line[at..].iter().zip(with.chars()).filter(|(a, b)| **a == *b).count() == with.chars().count()
}

fn skip_spaces(line: &[char], mut at: usize) -> usize {
    while line.get(at) == Some(&' ') {
        at += 1;
    }
    at
}

/// Which characters are code, and which are inside text or a comment.
fn code(line: &[char]) -> Vec<bool> {
    let mut out = Vec::with_capacity(line.len());
    let mut at = 0;
    while at < line.len() {
        match line[at] {
            '"' => {
                let end = text_end(line, at).unwrap_or(line.len());
                out.resize(end.min(line.len()), false);
                at = end;
            }
            '#' => {
                out.resize(line.len(), false);
                at = line.len();
            }
            _ => {
                out.push(true);
                at += 1;
            }
        }
    }
    out
}

/// Just after the text whose opening quote is at `at`. Text can hold
/// { } with more text inside.
fn text_end(line: &[char], at: usize) -> Option<usize> {
    let quote = line[at];
    let (mut i, mut depth) = (at + 1, 0);
    while i < line.len() {
        match line[i] {
            '\\' => i += 1,
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            c if c == quote && depth == 0 => return Some(i + 1),
            '"' if depth > 0 => i = text_end(line, i)? - 1,
            _ => {}
        }
        i += 1;
    }
    None
}

/// Just after the bracket that closes the one at `at`.
fn closed(line: &[char], at: usize) -> Option<usize> {
    let code = code(line);
    let mut depth = 0;
    for i in at..line.len() {
        if code[i] {
            match line[i] {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Just after the value at `at`: a name, number, text or something in
/// brackets, and every .field, (call) and [item] that follows it.
fn value_end(line: &[char], at: usize) -> Option<usize> {
    let first = *line.get(at)?;
    let mut i = match first {
        '"' => text_end(line, at)?,
        '(' | '[' | '{' => closed(line, at)?,
        '-' => return value_end(line, at + 1),
        c if is_word(c) => at + word_at(line, at).chars().count(),
        _ => return None,
    };
    loop {
        match line.get(i) {
            Some('(' | '[') => i = closed(line, i)?,
            Some('.') if line.get(i + 1).is_some_and(|c| is_word(*c)) => {
                i += 1 + word_at(line, i + 1).chars().count()
            }
            _ => return Some(i),
        }
    }
}

/// Where the value that ends just before `end` starts.
fn value_start(line: &[char], end: usize) -> Option<usize> {
    // What comes after it may belong to it too, like the .b in a.b.
    let line = &line[..end];
    let code = code(line);
    (0..end)
        .filter(|&i| {
            let fresh = i == 0
                || !(is_word(line[i - 1])
                    || line[i - 1] == '.'
                    || !code[i - 1] && !code[i] && i > 0 && line[i - 1] != '"');
            fresh && line[i] != '-' && (code[i] || line[i] == '"')
        })
        .find(|&i| {
            // A bracket right after a name belongs to the name.
            value_end(line, i) == Some(end) && !is_keyword(&word_at(line, i))
        })
}

fn is_keyword(word: &str) -> bool {
    rove_reader::token::KEYWORDS.contains(&word) && !["true", "false", "nothing"].contains(&word)
}

/// The whole expression around `at`: as far as the brackets, commas or words
/// like `return` on both sides of it. `at` itself is skipped.
fn around(line: &[char], at: usize, stops: &[&str]) -> (usize, usize) {
    let code = code(line);
    let (mut from, mut depth) = (at, 0);
    while from > 0 {
        let i = from - 1;
        if code[i] {
            match line[i] {
                ')' | ']' | '}' => depth += 1,
                '(' | '[' | '{' if depth == 0 => break,
                '(' | '[' | '{' => depth -= 1,
                ',' | ';' if depth == 0 => break,
                '=' if depth == 0
                    && !matches!(line.get(i + 1), Some('='))
                    && (i == 0 || !"=!<>".contains(line[i - 1])) =>
                {
                    break
                }
                '>' if depth == 0 && i > 0 && line[i - 1] == '=' => break,
                _ => {}
            }
            if depth == 0 && is_word(line[i]) && (i == 0 || !is_word(line[i - 1]) && line[i - 1] != '.') {
                let word = word_at(line, i);
                if ["return", "expect", "if", "while", "needs", "promises"].contains(&word.as_str())
                    || stops.contains(&word.as_str())
                {
                    from = i + word.chars().count();
                    break;
                }
            }
        }
        from = i;
    }
    let (mut to, mut depth) = (at, 0);
    while to < line.len() {
        if code[to] {
            match line[to] {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => break,
                ')' | ']' | '}' => depth -= 1,
                ',' | ';' if depth == 0 => break,
                _ => {}
            }
            if depth == 0
                && is_word(line[to])
                && to > at
                && !is_word(line[to - 1])
                && stops.contains(&word_at(line, to).as_str())
            {
                break;
            }
        } else if line[to] == '#' {
            break;
        }
        to += 1;
    }
    while from < to && line[from] == ' ' {
        from += 1;
    }
    while to > from && line[to - 1] == ' ' {
        to -= 1;
    }
    (from, to)
}

/// The places of `what` outside text and brackets, from `from` to `to`.
fn places_of(line: &[char], from: usize, to: usize, what: &str) -> Vec<usize> {
    let code = code(line);
    let mut depth = 0;
    let mut out = Vec::new();
    for i in from..to.min(line.len()) {
        if !code[i] {
            continue;
        }
        match line[i] {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ if depth == 0 && starts(line, i, what) => {
                let word = what.starts_with(is_word);
                let end = i + what.chars().count();
                if !word || (i == 0 || !is_word(line[i - 1])) && !line.get(end).is_some_and(|c| is_word(*c)) {
                    out.push(i)
                }
            }
            _ => {}
        }
    }
    out
}

/// What's between commas, from `from` to `to`, without the spaces.
fn parts(line: &[char], from: usize, to: usize) -> Vec<String> {
    let mut at = from;
    let mut out = Vec::new();
    for comma in places_of(line, from, to, ",").into_iter().chain([to]) {
        out.push(string(&line[at..comma]).trim().to_string());
        at = comma + 1;
    }
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_word) && !text.starts_with(|c: char| c.is_ascii_digit())
}

/// A name, or a path like `app.users`: reading it twice changes nothing.
fn is_path(text: &str) -> bool {
    text.split('.').all(is_name)
}

/// One less than a number written out, or `text - 1`.
fn one_less(text: &str) -> String {
    match text.parse::<i64>() {
        Ok(n) => (n - 1).to_string(),
        Err(_) if text.contains(['+', '*', '/']) || !text.contains(' ') => format!("{text} - 1"),
        Err(_) => format!("({text}) - 1"),
    }
}

/// How Python says to show a value, as Rove's settings: ".2f", ",", ">8".
fn shown_as(format: &str) -> Option<String> {
    let mut settings = Vec::new();
    let mut rest = format;
    let side = match rest.chars().next()? {
        '>' => Some("right"),
        '<' => Some("left"),
        '^' => Some("center"),
        _ => None,
    };
    if side.is_some() {
        rest = &rest[1..];
    }
    let digits = |rest: &str| rest.chars().take_while(char::is_ascii_digit).count();
    let n = digits(rest);
    if n > 0 {
        if rest.starts_with('0') {
            return None;
        }
        // Python puts a number on the right by itself and text on the left,
        // and which this is can't be seen here.
        settings.push(format!("width: {}, align: {}", &rest[..n], side?));
        rest = &rest[n..];
    }
    if let Some(after) = rest.strip_prefix(',') {
        settings.push("commas: yes".into());
        rest = after;
    }
    if let Some(after) = rest.strip_prefix('.') {
        let n = digits(after);
        settings.insert(0, format!("digits: {}", after[..n].parse::<u32>().ok()?));
        rest = after[n..].strip_prefix('f')?;
    }
    (rest.trim_matches(['d', 's']).is_empty() && !settings.is_empty())
        .then(|| format!("<{}>", settings.join(", ")))
}

/// 'text' as "text".
fn in_double_quotes(inside: &[char], slots: bool) -> String {
    let mut out = String::from("\"");
    let mut i = 0;
    while i < inside.len() {
        match inside[i] {
            '\\' if inside.get(i + 1) == Some(&'\'') => {
                out.push('\'');
                i += 1;
            }
            '\\' => {
                out.push('\\');
                i += 1;
                out.extend(inside.get(i));
            }
            '"' => out.push_str("\\\""),
            c @ ('{' | '}') if !slots => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
        i += 1;
    }
    out.push('"');
    out
}

impl File {
    fn text(&self) -> String {
        self.lines.iter().map(|l| string(l)).collect::<Vec<_>>().join("\n")
    }

    fn put(&mut self, row: usize, from: usize, to: usize, with: &str) -> Option<()> {
        let line = self.lines.get_mut(row)?;
        if from > to || to > line.len() {
            return None;
        }
        line.splice(from..to, with.chars());
        Some(())
    }

    fn add_line(&mut self, row: usize, text: String) {
        self.lines.insert(row, text.chars().collect());
    }

    fn indent(&self, row: usize) -> usize {
        self.lines[row].iter().take_while(|c| **c == ' ').count()
    }

    fn is_blank(&self, row: usize) -> bool {
        let text = string(&self.lines[row]);
        text.trim().is_empty() || text.trim_start().starts_with('#')
    }

    /// The lines around this one that it's inside of, the nearest first.
    fn outside(&self, row: usize) -> Vec<String> {
        let mut indent = self.indent(row);
        let mut out = Vec::new();
        for above in (0..row).rev() {
            if !self.is_blank(above) && self.indent(above) < indent {
                indent = self.indent(above);
                out.push(string(&self.lines[above]).trim_start().to_string());
            }
        }
        out
    }

    /// The lines inside this one.
    fn inside(&self, row: usize) -> Vec<usize> {
        let indent = self.indent(row);
        (row + 1..self.lines.len())
            .take_while(|&r| self.is_blank(r) || self.indent(r) > indent)
            .filter(|&r| !self.is_blank(r))
            .collect()
    }

    /// What a function is for, in Python's three quotes, as comments.
    fn about(&mut self, row: usize, start: usize) -> Option<()> {
        let indent = " ".repeat(start);
        let mut first = string(&self.lines[row][start + 3..]);
        for at in row..self.lines.len() {
            let text = if at == row { std::mem::take(&mut first) } else { string(&self.lines[at]) };
            let (words, over) = match text.split_once("\"\"\"") {
                Some((words, rest)) if rest.trim().is_empty() => (words, true),
                Some(_) => return None,
                None => (&text[..], false),
            };
            let words = words.trim();
            self.lines[at] =
                if words.is_empty() { String::new() } else { format!("{indent}# {words}") }.chars().collect();
            if over {
                return Some(());
            }
        }
        None
    }

    /// The line with no indent that this one belongs to, like its `fn`.
    fn top(&self, row: usize) -> usize {
        (0..=row).rev().find(|&r| self.indent(r) == 0 && !self.is_blank(r)).unwrap_or(0)
    }

    /// Is this line `name = ...`?
    fn sets(&self, row: usize, name: &str) -> bool {
        let line = &self.lines[row];
        let start = self.indent(row);
        word_at(line, start) == name && starts(line, skip_spaces(line, start + name.chars().count()), "= ")
    }

    /// `total = 0` as `var total = 0`. In Python a function's names are its
    /// own, so when this makes a name for the whole file, each function that
    /// sets the same one gets its own too. Without that, it would change the
    /// file's, and nobody would be told.
    fn make_new(&mut self, row: usize, name: &str) -> Option<()> {
        let start = self.indent(row);
        let outer = self.function(row);
        if self.used_outside(row, name) {
            return None;
        }
        self.put(row, start, start, "var ")?;
        let mut done = BTreeSet::new();
        for other in 0..self.lines.len() {
            // The functions inside the one this line is in, or all of them.
            let Some(own) = self.function(other) else { continue };
            if Some(own) == outer || outer.is_some_and(|outer| !self.inside(outer).contains(&own)) {
                continue;
            }
            let text = string(&self.lines[other]);
            if text.trim() == format!("global {name}") || text.trim() == format!("nonlocal {name}") {
                return None;
            }
            if !reads(&self.lines[own], name) && self.sets(other, name) && done.insert(own) {
                if self.used_outside(other, name) {
                    return None;
                }
                let start = self.indent(other);
                self.put(other, start, start, "var ")?;
            }
        }
        Some(())
    }

    /// Is a name that's first set here, in an if or a loop, used outside that
    /// too? Then it can't be made here, and where else can't be told.
    fn used_outside(&self, row: usize, name: &str) -> bool {
        let (start, own) = (self.indent(row), self.around(row, &["fn ", "def ", "test "]));
        let first = own.map_or(0, |own| own + 1);
        let Some(block) = (first..row).rev().find(|&r| !self.is_blank(r) && self.indent(r) < start) else {
            return false;
        };
        let within = self.inside(block);
        let mut others = match own {
            Some(own) => self.inside(own),
            None => (0..self.lines.len()).collect(),
        };
        others.retain(|r| !within.contains(r) && !self.is_blank(*r));
        let level = self.indent(block);
        let used = others.iter().find(|&&r| self.around(r, &["fn ", "def ", "test "]) == own && reads(&self.lines[r], name));
        // A line after it that sets the name anew is no use of this one.
        used.is_some_and(|&r| !(self.indent(r) <= level && self.sets(r, name)))
    }

    /// The line with the nearest function around this one.
    fn function(&self, row: usize) -> Option<usize> {
        self.around(row, &["fn ", "def "])
    }

    /// The nearest line around this one that starts with one of these.
    fn around(&self, row: usize, words: &[&str]) -> Option<usize> {
        let mut indent = self.indent(row);
        for above in (0..row).rev() {
            if !self.is_blank(above) && self.indent(above) < indent {
                indent = self.indent(above);
                if words.iter().any(|word| starts(&self.lines[above], indent, word)) {
                    return Some(above);
                }
            }
        }
        None
    }

    /// The names that lines like `total = 5` and `var total = 5` make.
    fn made_names(&self) -> BTreeSet<String> {
        let name_of = |line: &Vec<char>| {
            let text = string(line);
            let (name, _) = text.split_once(" = ")?;
            let name = name.trim_start().trim_start_matches("let ").trim_start_matches("var ");
            is_name(name).then(|| name.to_string())
        };
        self.lines.iter().filter_map(name_of).collect()
    }

    /// Where a `let` holds something new, like [], it can as well be a `var`.
    /// A `let` copy of another value can't where that value could then change
    /// through it, because a `var` shares it. And a name like MOST is a promise.
    fn make_var(&mut self, row: usize, name: &str) -> Option<()> {
        if !name.contains(char::is_lowercase) {
            return None;
        }
        let mut indent = self.indent(row) + 1;
        for above in (0..row).rev().filter(|&r| !string(&self.lines[r]).trim().is_empty()) {
            let text = string(&self.lines[above]);
            let start = self.indent(above);
            // Only what this line can see: blocks beside it are closed.
            if start >= indent && start > self.indent(row) {
                continue;
            }
            indent = indent.min(start + 1);
            if let Some(value) = text.trim_start().strip_prefix(&format!("let {name} = ")) {
                let new = value.starts_with(['[', '{', '"', '-'])
                    || value.starts_with(|c: char| c.is_ascii_digit())
                    || ["true", "false", "nothing"].contains(&value.trim());
                // best = items[0], and later best = item.
                let only_set = self.sets(row, name) && !self.may_change(above, name);
                return if new || only_set { self.put(above, start, start + 3, "var") } else { None };
            }
        }
        None
    }

    /// Could what `name` holds be changed after this line? By `name.add(x)`,
    /// `name[0] = x`, or a function that's given it.
    fn may_change(&self, row: usize, name: &str) -> bool {
        let after = row + 1..self.lines.len();
        after.take_while(|&r| self.is_blank(r) || self.top(r) == self.top(row) || self.indent(row) == 0).any(
            |r| {
                let line = &self.lines[r];
                let start = self.indent(r);
                let given = |at: usize| {
                    let end = at + name.chars().count();
                    word_at(line, at) == name
                        && !line.get(end).is_some_and(|c| is_word(*c) || *c == '.')
                        && line[..at].iter().rev().find(|c| **c != ' ').is_some_and(|c| "(,[:=".contains(*c))
                };
                starts(line, start, &format!("{name}."))
                    || starts(line, start, &format!("{name}["))
                    || (start + 1..line.len()).any(|at| !is_word(line[at - 1]) && given(at))
            },
        )
    }

    fn use_library(&mut self, name: &str) {
        let wanted = format!("use {name}");
        if self.lines.iter().any(|l| string(l).trim_end() == wanted) {
            return;
        }
        // After the others, or the comment the file starts with.
        let top = self.lines.iter().position(|l| !string(l).starts_with('#')).unwrap_or(0);
        let code = |l: &Vec<char>| {
            !["", "#", "use "].iter().any(|s| if s.is_empty() { l.is_empty() } else { starts(l, 0, s) })
        };
        let end = self.lines.iter().position(code).unwrap_or(self.lines.len());
        let last = self.lines[..end].iter().rposition(|l| starts(l, 0, "use "));
        self.add_line(last.map_or(top, |at| at + 1), wanted);
    }

    /// Put right the mistake at this place. Nothing: what was meant isn't
    /// clear. The file may then be half changed, and is thrown away.
    fn change(&mut self, row: usize, col: usize, mistake: &RoveError) -> Option<()> {
        let message = mistake.message.as_str();
        let line = self.lines[row].clone();
        let line = &line[..];
        let here = word_at(line, col);
        let end = col + here.chars().count();
        let start = line.iter().take_while(|c| **c == ' ').count();

        if message.contains("have an action called") {
            return self.action(row, col, &here);
        }
        if message.starts_with("I don't know the kind") || message.contains("what kind of values are inside")
        {
            return self.kind(row, col);
        }
        if message.contains("inside the { }") {
            return self.slot(row, col);
        }
        if starts(line, start, "\"\"\"") {
            return self.about(row, start);
        }
        // number(x) or else 0, which stops before it gets to the 0.
        if message.starts_with("or else is for") {
            let to = string(&line[..col]).trim_end().chars().count();
            let from = value_start(line, to)?;
            return starts(line, from, "number(").then(|| {
                self.put(row, to, to, ")")?;
                self.put(row, from, from, "attempt(fn() = ")
            })?;
        }
        if message.starts_with("attempt needs a function to run") && line.get(end) == Some(&'(') {
            return self.put(row, col, col, "fn() = ");
        }
        // The first word of the line says the most.
        let first = word_at(line, start);
        let after = skip_spaces(line, start + first.chars().count());
        match first.as_str() {
            "import" if col <= after => {
                let name = string(&line[after..]).trim_end_matches([';', ' ']).to_string();
                return if is_name(&name) {
                    self.put(row, start, line.len(), &format!("use {name}"))
                } else {
                    None
                };
            }
            "elif" if col == start => return self.put(row, start, start + 4, "else if"),
            "const" if col <= after => return self.put(row, start, start + 5, "let"),
            "def" | "function" | "func" | "fun" if col <= after => {
                return self.put(row, start, start + first.len(), "fn");
            }
            "class" | "interface" | "struct" if col <= after => {
                let fields = self.inside(row);
                let plain = fields.iter().all(|&r| {
                    let text = string(&self.lines[r]);
                    text.split_once(':')
                        .is_some_and(|(name, kind)| is_name(name.trim()) && !kind.trim().is_empty())
                });
                let name = word_at(line, after);
                let rest = string(&line[after + name.chars().count()..]);
                if fields.is_empty() || !plain || rest.trim() != ":" {
                    return None;
                }
                return self.put(row, start, after, "type ");
            }
            "raise" | "throw" if col <= line.len() => {
                let mut at = after;
                if word_at(line, at) == "new" {
                    at = skip_spaces(line, at + 3);
                }
                let name = word_at(line, at).chars().count();
                let to = value_end(line, at)?;
                if !string(&line[to..]).trim_end_matches(';').trim().is_empty() {
                    return None;
                }
                let why = if name == 0 { (at, to) } else { (at + name + 1, to.checked_sub(1)?) };
                let why = (line.get(why.0).is_some() && why.0 < why.1).then(|| parts(line, why.0, why.1))?;
                let [why] = &why[..] else { return None };
                return self.put(row, start, line.len(), &format!("stop({why})"));
            }
            // These only name kinds and helpers that Rove has no need of.
            "from" if ONLY_PYTHON.contains(&word_at(line, after).as_str()) => {
                self.lines.remove(row);
                return Some(());
            }
            "for" if line.get(after) == Some(&'(') => {
                let to = closed(line, after)?;
                let inside = string(&line[after + 1..to - 1]);
                let inside =
                    ["const ", "let ", "var "].iter().find_map(|w| inside.strip_prefix(w)).unwrap_or(&inside);
                // JavaScript's `in` walks the positions of a list.
                let (name, all) = inside.split_once(" of ")?;
                return if is_name(name) {
                    self.put(row, after, to, &format!("{name} in {all}"))
                } else {
                    None
                };
            }
            "pass" if col == start => {
                // Only straight inside it: in an `if`, more may come after.
                let header = self.outside(row).into_iter().next()?;
                let word = match header.split(|c: char| !is_word(c)).next()? {
                    "for" | "while" => "continue",
                    "fn" => "return",
                    _ => return None,
                };
                return self.put(row, start, start + 4, word);
            }
            "assert" if col >= start => {
                let test = self.outside(row).last().is_some_and(|l| l.starts_with("test "));
                return if test { self.put(row, start, start + 6, "expect") } else { None };
            }
            "case" if message.starts_with("I expected \"=>\"") => {
                let colon = *places_of(line, after, line.len(), ":").first()?;
                if !places_of(line, after, colon, "|").is_empty() {
                    return None;
                }
                let value = string(&line[after..colon]);
                return self.put(row, start, colon + 1, &format!("{} =>", value.trim()));
            }
            "for" if message.starts_with("I expected \"in\"") => return self.two_names(row, start),
            "let" | "var" if message.starts_with("I expected \"=\" after the name") => {
                let equals = *places_of(line, after, line.len(), "=").first()?;
                let names = parts(line, after, equals);
                let values = parts(line, equals + 1, line.len());
                if names.len() != values.len() || !names.iter().all(|n| is_name(n)) {
                    return None;
                }
                // A value can't be about a name from the same line.
                let words: Vec<char> = values.join(" ").chars().collect();
                if names.iter().any(|n| !places_of(&words, 0, words.len(), n).is_empty()) {
                    return None;
                }
                let indent = " ".repeat(start);
                let mut lines = names.iter().zip(&values).map(|(n, v)| format!("{indent}{first} {n} = {v}"));
                self.put(row, 0, line.len(), &lines.next()?)?;
                lines.enumerate().for_each(|(i, l)| self.add_line(row + 1 + i, l));
                return Some(());
            }
            _ => {}
        }
        if message.starts_with("use goes at the top of the file") {
            let text = string(line.get(start..)?).trim_end().to_string();
            self.lines.remove(row);
            self.use_library(text.strip_prefix("use ")?);
            return Some(());
        }
        if message.contains("was made with let") {
            return self.make_var(row, message.split('"').nth(1)?);
        }
        if message.starts_with("I can't add text and a number") {
            let at = skip_spaces(line, col + 1);
            let (to, left) = (value_end(line, at)?, string(&line[..col]).trim_end().chars().count());
            // The number comes second, or the text does.
            let value = if line.get(at) == Some(&'"') { (value_start(line, left)?, left) } else { (at, to) };
            let text = format!("text({})", string(&line[value.0..value.1]));
            return if line.get(col) == Some(&'+') { self.put(row, value.0, value.1, &text) } else { None };
        }
        if message.starts_with("I can only multiply numbers, but got text and a number") {
            // Only for text written right there: anything else may be a
            // number that was never read as one.
            let star = string(&line[..col]).trim_end().chars().count();
            let from = value_start(line, star)?;
            let at = skip_spaces(line, col + 1);
            let to = value_end(line, at)?;
            let count = string(&line[at..to]);
            return if line[from] == '"' && line.get(col) == Some(&'*') {
                self.put(row, star, to, &format!(".repeat({count})"))
            } else {
                None
            };
        }
        if message.starts_with("I expected \")\" to close the (, but found \",\"") {
            let open =
                (0..col).rev().find(|&i| line[i] == '(' && closed(line, i).is_some_and(|to| to > col))?;
            let to = closed(line, open)?;
            self.put(row, to - 1, to, "]")?;
            return self.put(row, open, open + 1, "[");
        }
        if message.contains("doesn't exist yet") {
            // One that looks like another name, and that no other line reads,
            // is more likely a slip.
            let others = self.made_names();
            let near =
                did_you_mean(&here, others.iter().map(String::as_str).filter(|n| *n != here)).is_some();
            let slip = (near || mistake.pointer.is_some())
                && self.lines.iter().filter(|l| reads(l, &here)).count() < 2;
            let new = !slip && col == start && starts(line, skip_spaces(line, end), "= ");
            // The same name further up in this block of the file comes first:
            // this line may be about that one.
            let top = self.top(row);
            if (top..row).any(|r| self.sets(r, &here))
                || start == 0 && (0..row).any(|r| self.indent(r) == 0 && self.sets(r, &here))
            {
                return None;
            }
            return if new { self.make_new(row, &here) } else { None };
        }
        if message.contains("should start on the next line, indented") {
            let indent = " ".repeat(start + 4);
            let rest = string(&line[col..]);
            let keep = string(&line[..col]).trim_end().chars().count();
            // fn f(a): number:
            if first == "fn" && rest.trim_end().strip_suffix(':').is_some_and(is_name) {
                return self.put(row, keep, line.len(), "");
            }
            self.put(row, keep, line.len(), "")?;
            self.add_line(row + 1, format!("{indent}{rest}"));
            return Some(());
        }
        if message.contains("doesn't need a return type") {
            let colon = *places_of(line, col, line.len(), ":").first()?;
            let keep = string(&line[..col]).trim_end().chars().count();
            return self.put(row, keep, colon, "");
        }
        if message.contains("have ++") || message.contains("have --") {
            let sign = line.get(col)?;
            return self.put(row, col, col + 2, &format!(" {sign}= 1"));
        }
        if message.contains("like: name.slice") || message.contains("with .slice(from, to)") {
            return self.slice(row, col);
        }
        if message.starts_with(".get() needs 2 values, but got 1") {
            let to = closed(line, end)?;
            return self.put(row, to - 1, to - 1, ", nothing");
        }
        if message.starts_with("an if that gives a value starts with the question") {
            // The first of several: a if x else b if y else c.
            let (mut from, to) = around(line, col, &[]);
            while let Some(before) = string(&line[..from]).trim_end().chars().count().checked_sub(2) {
                if !starts(line, before, "if") || before == start || before > 0 && is_word(line[before - 1]) {
                    break;
                }
                from = around(line, before, &[]).0;
            }
            let meant = python_if(line, from, to)?;
            return self.put(row, from, to, &meant);
        }
        if message.starts_with("I don't know anything called") {
            return self.name(row, col, &here);
        }
        if message.starts_with("I expected \":\" at the end of the fn line, but found \"=>\"") {
            return self.put(row, col, col + 2, "=");
        }
        if let Some(name @ ("max" | "min" | "round")) =
            message.split(" needs 1 value (").next().filter(|n| *n == here)
        {
            let to = closed(line, end)?;
            let given = parts(line, end + 1, to - 1);
            return match &given[..] {
                [x, digits] if name == "round" => {
                    self.put(row, end, to, &format!("({x}) <digits: {digits}>"))
                }
                [_, _, ..] if name != "round" => self.put(row, end, to, &format!("([{}])", given.join(", "))),
                _ => None,
            };
        }
        self.symbol(row, col, message)
    }

    /// A name Rove doesn't know.
    fn name(&mut self, row: usize, col: usize, here: &str) -> Option<()> {
        let line = self.lines[row].clone();
        let end = col + here.chars().count();
        if let Some(name) = look_up(&NAMES, here) {
            return self.put(row, col, end, name);
        }
        if here == "abs" && line.get(end) == Some(&'(') {
            self.put(row, col, col, "math.")?;
            self.use_library("math");
            return Some(());
        }
        if here == "Math" && MATH.contains(&word_at(&line, end + 1).as_str()) {
            self.put(row, col, end, "math")?;
            self.use_library("math");
            return Some(());
        }
        if here == "console" && starts(&line, end, ".log(") {
            return self.put(row, col, end + 4, "print");
        }
        // {name: "x"}, as JavaScript has it.
        if line.get(end) == Some(&':')
            && line[..col].iter().rev().find(|c| **c != ' ').is_some_and(|c| "{,".contains(*c))
        {
            let (_, to) = around(&line, col, &[]);
            if line.get(to).is_some_and(|c| "},".contains(*c)) {
                return self.put(row, col, end, &format!("\"{here}\""));
            }
        }
        if line.get(end) != Some(&'(') {
            return None;
        }
        let to = closed(&line, end)?;
        let given = parts(&line, end + 1, to - 1);
        match (here, &given[..]) {
            ("len", [what]) => {
                let whole = value_end(&what.chars().collect::<Vec<_>>(), 0) == Some(what.chars().count());
                let what = if whole { what.clone() } else { format!("({what})") };
                self.put(row, col, to, &format!("{what}.length"))
            }
            ("range", [count]) => self.put(row, col, to, &format!("0...{}", one_less(count))),
            ("range", [from, count]) => self.put(row, col, to, &format!("{from}...{}", one_less(count))),
            // int(3.7) is 3, and number(3.7) isn't.
            ("int", [what]) if !what.starts_with(['"', '\'']) && !what.starts_with("input(") => None,
            (_, [_]) => self.put(row, col, end, look_up(&CALLS, here)?),
            _ => None,
        }
    }

    /// An action that's called something else, or isn't one.
    fn action(&mut self, row: usize, col: usize, here: &str) -> Option<()> {
        let line = self.lines[row].clone();
        let end = col + here.chars().count();
        if let Some(name) = look_up(&ACTIONS, here) {
            return self.put(row, col, end, name);
        }
        let to = closed(&line, end)?;
        let from = value_start(&line, col.checked_sub(1)?)?;
        let what = string(&line[from..col - 1]);
        let given = parts(&line, end + 1, to - 1);
        match (here, &given[..]) {
            ("length" | "size" | "len", []) => self.put(row, col, to, "length"),
            ("toString", []) => self.put(row, from, to, &format!("text({what})")),
            ("filter" | "map", [f]) => self.put(row, from, to, &format!("{here}({what}, {f})")),
            ("join", [other]) => {
                // Python asks the text, and JavaScript the list.
                let (list, with) = if what.starts_with('"') { (other, &what) } else { (&what, other) };
                if !with.starts_with('"') {
                    return None;
                }
                self.put(row, from, to, &format!("join({list}) <with: {with}>"))
            }
            _ => None,
        }
    }

    /// A kind, like the `str` in `name: str`.
    fn kind(&mut self, row: usize, col: usize) -> Option<()> {
        let line = self.lines[row].clone();
        let here = word_at(&line, col);
        let end = col + here.chars().count();
        if let Some(name) = look_up(&KINDS, &here) {
            return self.put(row, col, end, name);
        }
        // list[int]
        let open = (0..=col).rev().find(|&i| line[i] == '[')?;
        let to = closed(&line, open)?;
        let inside = string(&line[open + 1..to - 1]);
        let before = string(&line[..open]);
        let from = before.trim_end_matches(is_word).chars().count();
        if !["list", "List", "Array"].contains(&&before[before.trim_end_matches(is_word).len()..])
            || !is_name(&inside)
        {
            return None;
        }
        self.put(row, from, to, &format!("list of {}", look_up(&KINDS, &inside).unwrap_or(&inside)))
    }

    /// "{x:.2f}"
    fn slot(&mut self, row: usize, col: usize) -> Option<()> {
        let line = self.lines[row].clone();
        if line.get(col) != Some(&':') {
            return None;
        }
        let close = (col..line.len()).find(|&i| line[i] == '}')?;
        let settings = shown_as(&string(&line[col + 1..close]))?;
        self.put(row, col, close, &format!(" {settings}"))
    }

    /// `for i, x in enumerate(xs):` and `for k, v in d.items():`
    fn two_names(&mut self, row: usize, start: usize) -> Option<()> {
        let line = self.lines[row].clone();
        let word = *places_of(&line, start, line.len(), "in").first()?;
        let names = parts(&line, start + 4, word);
        let [first, second] = &names[..] else { return None };
        if !is_name(first) || !is_name(second) {
            return None;
        }
        let from = skip_spaces(&line, word + 2);
        let to = value_end(&line, from)?;
        if string(&line[to..]).trim() != ":" {
            return None;
        }
        let over = string(&line[from..to]);
        let inside = self.inside(row);
        let indent = " ".repeat(self.indent(*inside.first()?));
        let (items, list) = match over.strip_prefix("enumerate(") {
            Some(rest) => (rest.strip_suffix(')')?, true),
            None => (over.strip_suffix(".items()")?, false),
        };
        if !is_path(items) {
            return None;
        }
        let range = if list { format!("0...{items}.length - 1") } else { items.to_string() };
        self.put(row, start, line.len(), &format!("for {first} in {range}:"))?;
        self.add_line(row + 1, format!("{indent}let {second} = {items}[{first}]"));
        Some(())
    }

    /// xs[1:3]
    fn slice(&mut self, row: usize, col: usize) -> Option<()> {
        let line = self.lines[row].clone();
        let code = code(&line);
        let mut depth = 0;
        let open = (0..col).rev().find(|&i| {
            if code[i] {
                match line[i] {
                    ')' | ']' | '}' => depth += 1,
                    '(' | '[' | '{' if depth > 0 => depth -= 1,
                    '[' => return true,
                    _ => {}
                }
            }
            false
        })?;
        let to = closed(&line, open)?;
        let colons = places_of(&line, open + 1, to - 1, ":");
        let [colon] = colons[..] else { return None };
        let from = value_start(&line, open)?;
        let what = string(&line[from..open]);
        let first = string(&line[open + 1..colon]).trim().to_string();
        let last = string(&line[colon + 1..to - 1]).trim().to_string();
        // Python counts from the end below 0.
        if first.starts_with('-') || last.starts_with('-') || last.is_empty() && !is_path(&what) {
            return None;
        }
        let first = if first.is_empty() { "0".to_string() } else { first };
        let last = if last.is_empty() { format!("{what}.length") } else { last };
        self.put(row, open, to, &format!(".slice({first}, {last})"))
    }

    /// What's written with other signs, or other words between values.
    fn symbol(&mut self, row: usize, col: usize, message: &str) -> Option<()> {
        let line = self.lines[row].clone();
        let line = &line[..];
        let here = word_at(line, col);
        let end = col + here.chars().count();
        let before = string(&line[..col]).trim_end().chars().count();
        let last = before.checked_sub(1).map(|i| line[i]);
        match here.as_str() {
            "is" => {
                let mut to = skip_spaces(line, end);
                let not = word_at(line, to) == "not";
                if not {
                    to = skip_spaces(line, to + 3);
                }
                let what = word_at(line, to);
                let known = look_up(&NAMES, &what).unwrap_or(&what);
                if !["nothing", "true", "false"].contains(&known) {
                    return None;
                }
                let sign = if not { "!=" } else { "==" };
                return self.put(row, col, to + what.chars().count(), &format!("{sign} {known}"));
            }
            "in" | "not" if !message.contains("loop name") => {
                let word = if here == "in" { col } else { skip_spaces(line, end) };
                if word_at(line, word) != "in" {
                    return None;
                }
                let from = value_start(line, before)?;
                let start = skip_spaces(line, word + 2);
                let to = value_end(line, start)?;
                let (what, all) = (string(&line[from..before]), string(&line[start..to]));
                let not = if here == "not" { "not " } else { "" };
                return self.put(row, from, to, &format!("{not}{all}.contains({what})"));
            }
            "for" => return self.comprehension(row, col),
            _ => {}
        }
        if message.contains("found \"=>\"") || starts(line, col, "=>") {
            let given = string(&line[value_start(line, before)?..before]);
            let inside = given.trim_start_matches('(').trim_end_matches(')').to_string();
            if inside.split(',').any(|n| !is_name(n.trim())) && !inside.is_empty() {
                return None;
            }
            let body = skip_spaces(line, col + 2);
            if line.get(body) == Some(&'{') {
                return None;
            }
            let from = before - given.chars().count();
            return self.put(row, from, body, &format!("fn({inside}) = "));
        }
        // Words that Rove reads as a name with something odd behind it.
        if let Some(from) = value_start(line, before) {
            match string(&line[from..before]).as_str() {
                "lambda" => {
                    let colon = *places_of(line, col, line.len(), ":").first()?;
                    let names = string(&line[col..colon]);
                    return self.put(
                        row,
                        from,
                        skip_spaces(line, colon + 1),
                        &format!("fn({}) = ", names.trim()),
                    );
                }
                "0" if here.starts_with(['x', 'X']) => {
                    let n = i64::from_str_radix(&here[1..].replace('_', ""), 16).ok()?;
                    return self.put(row, from, end, &n.to_string());
                }
                number if here.starts_with('_') && number.chars().all(|c| c.is_ascii_digit()) => {
                    return self.put(row, from, end, &format!("{number}{}", here.replace('_', "")));
                }
                "f" if line.get(col) == Some(&'"') && from + 1 == col => return self.put(row, from, col, ""),
                _ => {}
            }
        }
        // print(x, end="") and print(x, file=sys.stderr)
        if line.get(col) == Some(&'=') && message.contains("to close the call") {
            let (_, to) = around(line, col + 1, &[]);
            let name = string(&line[..before]);
            let name = &name[name.trim_end_matches(is_word).len()..];
            let value = string(&line[col + 1..to]);
            if !is_print(line, before) {
                // sorted(xs, reverse=True): only what takes values by name here too.
                let open = (0..before).rev().find(|&i| line[i] == '(' && closed(line, i).is_none_or(|to| to > before))?;
                let called = string(&line[..open]);
                let called = &called[called.trim_end_matches(|c| is_word(c) || c == '.').len()..];
                let makes = |l: &Vec<char>| {
                    let text = string(l);
                    ["fn ", "def ", "type ", "class ", "dict "].iter().any(|word| {
                        text.trim_start().strip_prefix(word).is_some_and(|rest| {
                            rest.strip_prefix(called).is_some_and(|rest| !rest.starts_with(is_word))
                        })
                    })
                };
                let library = called.split_once('.').is_some_and(|(library, _)| {
                    self.lines.iter().any(|l| {
                        let text = string(l);
                        ["use ", "import "].iter().any(|w| text.strip_prefix(w).is_some_and(|name| reads(&name.chars().collect::<Vec<_>>(), library)))
                    })
                });
                if called.is_empty() || !library && !self.lines.iter().any(makes) {
                    return None;
                }
                // Item(name="pen"),
                let from = before - name.chars().count();
                // and every other one of the call.
                let (mut at, mut found) = (from, 0);
                while let Some(equals) =
                    places_of(&self.lines[row], at, self.lines[row].len(), "=").first().copied()
                {
                    let line = self.lines[row].clone();
                    let (start, end) =
                        (string(&line[..equals]).trim_end().chars().count(), skip_spaces(&line, equals + 1));
                    let word = string(&line[at..start]);
                    if !is_name(word.trim_start_matches([',', ' '])) || line.get(end) == Some(&'=') {
                        break;
                    }
                    self.put(row, start, end, ": ")?;
                    found += 1;
                    let line = &self.lines[row];
                    let (_, next) = around(line, start + 2, &[]);
                    at = next;
                }
                return (found > 0).then_some(());
            }
            let tag = match (name, value.trim()) {
                ("end", "\"\"" | "''") => "end: nothing",
                ("end", "\" \"" | "' '") => "end: space",
                ("file", "sys.stderr") => "to: errors",
                _ => return None,
            };
            let comma = string(&line[..before - name.len()]).trim_end().chars().count().checked_sub(1)?;
            let close = to;
            if line[comma] != ',' || line.get(close) != Some(&')') {
                return None;
            }
            self.put(row, close + 1, close + 1, &format!(" <{tag}>"))?;
            return self.put(row, comma, close, "");
        }
        match line.get(col)? {
            '&' | '|' if line.get(col + 1) == line.get(col) => {
                let word = if line[col] == '&' { "and" } else { "or" };
                self.put(row, before, skip_spaces(line, col + 2), &format!(" {word} "))
            }
            '|' if last == Some('|') => self.put(
                row,
                string(&line[..before - 1]).trim_end().chars().count(),
                skip_spaces(line, col + 1),
                " or ",
            ),
            // {name!r}
            '!' if col > 0 && line[col - 1] != ' ' && (is_word(line[col - 1]) || ")]".contains(line[col - 1])) => None,
            '!' => {
                let to = value_end(line, col + 1)?;
                // Rove's `not` is about the whole comparison.
                let next = skip_spaces(line, to);
                if line.get(next).is_some_and(|c| "=!<>+-*/%".contains(*c)) {
                    return None;
                }
                self.put(row, col, col + 1, "not ")
            }
            '\'' => {
                let to = text_end_plain(line, col)?;
                let f = col > 0 && line[col - 1] == 'f' && (col < 2 || !is_word(line[col - 2]));
                let text = in_double_quotes(&line[col + 1..to - 1], f);
                self.put(row, if f { col - 1 } else { col }, to, &text)
            }
            '`' => {
                let to = (col + 1..line.len()).find(|&i| line[i] == '`')? + 1;
                let inside = string(&line[col + 1..to - 1]);
                if inside.contains('\\') || inside.replace("${", "").contains('{') {
                    return None;
                }
                let inside: Vec<char> = inside.replace("${", "{").chars().collect();
                self.put(row, col, to, &in_double_quotes(&inside, true))
            }
            // === and !==
            '=' if before == col && col > 1 && line[col - 1] == '=' && "=!".contains(line[col - 2]) => {
                self.put(row, col, col + 1, "")
            }
            ':' if last == Some('[') => self.slice(row, col),
            ';' if string(&line[col + 1..]).trim().is_empty() => self.put(row, col, line.len(), ""),
            '/' if string(&line[..col]).trim().is_empty() && line.get(col + 1) == Some(&'/') => {
                self.put(row, col, col + 2, "#")
            }
            sign @ ('/' | '*') if last == Some(*sign) && col == before => {
                let left = string(&line[..col - 1]).trim_end().chars().count();
                let from = value_start(line, left)?;
                let start = skip_spaces(line, col + 1);
                let to = value_end(line, start)?;
                // In a longer sum, which part comes first would change.
                let beside =
                    [line[..from].iter().rev().find(|c| **c != ' '), line[to..].iter().find(|c| **c != ' ')];
                if beside.into_iter().flatten().any(|c| "*/%-".contains(*c)) {
                    return None;
                }
                let (a, b) = (string(&line[from..left]), string(&line[start..to]));
                let new = if *sign == '/' {
                    format!("math.floor({a} / {b})")
                } else {
                    format!("math.pow({a}, {b})")
                };
                self.put(row, from, to, &new)?;
                self.use_library("math");
                Some(())
            }
            _ => self.question(row, col),
        }
    }

    /// `ready ? "yes" : "no"`
    fn question(&mut self, row: usize, col: usize) -> Option<()> {
        let line = self.lines[row].clone();
        let mark = (0..=col).rev().find(|&i| line[i] == '?' && code(&line)[i])?;
        let (from, to) = around(&line, mark, &[]);
        let colon = match places_of(&line, mark, to, ":")[..] {
            [colon] => colon,
            _ => return None,
        };
        if places_of(&line, from, to, "?").len() != 1 {
            return None;
        }
        let part = |a: usize, b: usize| string(&line[a..b]).trim().to_string();
        let (question, yes, no) = (part(from, mark), part(mark + 1, colon), part(colon + 1, to));
        if question.is_empty() || yes.is_empty() || no.is_empty() {
            return None;
        }
        self.put(row, from, to, &format!("if {question}: {yes} else: {no}"))
    }

    /// `[x * 2 for x in xs if x > 1]`
    fn comprehension(&mut self, row: usize, col: usize) -> Option<()> {
        let line = self.lines[row].clone();
        let (from, to) = around(&line, col, &[]);
        if from == 0
            || line[..from].iter().rev().find(|c| **c != ' ') != Some(&'[')
            || line.get(to) != Some(&']')
        {
            return None;
        }
        let open = line[..from].iter().rposition(|c| *c == '[')?;
        let [word] = places_of(&line, from, to, "for")[..] else { return None };
        let within = *places_of(&line, word, to, "in").first()?;
        let when = places_of(&line, within, to, "if").first().copied();
        let part = |a: usize, b: usize| string(&line[a..b]).trim().to_string();
        let (each, name) = (part(from, word), part(word + 3, within));
        let all = part(within + 2, when.unwrap_or(to));
        if !is_name(&name) {
            return None;
        }
        let some = match when {
            Some(at) => format!("filter({all}, fn({name}) = {})", part(at + 2, to)),
            None => all.clone(),
        };
        let new =
            if each == name && when.is_some() { some } else { format!("map({some}, fn({name}) = {each})") };
        self.put(row, open, to + 1, &new)
    }
}

/// Is this name in the line?
fn reads(line: &[char], name: &str) -> bool {
    string(line).split(|c: char| !is_word(c)).any(|word| word == name)
}

/// Python's `a if x else b if y else c`, from `from` to `to`, as Rove's.
fn python_if(line: &[char], from: usize, to: usize) -> Option<String> {
    let part = |a: usize, b: usize| string(&line[a..b]).trim().to_string();
    let Some(&when) = places_of(line, from, to, "if").first() else { return Some(part(from, to)) };
    let other = *places_of(line, when, to, "else").first()?;
    let (yes, question) = (part(from, when), part(when + 2, other));
    if yes.is_empty() || question.is_empty() || !places_of(line, when, other, ":").is_empty() {
        return None;
    }
    Some(format!("if {question}: {yes} else: {}", python_if(line, other + 4, to)?))
}

/// Just after the 'text' at `at`.
fn text_end_plain(line: &[char], at: usize) -> Option<usize> {
    let mut i = at + 1;
    while i < line.len() {
        match line[i] {
            '\\' => i += 1,
            '\'' => return Some(i + 1),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Is this place inside the brackets of print( )?
fn is_print(line: &[char], at: usize) -> bool {
    (0..at)
        .rev()
        .find(|&i| line[i] == '(' && closed(line, i).is_none_or(|to| to > at))
        .is_some_and(|open| string(&line[..open]).trim_start() == "print")
}
