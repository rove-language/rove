//! Leaving out the parts of the JavaScript runtime a program never uses.
//!
//! The runtime (`library/runtime/rove.js`) is a list of top-level pieces:
//! a `function`, `class`, `const` or `let` that starts at the beginning of
//! a line, with the comment lines just above it. A piece is kept when the
//! program's own JavaScript names it, or when a kept piece does; anything
//! else at the top (like `if (rv_node) { ... }`) is always kept.
//!
//! Names are found by reading every word, strings and template text
//! included, so a doubt always keeps a piece; only whole comment lines are
//! skipped. Nothing outside the file can reach a piece: the program and
//! its runtime sit inside one `(function () { ... })()` and hand out only
//! `RoveProgram`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use rove_library::RUNTIME_JS;

struct Piece {
    /// The name it makes, or None for a piece that is always kept.
    name: Option<&'static str>,
    text: &'static str,
    /// Every word in it (outside whole comment lines), but its own name.
    uses: Vec<&'static str>,
}

fn pieces() -> &'static [Piece] {
    static PIECES: OnceLock<Vec<Piece>> = OnceLock::new();
    PIECES.get_or_init(|| split(RUNTIME_JS))
}

/// The name a line at the top of the runtime makes, if it starts a piece:
/// Some(Some(name)) for a declaration, Some(None) for other top-level code.
fn starts_piece(line: &str) -> Option<Option<&str>> {
    for keyword in ["function ", "async function ", "class ", "const ", "let "] {
        if let Some(rest) = line.strip_prefix(keyword) {
            let end = rest.find(|c: char| !is_word_char(c)).unwrap_or(rest.len());
            return Some(if end == 0 { None } else { Some(&rest[..end]) });
        }
    }
    if line.is_empty() || line.starts_with("//") || line.starts_with(|c: char| c.is_whitespace() || c == '}' || c == ')' || c == ']') {
        None
    } else {
        Some(None)
    }
}

fn is_comment_or_blank(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with("//")
}

fn split(runtime: &'static str) -> Vec<Piece> {
    // Byte offsets where each piece starts, with the name it makes.
    let mut starts: Vec<(usize, Option<&'static str>)> = vec![(0, None)];
    let mut offset = 0;
    // Where the run of comment and blank lines just before this line began.
    let mut lead: Option<usize> = None;
    for line in runtime.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if let Some(name) = starts_piece(bare) {
            starts.push((lead.unwrap_or(offset), name));
            lead = None;
        } else if bare.is_empty() || bare.starts_with("//") {
            lead.get_or_insert(offset);
        } else {
            lead = None;
        }
        offset += line.len();
    }
    let mut out = Vec::new();
    for (i, &(start, name)) in starts.iter().enumerate() {
        let end = starts.get(i + 1).map_or(runtime.len(), |s| s.0);
        let text = &runtime[start..end];
        let mut uses: Vec<&'static str> = words(text).filter(|w| Some(*w) != name).collect();
        uses.sort_unstable();
        uses.dedup();
        // The first piece is the file's opening comment and "use strict".
        out.push(Piece { name: if i == 0 { None } else { name }, text, uses });
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// The words in some JavaScript, outside whole comment lines.
pub(crate) fn words(js: &str) -> impl Iterator<Item = &str> {
    js.lines().filter(|l| !is_comment_or_blank(l)).flat_map(|line| {
        line.split(|c: char| !is_word_char(c)).filter(|w| w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$'))
    })
}

/// The runtime with only the pieces `program` (the JavaScript that follows
/// it) needs, in their first order.
pub fn trimmed_runtime(program: &str) -> String {
    let pieces = pieces();
    let by_name: HashMap<&str, usize> =
        pieces.iter().enumerate().filter_map(|(i, p)| p.name.map(|n| (n, i))).collect();
    let mut keep = vec![false; pieces.len()];
    let mut seen: HashSet<&str> = HashSet::new();
    let mut todo: Vec<usize> = Vec::new();
    let reach = |word: &str, keep: &mut Vec<bool>, todo: &mut Vec<usize>| {
        if let Some(&i) = by_name.get(word) {
            if !keep[i] {
                keep[i] = true;
                todo.push(i);
            }
        }
    };
    for (i, p) in pieces.iter().enumerate() {
        if p.name.is_none() {
            keep[i] = true;
            todo.push(i);
        }
    }
    for word in words(program) {
        if seen.insert(word) {
            reach(word, &mut keep, &mut todo);
        }
    }
    while let Some(i) = todo.pop() {
        for word in &pieces[i].uses {
            reach(word, &mut keep, &mut todo);
        }
    }
    let mut out = String::with_capacity(RUNTIME_JS.len());
    for (p, k) in pieces.iter().zip(&keep) {
        if *k {
            out.push_str(p.text);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_has_a_name_or_is_kept() {
        let ps = pieces();
        // The runtime is made of named pieces, apart from a few lines.
        let unnamed: Vec<&str> = ps.iter().filter(|p| p.name.is_none()).map(|p| p.text.trim()).collect();
        assert!(unnamed.len() <= 3, "unnamed pieces: {unnamed:?}");
        // Cutting it up loses nothing.
        let whole: String = ps.iter().map(|p| p.text).collect();
        assert_eq!(whole, RUNTIME_JS);
        // Each name is made once.
        let mut names: Vec<&str> = ps.iter().filter_map(|p| p.name).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
    }

    #[test]
    fn keeps_what_is_named_and_what_that_names() {
        let small = trimmed_runtime("rv_out(\"hi\");");
        assert!(small.contains("function rv_out("));
        assert!(small.contains("function rv_flush("), "rv_out needs rv_flush");
        assert!(!small.contains("function rv_web_call("));
        assert!(small.len() < RUNTIME_JS.len());
        // A comment line naming something doesn't keep it.
        let same = trimmed_runtime("// rv_web_call\nrv_out(\"hi\");");
        assert_eq!(small, same);
    }
}
