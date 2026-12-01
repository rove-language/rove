//! The brackets around a settings tag, as in `sort(x) <method: quick>`.
//!
//! The design doc hasn't settled on `< >` yet (`[ ]` and `#{ }` are also on
//! the table), so the lexer and parser only ever refer to these two
//! constants. To try another style, change them here; the lexer picks up any
//! new symbol automatically.
//!
//! `<` and `>` double as "less than" and "greater than", which is why the
//! parser only treats `<` as a tag when it is followed by `name:`.

pub const TAG_OPEN: &str = "<";
pub const TAG_CLOSE: &str = ">";
