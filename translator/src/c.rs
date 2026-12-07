//! Small helpers for writing C.

/// A C string literal holding exactly these bytes. Anything that isn't
/// plain printable ASCII is written as an octal escape, which (unlike a hex
/// escape) can't swallow the characters after it.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for byte in text.bytes() {
        match byte {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'?' => out.push_str("\\?"), // no trigraphs
            0x20..=0x7e => out.push(byte as char),
            _ => out.push_str(&format!("\\{byte:03o}")),
        }
    }
    out.push('"');
    out
}

/// A Rove name made safe to use as part of a C name.
pub fn ident(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push_str(&format!("_u{:x}_", c as u32));
        }
    }
    out
}

/// A decimal number as a C double literal that reads back exactly.
pub fn double(n: f64) -> String {
    let text = format!("{n:?}");
    if text.contains(['.', 'e', 'E']) {
        text
    } else {
        format!("{text}.0")
    }
}

/// C code, indented as it's written.
#[derive(Default)]
pub struct Code {
    pub text: String,
    pub indent: usize,
}

impl Code {
    pub fn line(&mut self, line: impl AsRef<str>) {
        for _ in 0..self.indent {
            self.text.push_str("    ");
        }
        self.text.push_str(line.as_ref());
        self.text.push('\n');
    }

    pub fn open(&mut self, line: impl AsRef<str>) {
        self.line(line);
        self.indent += 1;
    }

    pub fn close(&mut self, line: impl AsRef<str>) {
        self.indent -= 1;
        self.line(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped() {
        assert_eq!(string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(string("é1"), "\"\\303\\2511\"");
        assert_eq!(string("line\n"), "\"line\\012\"");
        assert_eq!(string("??="), "\"\\?\\?=\"");
    }

    #[test]
    fn doubles_read_back() {
        assert_eq!(double(2.5), "2.5");
        assert_eq!(double(52.0), "52.0");
        assert_eq!(double(1e100), "1e100");
    }
}
