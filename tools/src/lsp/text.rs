//! Places in a file, and reading what's around the cursor.
//!
//! Rove counts lines and columns from 1, in characters. Editors count them
//! from 0, and count columns in UTF-16 units (an emoji is two of them).
//! These helpers turn one into the other.

use super::json::{obj, Json};

/// An editor position `{line, character}` for Rove's line and column.
pub fn position(lines: &[&str], line: usize, col: usize) -> Json {
    let text = lines.get(line.wrapping_sub(1)).copied().unwrap_or("");
    let units: usize = text.chars().take(col.saturating_sub(1)).map(char::len_utf16).sum();
    obj([("line", line.saturating_sub(1).into()), ("character", units.into())])
}

/// An editor range covering `len` characters from Rove's line and column.
pub fn range(lines: &[&str], line: usize, col: usize, len: usize) -> Json {
    obj([("start", position(lines, line, col)), ("end", position(lines, line, col + len))])
}

/// Rove's line and column for an editor position.
pub fn from_position(lines: &[&str], position: &Json) -> (usize, usize) {
    let line = position.get("line").as_usize().unwrap_or(0);
    let units = position.get("character").as_usize().unwrap_or(0);
    let text = lines.get(line).copied().unwrap_or("");
    let mut seen = 0;
    let mut col = 1;
    for c in text.chars() {
        if seen >= units {
            break;
        }
        seen += c.len_utf16();
        col += 1;
    }
    (line + 1, col)
}

pub fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word the cursor is on or just after, and the column it starts at.
pub fn word_at(line: &str, col: usize) -> Option<(String, usize)> {
    let chars: Vec<char> = line.chars().collect();
    let at = col.saturating_sub(1).min(chars.len());
    let mut start = at;
    while start > 0 && is_name_char(chars[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end < chars.len() && is_name_char(chars[end]) {
        end += 1;
    }
    (start < end).then(|| (chars[start..end].iter().collect(), start + 1))
}

/// Is this column inside quotes (and not inside a `{ }` slot), or after a `#`?
/// Completion stays quiet there.
pub fn in_text_or_comment(before: &str) -> bool {
    let mut in_text = false;
    let mut slot_depth = 0;
    let mut chars = before.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if in_text && slot_depth == 0 => {
                chars.next();
            }
            '"' if slot_depth == 0 => in_text = !in_text,
            '"' => {} // text inside a slot: rare, ignored
            '{' if in_text => slot_depth += 1,
            '}' if in_text && slot_depth > 0 => slot_depth -= 1,
            '#' if !in_text => return true,
            _ => {}
        }
    }
    in_text && slot_depth == 0
}

/// Is the cursor inside a `{ }` slot in text?
pub fn in_slot(before: &str) -> bool {
    let mut in_text = false;
    let mut slot_depth = 0;
    for c in before.chars() {
        match c {
            '"' if slot_depth == 0 => in_text = !in_text,
            '{' if in_text => slot_depth += 1,
            '}' if in_text && slot_depth > 0 => slot_depth -= 1,
            _ => {}
        }
    }
    in_text && slot_depth > 0
}

/// Where the cursor is inside a settings tag, worked out from the text of
/// the line up to the cursor. `None` when it isn't in a tag.
#[derive(Debug, PartialEq)]
pub struct TagContext {
    /// Whose settings: `sort`, `math.round`, `text` for a slot in text.
    pub owner: String,
    /// The settings already written in this tag.
    pub given: Vec<String>,
    /// Set when the cursor is after `name:`, where a value goes.
    pub value_of: Option<String>,
}

pub fn tag_context(before: &str) -> Option<TagContext> {
    let chars: Vec<char> = before.chars().collect();
    // The last `<` that hasn't been closed by a `>`.
    let open = chars.iter().rposition(|&c| c == '<')?;
    let inside: String = chars[open + 1..].iter().collect();
    if inside.contains('>') || inside.contains('=') && !inside.contains("fn") {
        return None;
    }
    let lead: String = chars[..open].iter().collect();
    let lead = lead.trim_end();
    let owner = if lead.ends_with(')') {
        // A call: find its ( and the name before it.
        let lead_chars: Vec<char> = lead.chars().collect();
        let mut depth = 0;
        let mut at = lead_chars.len();
        loop {
            at = at.checked_sub(1)?;
            match lead_chars[at] {
                ')' => depth += 1,
                '(' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        let name = dotted_name_before(&lead_chars[..at])?;
        if name == "fn" || lead.trim_start().starts_with("fn ") {
            return None; // a function declaring its own settings
        }
        name
    } else {
        let lead_chars: Vec<char> = lead.chars().collect();
        let name = dotted_name_before(&lead_chars)?;
        let words: Vec<&str> = lead.split_whitespace().collect();
        let after_using = words.len() >= 2 && words[words.len() - 2] == "using";
        if after_using {
            name
        } else if in_slot(&before[..before.len() - inside.len() - 1]) {
            "text".to_string()
        } else {
            return None; // `a < b`: a comparison, not a tag
        }
    };
    let mut given = Vec::new();
    let mut value_of = None;
    for part in inside.split(',') {
        match part.split_once(':') {
            Some((name, _)) => {
                let name = name.trim().to_string();
                given.push(name.clone());
                value_of = Some(name);
            }
            None => value_of = None,
        }
    }
    Some(TagContext { owner, given, value_of })
}

/// The name (maybe with one dot, like `math.round`) that ends `chars`.
fn dotted_name_before(chars: &[char]) -> Option<String> {
    let mut start = chars.len();
    while start > 0 && (is_name_char(chars[start - 1]) || chars[start - 1] == '.') {
        start -= 1;
    }
    let name: String = chars[start..].iter().collect();
    let name = name.trim_matches('.').to_string();
    (!name.is_empty()).then_some(name)
}

/// For signature help: the call the cursor is inside, and which value
/// (counting from 0) it's at.
pub fn call_context(before: &str) -> Option<(String, usize)> {
    let chars: Vec<char> = before.chars().collect();
    let mut depth = 0i32;
    let mut commas = 0;
    let mut in_text = false;
    let mut at = chars.len();
    while at > 0 {
        at -= 1;
        let c = chars[at];
        if c == '"' {
            in_text = !in_text;
            continue;
        }
        if in_text {
            continue;
        }
        match c {
            ')' | ']' | '}' => depth += 1,
            '[' | '{' if depth > 0 => depth -= 1,
            '[' | '{' => return None,
            '(' if depth > 0 => depth -= 1,
            '(' => {
                let name = dotted_name_before(&chars[..at])?;
                return Some((name, commas));
            }
            ',' if depth == 0 => commas += 1,
            '<' if depth == 0 => return None, // inside a settings tag
            _ => {}
        }
    }
    None
}

/// For completion after a dot: the name before it, like `math` in `math.sq`.
pub fn before_dot(before: &str) -> Option<String> {
    let chars: Vec<char> = before.chars().collect();
    let mut end = chars.len();
    while end > 0 && is_name_char(chars[end - 1]) {
        end -= 1;
    }
    if end == 0 || chars[end - 1] != '.' {
        return None;
    }
    let mut start = end - 1;
    while start > 0 && is_name_char(chars[start - 1]) {
        start -= 1;
    }
    let name: String = chars[start..end - 1].iter().collect();
    Some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_utf16() {
        let lines = ["let 😀 = \"x\"", "print(a)"];
        assert_eq!(position(&lines, 1, 6).to_string(), r#"{"line":0,"character":6}"#);
        let back = from_position(&lines, &super::super::json::parse(r#"{"line":0,"character":6}"#).unwrap());
        assert_eq!(back, (1, 6));
        assert_eq!(from_position(&lines, &position(&lines, 2, 7)), (2, 7));
    }

    #[test]
    fn finds_the_word() {
        assert_eq!(word_at("print(scores)", 9), Some(("scores".into(), 7)));
        assert_eq!(word_at("print(scores)", 13), Some(("scores".into(), 7)));
        assert_eq!(word_at("a + b", 2), Some(("a".into(), 1)));
        assert_eq!(word_at("  ", 2), None);
    }

    #[test]
    fn knows_a_tag_from_a_comparison() {
        let tag = tag_context("sort(scores) <order: high_first, me").unwrap();
        assert_eq!(tag.owner, "sort");
        assert_eq!(tag.given, vec!["order"]);
        assert_eq!(tag.value_of, None);
        let tag = tag_context("print(round(x) <digits: ").unwrap();
        assert_eq!((tag.owner.as_str(), tag.value_of.as_deref()), ("round", Some("digits")));
        assert_eq!(tag_context("using sort <").unwrap().owner, "sort");
        assert_eq!(tag_context("let n = math.round(x) <").unwrap().owner, "math.round");
        assert_eq!(tag_context("print(\"{avg <").unwrap().owner, "text");
        assert_eq!(tag_context("if a < "), None);
        assert_eq!(tag_context("sort(x) <order: low_first> "), None);
        assert_eq!(tag_context("fn greet(name) <"), None);
    }

    #[test]
    fn knows_text_and_comments() {
        assert!(in_text_or_comment("print(\"hello "));
        assert!(!in_text_or_comment("print(\"hello {na"));
        assert!(in_text_or_comment("let x = 1  # sum"));
        assert!(!in_text_or_comment("print(\"#\", x"));
    }

    #[test]
    fn finds_the_call() {
        assert_eq!(call_context("print(take(scores, "), Some(("take".into(), 1)));
        assert_eq!(call_context("print(\"a, b\", "), Some(("print".into(), 1)));
        assert_eq!(call_context("math.sqrt("), Some(("math.sqrt".into(), 0)));
        assert_eq!(call_context("let x = [1, "), None);
        assert_eq!(call_context("print(x) "), None);
    }

    #[test]
    fn name_before_a_dot() {
        assert_eq!(before_dot("let r = math.sq"), Some("math".into()));
        assert_eq!(before_dot("scores."), Some("scores".into()));
        assert_eq!(before_dot("scores"), None);
    }
}
