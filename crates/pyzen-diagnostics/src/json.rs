//! Zero-dependency RFC 8259 JSON serialization for structured editor diagnostics.
//!
//! Produces deterministic JSON objects (for line-delimited `--error-format=json`
//! streams) and JSON arrays for IDE integrations (VS Code, PyCharm, CI).

use std::fmt::Write as _;

use pyzen_source::SourceFile;

use crate::{Diagnostic, Label};

/// Serializes a single [`Diagnostic`] against `source` as a compact JSON object.
#[must_use]
pub fn render_json(diagnostic: &Diagnostic, source: &SourceFile) -> String {
    let mut out = String::new();
    write_diagnostic_json(&mut out, diagnostic, source);
    out
}

/// Serializes a slice of [`Diagnostic`]s against `source` as a JSON array.
#[must_use]
pub fn render_json_array(diagnostics: &[Diagnostic], source: &SourceFile) -> String {
    let mut out = String::from("[");
    for (index, diagnostic) in diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write_diagnostic_json(&mut out, diagnostic, source);
    }
    out.push(']');
    out
}

fn write_diagnostic_json(out: &mut String, diagnostic: &Diagnostic, source: &SourceFile) {
    out.push_str("{\"file\":");
    write_json_str(out, source.name());
    out.push_str(",\"code\":");
    write_json_str(out, diagnostic.code().as_str());
    out.push_str(",\"severity\":");
    write_json_str(out, diagnostic.severity().as_machine_str());
    out.push_str(",\"message\":");
    write_json_str(out, diagnostic.message());

    out.push_str(",\"labels\":[");
    for (idx, label) in diagnostic.labels().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_label_json(out, label, source);
    }
    out.push(']');

    out.push_str(",\"notes\":[");
    for (idx, note) in diagnostic.notes().iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_json_str(out, note);
    }
    out.push(']');

    out.push_str(",\"help\":");
    match diagnostic.help() {
        Some(help) => write_json_str(out, help),
        None => out.push_str("null"),
    }

    out.push('}');
}

fn write_label_json(out: &mut String, label: &Label, source: &SourceFile) {
    let span = label.span();
    let start_pos = source.line_col(span.start());
    let end_pos = source.line_col(span.end()).or(start_pos);

    out.push_str("{\"style\":");
    write_json_str(out, label.style().as_machine_str());
    out.push_str(",\"message\":");
    write_json_str(out, label.message());
    let _ = write!(
        out,
        ",\"byte_start\":{},\"byte_end\":{}",
        span.start(),
        span.end()
    );

    if let (Some(start), Some(end)) = (start_pos, end_pos) {
        let _ = write!(
            out,
            ",\"start_line\":{},\"start_column\":{},\"end_line\":{},\"end_column\":{}",
            start.display_line(),
            start.display_column(),
            end.display_line(),
            end.display_column()
        );
    } else {
        out.push_str(
            ",\"start_line\":null,\"start_column\":null,\"end_line\":null,\"end_column\":null",
        );
    }

    out.push('}');
}

fn write_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use pyzen_source::{SourceFile, Span};

    use super::{render_json, render_json_array};
    use crate::{Diagnostic, codes};

    #[test]
    fn serializes_structured_diagnostic_with_one_based_positions() {
        let source = SourceFile::new("main.pyzen", "edad: int = \"veinte\"\n");
        let diag = Diagnostic::error(
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
            "tipo incompatible en la asignación",
        )
        .with_label(Span::new(12, 20), "se esperaba `int`, se recibió \"str\"")
        .with_note("declarado en línea 1")
        .with_help("cambia el valor\to el tipo");

        let json = render_json(&diag, &source);
        assert_eq!(
            json,
            concat!(
                "{",
                "\"file\":\"main.pyzen\",",
                "\"code\":\"E0301\",",
                "\"severity\":\"error\",",
                "\"message\":\"tipo incompatible en la asignación\",",
                "\"labels\":[{",
                "\"style\":\"primary\",",
                "\"message\":\"se esperaba `int`, se recibió \\\"str\\\"\",",
                "\"byte_start\":12,",
                "\"byte_end\":20,",
                "\"start_line\":1,",
                "\"start_column\":13,",
                "\"end_line\":1,",
                "\"end_column\":21",
                "}],",
                "\"notes\":[\"declarado en línea 1\"],",
                "\"help\":\"cambia el valor\\to el tipo\"",
                "}"
            )
        );
    }

    #[test]
    fn serializes_out_of_bounds_span_and_multiple_diagnostics_safely() {
        let source = SourceFile::new("a.pyzen", "x = 1\n");
        let d1 = Diagnostic::warning(codes::W2001_UNREACHABLE_CODE, "aviso\n1\u{0007}")
            .with_label(Span::new(50, 55), "fuera");
        let d2 = Diagnostic::error(codes::E2001_UNDEFINED_NAME, "no existe");

        let arr = render_json_array(&[d1, d2], &source);
        assert!(arr.starts_with('[') && arr.ends_with(']'));
        assert!(arr.contains("\"severity\":\"warning\""));
        assert!(arr.contains("\\u0007"));
        assert!(arr.contains("\"start_line\":null"));
        assert!(arr.contains("\"help\":null"));
        assert!(arr.contains("\"code\":\"E2001\""));
    }
}
