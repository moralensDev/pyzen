//! Runtime error formatting and process termination (`E6001`–`E6005`).

#![forbid(unsafe_code)]

use std::io::{self, Write as _};
use std::process;

use pyzen_diagnostics::{Diagnostic, DiagnosticCode, render};
use pyzen_source::Span;

use crate::arena::with_state;

/// Prints a structured runtime diagnostic to `stderr` (using the embedded
/// [`pyzen_source::SourceFile`] when available) and terminates the process with exit code `1`.
pub fn abort_with_diagnostic(
    code: DiagnosticCode,
    message: &str,
    label_msg: &str,
    byte_start: u32,
    byte_end: u32,
) -> ! {
    let _ = io::stdout().flush();

    let rendered = with_state(|state| {
        let start = byte_start as usize;
        let end = (byte_end as usize).max(start);
        if let Some(source) = state.source() {
            let mut diag = Diagnostic::error(code, message);
            if start <= source.text().len() && end <= source.text().len() && (start > 0 || end > 0)
            {
                diag = diag.with_label(Span::new(start, end), label_msg);
            }
            render(&diag, source)
        } else {
            format!("error[{code}]: {message}\n")
        }
    });

    let _ = io::stderr().write_all(rendered.as_bytes());
    let _ = io::stderr().flush();
    process::exit(1)
}
