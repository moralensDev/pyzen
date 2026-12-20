//! Recursive-descent parser for Pyzen 0.1.
//!
//! Consumes a [`pyzen_source::SourceFile`] (or a pre-lexed slice of
//! [`pyzen_lexer::Token`]s) and produces a [`pyzen_ast::Program`] together with
//! all lexical and syntactic [`pyzen_diagnostics::Diagnostic`]s.
//!
//! # Example
//!
//! ```
//! use pyzen_parser::parse;
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new("main.pyzen", "def doble(x: int) -> int:\n    return x * 2\n");
//! let output = parse(&source);
//! assert!(!output.has_errors());
//! assert_eq!(output.program.statements.len(), 1);
//! ```

#![forbid(unsafe_code)]

mod parser;

use pyzen_ast::Program;
use pyzen_diagnostics::Diagnostic;
use pyzen_lexer::{Token, lex};
use pyzen_source::{SourceFile, Span};

/// Result of parsing a Pyzen source file.
#[derive(Clone, Debug)]
pub struct ParseOutput {
    /// Parsed abstract syntax tree (containing valid statements and recovered nodes).
    pub program: Program,
    /// Lexical and syntactic diagnostics collected during parsing.
    pub diagnostics: Vec<Diagnostic>,
}

impl ParseOutput {
    /// Returns `true` if any error diagnostic was emitted.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Lexes and parses `source` into an AST [`Program`].
#[must_use]
pub fn parse(source: &SourceFile) -> ParseOutput {
    let lexed = lex(source);
    parse_tokens(&lexed.tokens, source.span(), lexed.diagnostics)
}

/// Parses an already-lexed slice of `tokens` spanning `full_span`.
#[must_use]
pub fn parse_tokens(
    tokens: &[Token],
    full_span: Span,
    initial_diagnostics: Vec<Diagnostic>,
) -> ParseOutput {
    let (program, diagnostics) =
        parser::Parser::new(tokens, initial_diagnostics).parse_program(full_span);
    ParseOutput {
        program,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use pyzen_ast::{AssignTarget, BinaryOp, BoolOp, CmpOp, ExprKind, StmtKind, UnaryOp};
    use pyzen_diagnostics::codes;
    use pyzen_source::{SourceFile, Span};

    use super::{parse, parse_tokens};

    #[test]
    fn handles_empty_token_slice_without_panicking() {
        let out = parse_tokens(&[], Span::empty(0), Vec::new());
        assert!(!out.has_errors());
        assert!(out.program.statements.is_empty());
    }

    #[test]
    fn respects_operator_precedence_and_associativity() {
        // `not a and b or 1 + 2 * -3 < 4`
        let src = SourceFile::new("prec.pyzen", "r: bool = not a and b or 1 + 2 * -3 < 4\n");
        let out = parse(&src);
        assert!(!out.has_errors(), "{:?}", out.diagnostics);

        let StmtKind::VarDecl {
            value: Some(expr), ..
        } = &out.program.statements[0].kind
        else {
            panic!("expected VarDecl");
        };

        // Top level: `(... and ...) or (... < ...)`
        let ExprKind::BoolOp {
            left,
            op: BoolOp::Or,
            right,
        } = &expr.kind
        else {
            panic!("expected Or at top, got {:?}", expr.kind);
        };

        // Left of `or`: `(not a) and b`
        let ExprKind::BoolOp {
            left: not_a,
            op: BoolOp::And,
            ..
        } = &left.kind
        else {
            panic!("expected And on left of Or");
        };
        assert!(matches!(
            not_a.kind,
            ExprKind::Unary {
                op: UnaryOp::Not,
                ..
            }
        ));

        // Right of `or`: `(1 + (2 * (-3))) < 4`
        let ExprKind::Compare {
            left: sum,
            op: CmpOp::Lt,
            ..
        } = &right.kind
        else {
            panic!("expected Compare on right of Or");
        };
        let ExprKind::Binary {
            op: BinaryOp::Add,
            right: prod,
            ..
        } = &sum.kind
        else {
            panic!("expected Add inside Compare");
        };
        let ExprKind::Binary {
            op: BinaryOp::Mul,
            right: neg,
            ..
        } = &prod.kind
        else {
            panic!("expected Mul inside Add");
        };
        assert!(matches!(
            neg.kind,
            ExprKind::Unary {
                op: UnaryOp::Neg,
                ..
            }
        ));
    }

    #[test]
    fn distinguishes_parenthesized_expr_unit_tuple_and_empty_tuple() {
        let src = SourceFile::new("tuples.pyzen", "a = (1)\nb = (1,)\nc = ()\nd = (1, 2)\n");
        let out = parse(&src);
        assert!(!out.has_errors());
        assert_eq!(out.program.statements.len(), 4);

        let kinds: Vec<&ExprKind> = out
            .program
            .statements
            .iter()
            .map(|s| match &s.kind {
                StmtKind::Assign { value, .. } => &value.kind,
                _ => panic!("expected Assign"),
            })
            .collect();

        assert!(matches!(kinds[0], ExprKind::Paren(_)));
        assert!(matches!(kinds[1], ExprKind::Tuple(items) if items.len() == 1));
        assert!(matches!(kinds[2], ExprKind::Tuple(items) if items.is_empty()));
        assert!(matches!(kinds[3], ExprKind::Tuple(items) if items.len() == 2));
    }

    #[test]
    fn parses_indexed_list_assignment() {
        let src = SourceFile::new("idx.pyzen", "xs[i + 1] = 42\n");
        let out = parse(&src);
        assert!(!out.has_errors());
        assert!(matches!(
            &out.program.statements[0].kind,
            StmtKind::Assign {
                target: AssignTarget::Index { .. },
                ..
            }
        ));
    }

    #[test]
    fn recovers_across_multiple_independent_syntax_errors() {
        let src = SourceFile::new(
            "recover.pyzen",
            concat!(
                "1 + 2\n",
                "x: int = 1; y: int = 2\n",
                "def f(a):\n",
                "    return a\n",
                "ok: int = 10\n",
            ),
        );
        let out = parse(&src);
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1003_INVALID_SYNTAX)
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1001_UNEXPECTED_TOKEN)
        );
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1005_EXPECTED_TYPE_ANNOTATION)
        );
        // Verified recovery: `f` and final `ok: int = 10` were still parsed into the AST!
        assert!(
            out.program
                .statements
                .iter()
                .any(|s| matches!(&s.kind, StmtKind::VarDecl { name, .. } if name.name == "ok"))
        );
    }

    #[test]
    fn parses_class_fields_methods_attr_assign_and_rejects_inheritance() {
        let src = SourceFile::new(
            "cls.pyzen",
            concat!(
                "class Usuario:\n",
                "    nombre: str\n",
                "    edad: int\n",
                "\n",
                "    def __init__(self, nombre: str, edad: int) -> None:\n",
                "        self.nombre = nombre\n",
                "        self.edad = edad\n",
                "\n",
                "    def obtener_edad(self) -> int:\n",
                "        return self.edad\n",
                "\n",
                "u: modelos.Usuario = Usuario(\"Ana\", 30)\n",
                "u.edad = 31\n",
            ),
        );
        let out = parse(&src);
        assert!(!out.has_errors(), "{:?}", out.diagnostics);
        assert_eq!(out.program.statements.len(), 3);

        let StmtKind::ClassDef {
            name,
            fields,
            methods,
        } = &out.program.statements[0].kind
        else {
            panic!("expected ClassDef");
        };
        assert_eq!(name.name, "Usuario");
        assert_eq!(fields.len(), 2);
        assert_eq!(methods.len(), 2);
        assert!(methods[0].has_self);
        assert_eq!(methods[0].params.len(), 2);

        assert!(matches!(
            &out.program.statements[2].kind,
            StmtKind::Assign {
                target: AssignTarget::Attr { .. },
                ..
            }
        ));

        let inh = SourceFile::new("inh.pyzen", "class Admin(Usuario):\n    nivel: int\n");
        let inh_out = parse(&inh);
        assert!(
            inh_out
                .diagnostics
                .iter()
                .any(|d| d.code() == codes::E1007_UNSUPPORTED_FEATURE)
        );
    }

    #[test]
    fn rejects_excessive_nesting_and_operator_chains_without_panicking() {
        let deep_expr = format!("x = {}1{}\n", "(".repeat(500), ")".repeat(500));
        let out = parse(&SourceFile::new("deep_expr.pyzen", deep_expr));
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1007_UNSUPPORTED_FEATURE)
        );

        let long_chain = format!("x: bool = {}\n", vec!["True"; 5000].join(" and "));
        let out = parse(&SourceFile::new("chain.pyzen", long_chain));
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1007_UNSUPPORTED_FEATURE)
        );

        let mut blocks = String::new();
        for i in 0..500 {
            blocks.push_str(&"    ".repeat(i));
            blocks.push_str("if True:\n");
        }
        blocks.push_str(&"    ".repeat(500));
        blocks.push_str("pass\n");
        let out = parse(&SourceFile::new("blocks.pyzen", blocks));
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1007_UNSUPPORTED_FEATURE)
        );

        let deep_type = format!("x: {}int{}\n", "list[".repeat(500), "]".repeat(500));
        let out = parse(&SourceFile::new("deep_type.pyzen", deep_type));
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E1007_UNSUPPORTED_FEATURE)
        );
    }
}
