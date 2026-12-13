//! Structured diagnostics and terminal rendering for the Pyzen compiler.
//!
//! Every compiler phase builds [`Diagnostic`] values. The CLI or an editor
//! decides how to present them. This crate depends only on `pyzen-source`.
//!
//! # Example
//!
//! ```
//! use pyzen_diagnostics::{codes, render, Diagnostic};
//! use pyzen_source::{SourceFile, Span};
//!
//! let source = SourceFile::new("main.pyzen", "x: int = \"a\"\n");
//! let diagnostic = Diagnostic::error(
//!     codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
//!     "tipo incompatible en la asignación",
//! )
//! .with_label(Span::new(9, 12), "se esperaba int, se recibió str");
//!
//! let text = render(&diagnostic, &source);
//! assert!(text.contains("error[E0301]"));
//! assert!(text.contains("main.pyzen:1:10"));
//! ```

#![forbid(unsafe_code)]

mod code;
mod diagnostic;
mod json;
mod render;

pub use code::{DiagnosticCode, codes};
pub use diagnostic::{Diagnostic, Label, LabelStyle, Severity};
pub use json::{render_json, render_json_array};
pub use render::{Renderer, render, render_ansi};
