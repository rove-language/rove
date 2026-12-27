/// A place in the source file. Lines and columns start at 1, the same
/// numbers an editor shows. Columns count characters, not bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span {
    pub line: usize,
    pub col: usize,
    /// How many characters to underline when pointing at this spot.
    pub len: usize,
}

impl Span {
    pub fn new(line: usize, col: usize, len: usize) -> Span {
        Span { line, col, len: len.max(1) }
    }
}
