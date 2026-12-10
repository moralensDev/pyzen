//! Terminal rendering for diagnostics.

use std::fmt::Write as _;

use pyzen_source::SourceFile;

use crate::{Diagnostic, Label, LabelStyle};

/// Renders `diagnostic` against `source` as plain text.
#[must_use]
pub fn render(diagnostic: &Diagnostic, source: &SourceFile) -> String {
    Renderer::new(source).render(diagnostic)
}

/// A plain-text terminal renderer.
///
/// The renderer does not use colors. Tabs are expanded to 8 columns so that
/// carets line up with the displayed source. Columns count Unicode scalar
/// values; wide or combining characters may still require terminal-specific
/// alignment.
#[derive(Debug)]
pub struct Renderer<'a> {
    source: &'a SourceFile,
}

impl<'a> Renderer<'a> {
    /// Creates a renderer for `source`.
    #[must_use]
    pub const fn new(source: &'a SourceFile) -> Self {
        Self { source }
    }

    /// Renders a diagnostic.
    #[must_use]
    pub fn render(&self, diagnostic: &Diagnostic) -> String {
        let mut output = String::new();
        let _ = writeln!(
            output,
            "{}[{}]: {}",
            diagnostic.severity().as_str(),
            diagnostic.code(),
            diagnostic.message()
        );

        let labels = sorted_labels(diagnostic);
        if labels.is_empty() {
            self.render_notes(&mut output, diagnostic, 1);
            return output;
        }

        let Some(location_label) = diagnostic
            .primary_label()
            .or_else(|| labels.first().copied())
        else {
            self.render_notes(&mut output, diagnostic, 1);
            return output;
        };

        let Some(location) = self.source.line_col(location_label.span().start()) else {
            self.render_notes(&mut output, diagnostic, 1);
            return output;
        };

        let width = self.gutter_width(&labels);
        let pad = " ".repeat(width);

        let _ = writeln!(
            output,
            "{pad}--> {}:{}:{}",
            self.source.name(),
            location.display_line(),
            location.display_column()
        );
        let _ = writeln!(output, "{pad} |");

        self.render_labels(&mut output, &labels, width);

        if !diagnostic.notes().is_empty() || diagnostic.help().is_some() {
            let _ = writeln!(output, "{pad} |");
            self.render_notes(&mut output, diagnostic, width);
        }

        output
    }

    fn gutter_width(&self, labels: &[&Label]) -> usize {
        labels
            .iter()
            .filter_map(|label| self.source.line_col(label.span().start()))
            .map(|position| position.display_line().to_string().len())
            .max()
            .unwrap_or(1)
            .max(1)
    }

    fn render_labels(&self, output: &mut String, labels: &[&Label], width: usize) {
        let mut index = 0;

        while index < labels.len() {
            let Some(start) = self.source.line_col(labels[index].span().start()) else {
                index += 1;
                continue;
            };

            let line = start.line;
            let mut group_end = index + 1;
            while group_end < labels.len() {
                match self.source.line_col(labels[group_end].span().start()) {
                    Some(position) if position.line == line => group_end += 1,
                    _ => break,
                }
            }

            let Some(line_text) = self.source.line_text(line) else {
                index = group_end;
                continue;
            };

            let display_line = expand_tabs(line_text);
            let _ = writeln!(
                output,
                "{:>width$} | {}",
                start.display_line(),
                display_line,
                width = width
            );

            for label in &labels[index..group_end] {
                self.render_label_underline(output, label, width, line_text, &display_line);
            }

            index = group_end;
        }
    }

    fn render_label_underline(
        &self,
        output: &mut String,
        label: &Label,
        width: usize,
        line_text: &str,
        display_line: &str,
    ) {
        let Some(start) = self.source.line_col(label.span().start()) else {
            return;
        };
        let end = self.source.line_col(label.span().end()).unwrap_or(start);
        let start_display = display_column(line_text, start.column);
        let end_display = if end.line == start.line {
            display_column(line_text, end.column)
        } else {
            display_line.chars().count()
        };
        let caret_len = end_display.saturating_sub(start_display).max(1);

        let marker = match label.style() {
            LabelStyle::Primary => '^',
            LabelStyle::Secondary => '-',
        };

        let mut message = label.message().to_owned();
        if end.line > start.line {
            if message.is_empty() {
                message.push_str("...");
            } else {
                message.push_str(" ...");
            }
        }

        let pad = " ".repeat(width);
        let underline = format!(
            "{}{}",
            " ".repeat(start_display),
            marker.to_string().repeat(caret_len)
        );
        if message.is_empty() {
            let _ = writeln!(output, "{pad} | {underline}");
        } else {
            let _ = writeln!(output, "{pad} | {underline} {message}");
        }
    }

    fn render_notes(&self, output: &mut String, diagnostic: &Diagnostic, width: usize) {
        let pad = " ".repeat(width);
        for note in diagnostic.notes() {
            let _ = writeln!(output, "{pad} = nota: {note}");
        }
        if let Some(help) = diagnostic.help() {
            let _ = writeln!(output, "{pad} = ayuda: {help}");
        }
    }
}

fn sorted_labels(diagnostic: &Diagnostic) -> Vec<&Label> {
    let mut labels: Vec<&Label> = diagnostic.labels().iter().collect();
    labels.sort_by_key(|label| (label.span().start(), label.span().end()));
    labels
}

fn expand_tabs(text: &str) -> String {
    let mut expanded = String::new();
    let mut column = 0;

    for character in text.chars() {
        if character == '\t' {
            let spaces = 8 - (column % 8);
            for _ in 0..spaces {
                expanded.push(' ');
            }
            column += spaces;
        } else {
            expanded.push(character);
            column += 1;
        }
    }

    expanded
}

fn display_column(text: &str, character_column: usize) -> usize {
    let mut column = 0;
    for character in text.chars().take(character_column) {
        if character == '\t' {
            column += 8 - (column % 8);
        } else {
            column += 1;
        }
    }
    column
}

#[cfg(test)]
mod tests {
    use super::{display_column, expand_tabs, render};
    use crate::Diagnostic;
    use crate::codes;
    use pyzen_source::{SourceFile, Span};

    #[test]
    fn renders_an_error_with_a_primary_label_and_help() {
        let source = SourceFile::new("main.pyzen", "edad: int = \"veinte\"\n");
        let diagnostic = Diagnostic::error(
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
            "tipo incompatible en la asignación",
        )
        .with_label(Span::new(12, 20), "se esperaba int, se recibió str")
        .with_help("proporciona un valor entero o cambia el tipo declarado");

        let expected = format!(
            concat!(
                "error[E0301]: tipo incompatible en la asignación\n",
                " --> main.pyzen:1:13\n",
                "  |\n",
                "1 | edad: int = \"veinte\"\n",
                "  | {}^^^^^^^^ se esperaba int, se recibió str\n",
                "  |\n",
                "  = ayuda: proporciona un valor entero o cambia el tipo declarado\n"
            ),
            " ".repeat(12)
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn renders_primary_and_secondary_labels_on_the_same_line() {
        let source = SourceFile::new("main.pyzen", "x: int = 1\n");
        let diagnostic = Diagnostic::error(
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
            "tipo incompatible en la asignación",
        )
        .with_label(Span::new(0, 1), "nombre")
        .with_secondary_label(Span::new(9, 10), "valor");

        let expected = format!(
            concat!(
                "error[E0301]: tipo incompatible en la asignación\n",
                " --> main.pyzen:1:1\n",
                "  |\n",
                "1 | x: int = 1\n",
                "  | ^ nombre\n",
                "  | {}- valor\n"
            ),
            " ".repeat(9)
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn counts_unicode_columns_in_scalar_values() {
        let source = SourceFile::new("unicode.pyzen", "ñ: str = \"ok\"\n");
        let diagnostic =
            Diagnostic::error(codes::E0302_TYPE_MISMATCH_ARGUMENT, "tipo incompatible")
                .with_label(Span::new(10, 14), "cadena");

        let expected = format!(
            concat!(
                "error[E0302]: tipo incompatible\n",
                " --> unicode.pyzen:1:10\n",
                "  |\n",
                "1 | ñ: str = \"ok\"\n",
                "  | {}^^^^ cadena\n"
            ),
            " ".repeat(9)
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn renders_crlf_sources_without_the_carriage_return() {
        let source = SourceFile::new("crlf.pyzen", "a\r\nb\r\n");
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::new(3, 4), "aquí");

        let expected = concat!(
            "error[E0301]: error\n",
            " --> crlf.pyzen:2:1\n",
            "  |\n",
            "2 | b\n",
            "  | ^ aquí\n"
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn multi_line_labels_underline_the_first_line_and_mark_continuation() {
        let source = SourceFile::new("multi.pyzen", "a\nb\n");
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::new(0, 3), "abarca varias líneas");

        let expected = concat!(
            "error[E0301]: error\n",
            " --> multi.pyzen:1:1\n",
            "  |\n",
            "1 | a\n",
            "  | ^ abarca varias líneas ...\n"
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn renders_notes_and_help_without_labels() {
        let source = SourceFile::new("main.pyzen", "");
        let diagnostic = Diagnostic::warning(codes::W2001_UNREACHABLE_CODE, "código inalcanzable")
            .with_note("esta línea nunca se ejecuta")
            .with_help("elimina el código o corrige el flujo");

        let expected = concat!(
            "aviso[W2001]: código inalcanzable\n",
            "  = nota: esta línea nunca se ejecuta\n",
            "  = ayuda: elimina el código o corrige el flujo\n"
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn renders_an_empty_span_with_one_caret() {
        let source = SourceFile::new("main.pyzen", "abc\n");
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::empty(1), "vacío");

        let expected = concat!(
            "error[E0301]: error\n",
            " --> main.pyzen:1:2\n",
            "  |\n",
            "1 | abc\n",
            "  |  ^ vacío\n"
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn out_of_bounds_labels_do_not_panic() {
        let source = SourceFile::new("main.pyzen", "abc\n");
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::new(100, 101), "fuera");

        assert_eq!(render(&diagnostic, &source), "error[E0301]: error\n");
    }

    #[test]
    fn expands_tabs_for_display_and_caret_alignment() {
        let source = SourceFile::new("tab.pyzen", "\tfoo\n");
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::new(1, 4), "foo");

        let expected = format!(
            concat!(
                "error[E0301]: error\n",
                " --> tab.pyzen:1:2\n",
                "  |\n",
                "1 | {}foo\n",
                "  | {}^^^ foo\n"
            ),
            " ".repeat(8),
            " ".repeat(8)
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn aligns_multi_digit_line_numbers() {
        let text = "0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n";
        let source = SourceFile::new("lines.pyzen", text);
        let diagnostic = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "error")
            .with_label(Span::new(18, 19), "nueve");

        let expected = concat!(
            "error[E0301]: error\n",
            "  --> lines.pyzen:10:1\n",
            "   |\n",
            "10 | 9\n",
            "   | ^ nueve\n"
        );

        assert_eq!(render(&diagnostic, &source), expected);
    }

    #[test]
    fn display_helpers_expand_tabs_to_eight_columns() {
        assert_eq!(expand_tabs("\tfoo"), "        foo");
        assert_eq!(expand_tabs("a\tb"), "a       b");
        assert_eq!(display_column("\tfoo", 0), 0);
        assert_eq!(display_column("\tfoo", 1), 8);
        assert_eq!(display_column("\tfoo", 4), 11);
    }
}
