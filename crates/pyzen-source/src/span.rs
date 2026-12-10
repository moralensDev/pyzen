//! Byte ranges within a source file.

use std::fmt;
use std::ops::Range;

/// A half-open byte range `[start, end)` in a source file.
///
/// Spans are cheap to copy and are used to attach locations to tokens, AST
/// nodes and diagnostics.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// Creates a span from byte offsets.
    ///
    /// # Panics
    ///
    /// Panics if `start > end`. This is a programmer error, not a diagnostic
    /// for untrusted input.
    #[must_use]
    pub const fn new(start: usize, end: usize) -> Self {
        assert!(start <= end, "span start must not exceed span end");
        Self { start, end }
    }

    /// Creates an empty span at `offset`.
    #[must_use]
    pub const fn empty(offset: usize) -> Self {
        Self {
            start: offset,
            end: offset,
        }
    }

    /// Returns the start byte offset.
    #[must_use]
    pub const fn start(self) -> usize {
        self.start
    }

    /// Returns the end byte offset.
    #[must_use]
    pub const fn end(self) -> usize {
        self.end
    }

    /// Returns the length in bytes.
    #[must_use]
    pub const fn len(self) -> usize {
        self.end - self.start
    }

    /// Returns whether the span is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Returns whether `offset` lies inside the half-open span.
    #[must_use]
    pub const fn contains(self, offset: usize) -> bool {
        self.start <= offset && offset < self.end
    }

    /// Returns whether `other` is fully contained in this span.
    #[must_use]
    pub const fn contains_span(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }

    /// Returns the smallest span that covers both spans.
    #[must_use]
    pub const fn join(self, other: Self) -> Self {
        let start = if self.start < other.start {
            self.start
        } else {
            other.start
        };
        let end = if self.end > other.end {
            self.end
        } else {
            other.end
        };
        Self { start, end }
    }

    /// Converts the span to a `Range<usize>`.
    #[must_use]
    pub fn to_range(self) -> Range<usize> {
        self.start..self.end
    }
}

impl fmt::Debug for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}..{}", self.start, self.end)
    }
}

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}..{}", self.start, self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::Span;

    #[test]
    fn constructs_and_reports_offsets() {
        let span = Span::new(3, 7);
        assert_eq!(span.start(), 3);
        assert_eq!(span.end(), 7);
        assert_eq!(span.len(), 4);
        assert!(!span.is_empty());
        assert_eq!(span.to_range(), 3..7);
    }

    #[test]
    fn empty_span_has_zero_length() {
        let span = Span::empty(5);
        assert_eq!(span.start(), 5);
        assert_eq!(span.end(), 5);
        assert_eq!(span.len(), 0);
        assert!(span.is_empty());
    }

    #[test]
    fn contains_uses_half_open_range() {
        let span = Span::new(2, 5);
        assert!(!span.contains(1));
        assert!(span.contains(2));
        assert!(span.contains(4));
        assert!(!span.contains(5));
    }

    #[test]
    fn contains_span_checks_full_containment() {
        let outer = Span::new(2, 10);
        assert!(outer.contains_span(Span::new(2, 5)));
        assert!(outer.contains_span(Span::new(2, 10)));
        assert!(!outer.contains_span(Span::new(1, 5)));
        assert!(!outer.contains_span(Span::new(5, 11)));
    }

    #[test]
    fn join_covers_both_spans() {
        assert_eq!(Span::new(2, 4).join(Span::new(7, 9)), Span::new(2, 9));
        assert_eq!(Span::new(7, 9).join(Span::new(2, 4)), Span::new(2, 9));
        assert_eq!(Span::new(2, 4).join(Span::new(3, 5)), Span::new(2, 5));
    }

    #[test]
    fn debug_and_display_use_range_notation() {
        let span = Span::new(1, 4);
        assert_eq!(format!("{span:?}"), "1..4");
        assert_eq!(format!("{span}"), "1..4");
    }

    #[test]
    #[should_panic(expected = "span start must not exceed span end")]
    fn rejects_inverted_ranges() {
        let _ = Span::new(4, 2);
    }
}
