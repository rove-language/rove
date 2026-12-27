//! Making JavaScript smaller to download, for a page that's ready to
//! publish: without comments, indentation, blank lines, and the spaces
//! that only make it easier to read. Names and lines stay, so a report
//! or a debugger still makes sense.
//!
//! It reads the JavaScript Rove writes and its own two runtime files, not
//! any JavaScript there is: a `/` starts a regular expression when what's
//! before it can't end a value.

/// `js` without what only people need. The notes the translator leaves for
/// the source map (between `\u{1}` and `\u{2}`) stay as they are.
pub fn smaller(js: &str) -> String {
    let chars: Vec<char> = js.chars().collect();
    let mut out = Small { out: String::with_capacity(js.len() * 2 / 3), space: false };
    // For each `${` we're inside, how many `{` are open since.
    let mut templates: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied().unwrap_or('\0');
        match c {
            '\n' => {
                out.line();
                i += 1;
            }
            _ if c.is_whitespace() => {
                out.space = true;
                i += 1;
            }
            '\u{1}' => {
                let end = until(&chars, i, |c, _| c == '\u{2}');
                out.keep(&chars[i..end]);
                i = end;
            }
            '/' if next == '/' => i = until(&chars, i, |_, after| after == '\n'),
            '/' if next == '*' => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i = (i + 2).min(chars.len());
                out.space = true;
            }
            '"' | '\'' => {
                let end = quoted(&chars, i, c);
                out.push(&chars[i..end]);
                i = end;
            }
            '/' if out.starts_regex() => {
                let end = regex(&chars, i);
                out.push(&chars[i..end]);
                i = end;
            }
            '`' => {
                let end = template(&chars, i + 1, &mut templates);
                out.push(&chars[i..end]);
                i = end;
            }
            '}' if templates.last() == Some(&0) => {
                templates.pop();
                let end = template(&chars, i + 1, &mut templates);
                out.push(&chars[i..end]);
                i = end;
            }
            _ => {
                if let Some(open) = templates.last_mut() {
                    match c {
                        '{' => *open += 1,
                        '}' => *open -= 1,
                        _ => {}
                    }
                }
                out.push(&chars[i..=i]);
                i += 1;
            }
        }
    }
    out.out
}

/// `js` without the lines from `// [name]` to `// [/name]`: a part only
/// some pages need.
pub fn without_part(js: &str, name: &str) -> String {
    let (start, end) = (format!("// [{name}]"), format!("// [/{name}]"));
    let mut out = String::with_capacity(js.len());
    let mut inside = false;
    for line in js.split_inclusive('\n') {
        if line.trim() == start {
            inside = true;
        } else if line.trim() == end {
            inside = false;
        } else if !inside {
            out.push_str(line);
        }
    }
    out
}

struct Small {
    out: String,
    /// There was space since the last thing written.
    space: bool,
}

impl Small {
    fn last(&self) -> char {
        self.out.chars().next_back().unwrap_or('\n')
    }

    fn line(&mut self) {
        self.space = false;
        if self.last() != '\n' {
            self.out.push('\n');
        }
    }

    /// A note, which isn't code: it doesn't count as what came before.
    fn keep(&mut self, note: &[char]) {
        self.space_before(note[0]);
        self.out.extend(note);
    }

    fn push(&mut self, token: &[char]) {
        self.space_before(token[0]);
        self.out.extend(token);
    }

    /// A space is needed between two words, and between two of + - or /,
    /// which would join into something else.
    fn space_before(&mut self, next: char) {
        if !std::mem::take(&mut self.space) {
            return;
        }
        let last = self.last();
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
        let joins = |c: char| matches!(c, '+' | '-' | '/');
        if (word(last) && word(next)) || (joins(last) && joins(next)) {
            self.out.push(' ');
        }
    }

    /// Whether a `/` here starts a regular expression: after a value it
    /// divides.
    fn starts_regex(&self) -> bool {
        let before = self.out.trim_end();
        let Some(last) = before.chars().next_back() else { return true };
        if last.is_alphanumeric() || matches!(last, '_' | '$') {
            let word = before.rsplit(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$'))).next().unwrap_or("");
            return matches!(word, "return" | "typeof" | "case" | "in" | "of" | "else");
        }
        !matches!(last, ')' | ']' | '}' | '"' | '\'' | '`' | '\u{2}')
    }
}

/// The position after the first character `done` is true for, or before the
/// one after it when `done` looks at that.
fn until(chars: &[char], from: usize, done: impl Fn(char, char) -> bool) -> usize {
    let mut i = from;
    while i < chars.len() {
        i += 1;
        if done(chars[i - 1], chars.get(i).copied().unwrap_or('\n')) {
            break;
        }
    }
    i
}

fn quoted(chars: &[char], from: usize, quote: char) -> usize {
    let mut i = from + 1;
    while i < chars.len() && chars[i] != quote {
        i += if chars[i] == '\\' { 2 } else { 1 };
    }
    (i + 1).min(chars.len())
}

fn regex(chars: &[char], from: usize) -> usize {
    let mut i = from + 1;
    let mut in_class = false;
    while i < chars.len() && (chars[i] != '/' || in_class) {
        match chars[i] {
            '\\' => i += 1,
            '[' => in_class = true,
            ']' => in_class = false,
            _ => {}
        }
        i += 1;
    }
    (i + 1).min(chars.len())
}

/// The rest of a template's text: to its end, or to a `${`.
fn template(chars: &[char], from: usize, templates: &mut Vec<usize>) -> usize {
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '`' => return i + 1,
            '$' if chars.get(i + 1) == Some(&'{') => {
                templates.push(0);
                return i + 2;
            }
            _ => {}
        }
        i += 1;
    }
    chars.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_spaces_go() {
        assert_eq!(smaller("// hi\nfunction f(a, b) {\n    /* two */ return a + b; // sum\n}\n\n\nf(1, 2);\n"), "function f(a,b){\nreturn a+b;\n}\nf(1,2);\n");
        assert_eq!(smaller("a + +b - -c; x / /y/.z"), "a+ +b- -c;x/ /y/.z");
    }

    #[test]
    fn text_and_patterns_stay() {
        for js in [
            "x=\"a  // b\";",
            "x='it\\'s  /* ok */';",
            "x=`a  // ${f({a:`b  ${c}  d`})}  e\n\n  f`;",
            "x=s.replace(/[/\"]  '/g,\"\");",
            "return/  a/.test(b);",
        ] {
            assert_eq!(smaller(js), js);
        }
        assert_eq!(smaller("x = a / b; y = `${ a / b }  /`;"), "x=a/b;y=`${a/b}  /`;");
        assert_eq!(smaller("(a + b) / 2 // half\n"), "(a+b)/2\n");
    }

    #[test]
    fn notes_for_the_source_map_stay() {
        assert_eq!(smaller("\u{1}0,1,2\u{2}\n    a = 1;\n"), "\u{1}0,1,2\u{2}\na=1;\n");
    }

    #[test]
    fn parts_can_be_left_out() {
        assert_eq!(without_part("a\n  // [wasm]\n  b\n  // [/wasm]\nc\n", "wasm"), "a\nc\n");
    }
}
