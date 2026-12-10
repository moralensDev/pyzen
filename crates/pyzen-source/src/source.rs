//! Named UTF-8 source files.

use std::fmt;
use std::sync::Arc;

use crate::{LineCol, LineIndex, Span};

/// A named UTF-8 source file.
///
/// Cloning a `SourceFile` is cheap: the name, text and line index are shared
/// through reference-counted pointers.
#[derive(Clone)]
pub struct SourceFile {
    name: Arc<str>,
    text: Arc<str>,
    line_index: Arc<LineIndex>,
}

impl SourceFile {
    /// Creates a source file from a name and its text.
    #[must_use]
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let name: Arc<str> = Arc::from(name.into());
        let text: Arc<str> = Arc::from(text.into());
        let line_index = Arc::new(LineIndex::new(&text));

        Self {
            name,
            text,
            line_index,
        }
    }

    /// Returns the file name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the source text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Returns whether the file is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Returns the span covering the whole file.
    #[must_use]
    pub fn span(&self) -> Span {
        Span::new(0, self.text.len())
    }

    /// Returns the text covered by `span`.
    ///
    /// Returns `None` if the span is out of bounds or does not lie on UTF-8
    /// character boundaries.
    #[must_use]
    pub fn slice(&self, span: Span) -> Option<&str> {
        self.text.get(span.start()..span.end())
    }

    /// Returns the line index.
    #[must_use]
    pub fn line_index(&self) -> &LineIndex {
        &self.line_index
    }

    /// Converts a byte offset to a zero-based line and column.
    #[must_use]
    pub fn line_col(&self, offset: usize) -> Option<LineCol> {
        self.line_index.line_col(offset, &self.text)
    }

    /// Returns the text of a line, excluding its terminator.
    #[must_use]
    pub fn line_text(&self, line: usize) -> Option<&str> {
        self.line_index.line_text(line, &self.text)
    }
}

impl fmt::Debug for SourceFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SourceFile")
            .field("name", &self.name)
            .field("len", &self.text.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::SourceFile;
    use crate::{LineCol, Span};

    #[test]
    fn exposes_name_text_and_span() {
        let file = SourceFile::new("main.pyzen", "print(1)\n");
        assert_eq!(file.name(), "main.pyzen");
        assert_eq!(file.text(), "print(1)\n");
        assert_eq!(file.len(), 9);
        assert!(!file.is_empty());
        assert_eq!(file.span(), Span::new(0, 9));
    }

    #[test]
    fn slices_spans_and_rejects_invalid_boundaries() {
        let file = SourceFile::new("main.pyzen", "ñx");
        assert_eq!(file.slice(Span::new(0, 2)), Some("ñ"));
        assert_eq!(file.slice(Span::new(2, 3)), Some("x"));
        assert_eq!(file.slice(Span::new(0, 3)), Some("ñx"));
        assert_eq!(file.slice(Span::new(1, 2)), None);
        assert_eq!(file.slice(Span::new(0, 10)), None);
    }

    #[test]
    fn converts_offsets_to_line_and_column() {
        let file = SourceFile::new("main.pyzen", "uno\ndos\n");
        assert_eq!(file.line_col(0), Some(LineCol::new(0, 0)));
        assert_eq!(file.line_col(4), Some(LineCol::new(1, 0)));
        assert_eq!(file.line_col(7), Some(LineCol::new(1, 3)));
        assert_eq!(file.line_text(0), Some("uno"));
        assert_eq!(file.line_text(1), Some("dos"));
        assert_eq!(file.line_text(2), Some(""));
    }

    #[test]
    fn empty_file_is_supported() {
        let file = SourceFile::new("empty.pyzen", "");
        assert!(file.is_empty());
        assert_eq!(file.len(), 0);
        assert_eq!(file.span(), Span::new(0, 0));
        assert_eq!(file.slice(Span::new(0, 0)), Some(""));
        assert_eq!(file.line_col(0), Some(LineCol::new(0, 0)));
    }

    #[test]
    fn clone_shares_the_source() {
        let file = SourceFile::new("main.pyzen", "abc");
        let clone = file.clone();
        assert_eq!(clone.name(), file.name());
        assert_eq!(clone.text(), file.text());
        assert_eq!(clone.span(), file.span());
    }

    #[test]
    fn debug_does_not_include_the_full_text() {
        let file = SourceFile::new("main.pyzen", "contenido muy largo");
        let debug = format!("{file:?}");
        assert!(debug.contains("main.pyzen"));
        assert!(debug.contains("len"));
        assert!(!debug.contains("contenido muy largo"));
    }
}
