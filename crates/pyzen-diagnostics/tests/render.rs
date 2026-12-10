//! Integration tests for the public diagnostics API.

use pyzen_diagnostics::{Diagnostic, Severity, codes, render};
use pyzen_source::{SourceFile, Span};

#[test]
fn renders_a_complete_type_error() {
    let source = SourceFile::new(
        "main.pyzen",
        "def multiplicar(a: int, b: int) -> int:\n    return a * b\n\n\nresultado: int = multiplicar(\"cinco\", 4)\n",
    );

    let argument = source
        .text()
        .find("\"cinco\"")
        .expect("the argument is present");
    let diagnostic = Diagnostic::error(
        codes::E0302_TYPE_MISMATCH_ARGUMENT,
        "tipo incompatible en el argumento",
    )
    .with_label(
        Span::new(argument, argument + 7),
        "se esperaba int, se recibió str",
    )
    .with_note("la función multiplicar espera int en el primer parámetro")
    .with_help("convierte el valor o pasa un entero");

    let rendered = render(&diagnostic, &source);

    assert!(rendered.starts_with("error[E0302]: tipo incompatible en el argumento\n"));
    assert!(rendered.contains(" --> main.pyzen:5:30\n"));
    assert!(rendered.contains("5 | resultado: int = multiplicar(\"cinco\", 4)\n"));
    assert!(rendered.contains("se esperaba int, se recibió str"));
    assert!(rendered.contains("= nota: la función multiplicar espera int"));
    assert!(rendered.contains("= ayuda: convierte el valor o pasa un entero"));
}

#[test]
fn renders_multiple_diagnostics_independently() {
    let source = SourceFile::new("main.pyzen", "x: int = 1\n");

    let first = Diagnostic::warning(codes::W2002_UNUSED_VARIABLE, "variable no usada")
        .with_label(Span::new(0, 1), "x");
    let second = Diagnostic::error(codes::E0301_TYPE_MISMATCH_ASSIGNMENT, "tipo incompatible")
        .with_label(Span::new(9, 10), "1");

    let first_rendered = render(&first, &source);
    let second_rendered = render(&second, &source);

    assert!(first_rendered.starts_with("aviso[W2002]"));
    assert!(first_rendered.contains("1 | x: int = 1"));
    assert!(second_rendered.starts_with("error[E0301]"));
    assert!(second_rendered.contains("1 | x: int = 1"));
}

#[test]
fn preserves_structured_diagnostic_data() {
    let diagnostic = Diagnostic::new(
        codes::E5003_LINK_FAILURE,
        Severity::Error,
        "fallo de enlazado",
    )
    .with_note("no se encontró el runtime")
    .with_help("revisa la instalación");

    assert_eq!(diagnostic.code().as_str(), "E5003");
    assert_eq!(diagnostic.severity(), Severity::Error);
    assert!(diagnostic.labels().is_empty());
    assert_eq!(diagnostic.notes().len(), 1);
    assert_eq!(diagnostic.help(), Some("revisa la instalación"));
    assert!(diagnostic.primary_label().is_none());
}
