//! Structured diagnostics shared by every compiler phase.

use std::fmt;

use pyzen_source::Span;

use crate::code::DiagnosticCode;

/// Severity of a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    /// A compilation or execution error.
    Error,
    /// A non-fatal warning.
    Warning,
    /// Additional context.
    Note,
    /// A suggested fix.
    Help,
}

impl Severity {
    /// Returns the lowercase name used in terminal output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "aviso",
            Self::Note => "nota",
            Self::Help => "ayuda",
        }
    }

    /// Returns the locale-independent identifier used in JSON/editor payloads.
    #[must_use]
    pub const fn as_machine_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Note => "note",
            Self::Help => "help",
        }
    }

    /// Returns whether this severity represents an error.
    #[must_use]
    pub const fn is_error(self) -> bool {
        matches!(self, Self::Error)
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Visual style of a label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LabelStyle {
    /// The main location of the diagnostic.
    Primary,
    /// Additional context.
    Secondary,
}

impl LabelStyle {
    /// Returns the locale-independent identifier used in JSON/editor payloads.
    #[must_use]
    pub const fn as_machine_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
        }
    }
}

/// A message attached to a source range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    span: Span,
    message: String,
    style: LabelStyle,
}

impl Label {
    /// Creates a label.
    #[must_use]
    pub fn new(span: Span, message: impl Into<String>, style: LabelStyle) -> Self {
        Self {
            span,
            message: message.into(),
            style,
        }
    }

    /// Returns the source range.
    #[must_use]
    pub const fn span(&self) -> Span {
        self.span
    }

    /// Returns the label message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the label style.
    #[must_use]
    pub const fn style(&self) -> LabelStyle {
        self.style
    }
}

/// A structured diagnostic.
///
/// Diagnostics are data: compiler phases build them and the CLI or an editor
/// decides how to present them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    code: DiagnosticCode,
    severity: Severity,
    message: String,
    labels: Vec<Label>,
    notes: Vec<String>,
    help: Option<String>,
}

impl Diagnostic {
    /// Creates a diagnostic with no labels, notes or help.
    #[must_use]
    pub fn new(code: DiagnosticCode, severity: Severity, message: impl Into<String>) -> Self {
        Self {
            code,
            severity,
            message: message.into(),
            labels: Vec::new(),
            notes: Vec::new(),
            help: None,
        }
    }

    /// Creates an error diagnostic.
    #[must_use]
    pub fn error(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Error, message)
    }

    /// Creates a warning diagnostic.
    #[must_use]
    pub fn warning(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Warning, message)
    }

    /// Creates a note diagnostic.
    #[must_use]
    pub fn note(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self::new(code, Severity::Note, message)
    }

    /// Adds a primary label.
    #[must_use]
    pub fn with_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels
            .push(Label::new(span, message, LabelStyle::Primary));
        self
    }

    /// Adds a secondary label.
    #[must_use]
    pub fn with_secondary_label(mut self, span: Span, message: impl Into<String>) -> Self {
        self.labels
            .push(Label::new(span, message, LabelStyle::Secondary));
        self
    }

    /// Adds a note.
    #[must_use]
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    /// Sets the help message.
    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Returns the diagnostic code.
    #[must_use]
    pub const fn code(&self) -> DiagnosticCode {
        self.code
    }

    /// Returns the severity.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.severity
    }

    /// Returns the main message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Returns the labels in insertion order.
    #[must_use]
    pub fn labels(&self) -> &[Label] {
        &self.labels
    }

    /// Returns the notes.
    #[must_use]
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Returns the help message, if any.
    #[must_use]
    pub fn help(&self) -> Option<&str> {
        self.help.as_deref()
    }

    /// Returns the first primary label, if any.
    #[must_use]
    pub fn primary_label(&self) -> Option<&Label> {
        self.labels
            .iter()
            .find(|label| label.style == LabelStyle::Primary)
    }

    /// Returns whether this diagnostic is an error.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        self.severity.is_error()
    }
}

#[cfg(test)]
mod tests {
    use super::{Diagnostic, LabelStyle, Severity};
    use crate::codes;
    use pyzen_source::Span;

    #[test]
    fn builds_an_error_with_labels_notes_and_help() {
        let diagnostic = Diagnostic::error(
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
            "tipo incompatible en la asignación",
        )
        .with_label(Span::new(12, 20), "se esperaba int, se recibió str")
        .with_secondary_label(Span::new(0, 4), "variable declarada aquí")
        .with_note("la variable se declaró como int")
        .with_help("proporciona un valor entero");

        assert_eq!(diagnostic.code().as_str(), "E0301");
        assert_eq!(diagnostic.severity(), Severity::Error);
        assert!(diagnostic.is_error());
        assert_eq!(diagnostic.message(), "tipo incompatible en la asignación");
        assert_eq!(diagnostic.labels().len(), 2);
        assert_eq!(diagnostic.notes().len(), 1);
        assert_eq!(diagnostic.help(), Some("proporciona un valor entero"));

        let primary = diagnostic.primary_label().expect("primary label");
        assert_eq!(primary.span(), Span::new(12, 20));
        assert_eq!(primary.style(), LabelStyle::Primary);
        assert_eq!(primary.message(), "se esperaba int, se recibió str");
    }

    #[test]
    fn warnings_and_notes_are_not_errors() {
        let warning = Diagnostic::warning(codes::W2001_UNREACHABLE_CODE, "código inalcanzable");
        let note = Diagnostic::note(codes::E0001_INVALID_CHARACTER, "contexto");
        let help = Diagnostic::new(codes::E0001_INVALID_CHARACTER, Severity::Help, "sugerencia");

        assert!(!warning.is_error());
        assert_eq!(warning.severity().as_str(), "aviso");
        assert_eq!(note.severity().as_str(), "nota");
        assert_eq!(help.severity().as_str(), "ayuda");
    }

    #[test]
    fn primary_label_is_none_without_primary_labels() {
        let diagnostic = Diagnostic::error(codes::E5003_LINK_FAILURE, "fallo de enlazado")
            .with_secondary_label(Span::new(0, 1), "contexto");
        assert!(diagnostic.primary_label().is_none());
    }

    #[test]
    fn severity_display_is_stable() {
        assert_eq!(Severity::Error.to_string(), "error");
        assert_eq!(Severity::Warning.to_string(), "aviso");
        assert_eq!(Severity::Note.to_string(), "nota");
        assert_eq!(Severity::Help.to_string(), "ayuda");
    }
}
