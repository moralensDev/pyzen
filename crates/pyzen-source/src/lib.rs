//! Foundational source-file types for the Pyzen compiler.
//!
//! This crate owns the representation of source text and byte spans. It is
//! deliberately independent of the lexer, parser and diagnostics so that every
//! later phase can share the same location model.
//!
//! # Example
//!
//! ```
//! use pyzen_source::{SourceFile, Span};
//!
//! let file = SourceFile::new("main.pyzen", "x: int = 1\n");
//! assert_eq!(file.slice(Span::new(9, 10)), Some("1"));
//! assert_eq!(file.line_col(9).map(|pos| pos.display_column()), Some(10));
//! ```

#![forbid(unsafe_code)]

mod line_index;
mod source;
mod span;

pub use line_index::{LineCol, LineIndex};
pub use source::SourceFile;
pub use span::Span;
