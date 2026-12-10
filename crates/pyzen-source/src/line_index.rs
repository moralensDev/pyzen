//! Mapping between byte offsets and line/column positions.

use crate::Span;

/// A zero-based line and column position.
///
/// The column counts Unicode scalar values, not bytes. Use
/// [`LineCol::display_line`] and [`LineCol::display_column`] for one-based
/// values in diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LineCol {
    /// Zero-based line number.
    pub line: usize,
    /// Zero-based column in Unicode scalar values.
    pub column: usize,
}

impl LineCol {
    /// Creates a zero-based position.
    #[must_use]
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }

    /// Returns the one-based line number used in diagnostics.
    #[must_use]
    pub const fn display_line(self) -> usize {
        self.line + 1
    }

    /// Returns the one-based column used in diagnostics.
    #[must_use]
    pub const fn display_column(self) -> usize {
        self.column + 1
    }
}

/// Line start and end offsets for a source text.
///
/// Only `LF` terminates a line. A `CR` immediately before the `LF` is treated
/// as part of the terminator and excluded from the line text. A lone `CR` is
/// left in the line text; the lexer is responsible for rejecting it.
#[derive(Clone, Debug)]
pub struct LineIndex {
    starts: Vec<usize>,
    ends: Vec<usize>,
    len: usize,
}

impl LineIndex {
    /// Builds an index for `text`.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut starts = Vec::new();
        let mut ends = Vec::new();
        let mut line_start = 0;

        for (index, byte) in bytes.iter().enumerate() {
            if *byte != b'\n' {
                continue;
            }

            let mut line_end = index;
            if line_end > line_start && bytes[line_end - 1] == b'\r' {
                line_end -= 1;
            }

            starts.push(line_start);
            ends.push(line_end);
            line_start = index + 1;
        }

        starts.push(line_start);
        ends.push(bytes.len());

        Self {
            starts,
            ends,
            len: bytes.len(),
        }
    }

    /// Returns the number of lines.
    ///
    /// An empty file has one empty line. A file ending in a newline has a final
    /// empty line.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Returns the start offset of `line`.
    #[must_use]
    pub fn line_start(&self, line: usize) -> Option<usize> {
        self.starts.get(line).copied()
    }

    /// Returns the end offset of `line`, excluding the line terminator.
    #[must_use]
    pub fn line_end(&self, line: usize) -> Option<usize> {
        self.ends.get(line).copied()
    }

    /// Returns the span of `line`, excluding the line terminator.
    #[must_use]
    pub fn line_span(&self, line: usize) -> Option<Span> {
        let start = self.line_start(line)?;
        let end = self.line_end(line)?;
        Some(Span::new(start, end))
    }

    /// Returns the text of `line`, excluding the line terminator.
    #[must_use]
    pub fn line_text<'a>(&self, line: usize, text: &'a str) -> Option<&'a str> {
        let span = self.line_span(line)?;
        text.get(span.start()..span.end())
    }

    /// Converts a byte offset to a zero-based line and column.
    ///
    /// Returns `None` if `offset` is beyond the text or not on a UTF-8
    /// character boundary. `text` must be the text indexed by this instance.
    #[must_use]
    pub fn line_col(&self, offset: usize, text: &str) -> Option<LineCol> {
        if offset > self.len || !text.is_char_boundary(offset) {
            return None;
        }

        let line = match self.starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };

        let start = *self.starts.get(line)?;
        let column = text.get(start..offset)?.chars().count();
        Some(LineCol::new(line, column))
    }

    /// Returns the total length in bytes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the indexed text is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    use super::{LineCol, LineIndex};

    #[test]
    fn empty_text_has_one_empty_line() {
        let index = LineIndex::new("");
        assert_eq!(index.line_count(), 1);
        assert!(index.is_empty());
        assert_eq!(index.len(), 0);
        assert_eq!(index.line_start(0), Some(0));
        assert_eq!(index.line_end(0), Some(0));
        assert_eq!(index.line_text(0, ""), Some(""));
        assert_eq!(index.line_col(0, ""), Some(LineCol::new(0, 0)));
        assert_eq!(index.line_col(1, ""), None);
    }

    #[test]
    fn single_line_without_newline() {
        let text = "abc";
        let index = LineIndex::new(text);
        assert_eq!(index.line_count(), 1);
        assert_eq!(index.line_text(0, text), Some("abc"));
        assert_eq!(index.line_col(0, text), Some(LineCol::new(0, 0)));
        assert_eq!(index.line_col(2, text), Some(LineCol::new(0, 2)));
        assert_eq!(index.line_col(3, text), Some(LineCol::new(0, 3)));
        assert_eq!(index.line_col(4, text), None);
    }

    #[test]
    fn multiple_lines_and_trailing_newline() {
        let text = "a\nb\n";
        let index = LineIndex::new(text);
        assert_eq!(index.line_count(), 3);
        assert_eq!(index.line_text(0, text), Some("a"));
        assert_eq!(index.line_text(1, text), Some("b"));
        assert_eq!(index.line_text(2, text), Some(""));
        assert_eq!(index.line_col(2, text), Some(LineCol::new(1, 0)));
        assert_eq!(index.line_col(3, text), Some(LineCol::new(1, 1)));
        assert_eq!(index.line_col(4, text), Some(LineCol::new(2, 0)));
        assert_eq!(index.line_col(5, text), None);
    }

    #[test]
    fn crlf_terminators_are_excluded_from_line_text() {
        let text = "a\r\nb\r\n";
        let index = LineIndex::new(text);
        assert_eq!(index.line_count(), 3);
        assert_eq!(index.line_text(0, text), Some("a"));
        assert_eq!(index.line_text(1, text), Some("b"));
        assert_eq!(index.line_text(2, text), Some(""));
        assert_eq!(index.line_col(3, text), Some(LineCol::new(1, 0)));
        assert_eq!(index.line_col(4, text), Some(LineCol::new(1, 1)));
    }

    #[test]
    fn columns_count_unicode_scalar_values() {
        let text = "ñ\nx";
        let index = LineIndex::new(text);
        assert_eq!(index.line_text(0, text), Some("ñ"));
        assert_eq!(index.line_col(0, text), Some(LineCol::new(0, 0)));
        assert_eq!(index.line_col(2, text), Some(LineCol::new(0, 1)));
        assert_eq!(index.line_col(3, text), Some(LineCol::new(1, 0)));
        assert_eq!(
            index.line_col(1, text),
            None,
            "offset inside ñ is not a boundary"
        );
    }

    #[test]
    fn line_span_and_bounds_are_checked() {
        let text = "uno\ndos";
        let index = LineIndex::new(text);
        assert_eq!(index.line_span(0), Some(crate::Span::new(0, 3)));
        assert_eq!(index.line_span(1), Some(crate::Span::new(4, 7)));
        assert_eq!(index.line_span(2), None);
        assert_eq!(index.line_start(2), None);
        assert_eq!(index.line_end(2), None);
        assert_eq!(index.line_text(2, text), None);
    }

    #[test]
    fn line_col_rejects_offsets_beyond_the_text() {
        let text = "abc";
        let index = LineIndex::new(text);
        assert_eq!(index.line_col(10, text), None);
    }

    #[test]
    fn line_col_works_at_line_starts() {
        let text = "a\nb\nc";
        let index = LineIndex::new(text);
        assert_eq!(index.line_col(0, text), Some(LineCol::new(0, 0)));
        assert_eq!(index.line_col(2, text), Some(LineCol::new(1, 0)));
        assert_eq!(index.line_col(4, text), Some(LineCol::new(2, 0)));
    }
}
