//! Static type checker and semantic analyzer for Pyzen 0.1.
//!
//! Consolidates the type representation ([`Type`]), function signatures
//! ([`FuncSig`]), scope resolution, safe global variable reads, local type
//! inference, definite-assignment analysis, and return-path verification.
//!
//! # Example
//!
//! ```
//! use pyzen_sema::{Type, check};
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new(
//!     "main.pyzen",
//!     "FACTOR: int = 3\ndef triplicar(n: int) -> int:\n    return n * FACTOR\nprint(triplicar(4))\n",
//! );
//! let result = check(&source);
//! assert!(!result.has_errors());
//! assert_eq!(result.model.module_vars["FACTOR"].ty, Type::Int);
//! ```

#![forbid(unsafe_code)]

mod checker;
mod types;

use pyzen_ast::Program;
use pyzen_diagnostics::Diagnostic;
use pyzen_parser::parse;
use pyzen_source::SourceFile;

pub use types::{Builtin, FuncSig, SemanticModel, Type, VarSymbol};

/// Full frontend output produced by lexing, parsing, and type-checking a [`SourceFile`].
#[derive(Clone, Debug)]
pub struct CheckOutput {
    /// Parsed AST program.
    pub program: Program,
    /// Resolved symbol tables and function signatures.
    pub model: SemanticModel,
    /// Accumulated lexical, syntactic, and semantic diagnostics.
    pub diagnostics: Vec<Diagnostic>,
}

impl CheckOutput {
    /// Returns `true` if any error diagnostic was emitted in any frontend phase.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Runs the complete frontend pipeline (lexer + parser + semantic/type analysis) on `source`.
#[must_use]
pub fn check(source: &SourceFile) -> CheckOutput {
    let parsed = parse(source);
    let (model, diagnostics) = check_program(&parsed.program, parsed.diagnostics);
    CheckOutput {
        program: parsed.program,
        model,
        diagnostics,
    }
}

/// Type-checks an already-parsed [`Program`], appending semantic diagnostics to `initial_diagnostics`.
#[must_use]
pub fn check_program(
    program: &Program,
    initial_diagnostics: Vec<Diagnostic>,
) -> (SemanticModel, Vec<Diagnostic>) {
    checker::Checker::new(initial_diagnostics).check_program(program)
}

#[cfg(test)]
mod tests {
    use pyzen_diagnostics::codes;
    use pyzen_source::SourceFile;

    use super::{Type, check};

    fn assert_ok(code: &str) -> super::CheckOutput {
        let src = SourceFile::new("test.pyzen", code);
        let out = check(&src);
        assert!(
            !out.has_errors(),
            "expected valid program, got diagnostics: {:?}",
            out.diagnostics
        );
        out
    }

    fn assert_err_code(code: &str, expected: pyzen_diagnostics::DiagnosticCode) {
        let src = SourceFile::new("test.pyzen", code);
        let out = check(&src);
        assert!(
            out.diagnostics.iter().any(|d| d.code() == expected),
            "expected `{expected}` for:\n{code}\ngot: {:?}",
            out.diagnostics
        );
    }

    #[test]
    fn infers_local_and_module_types_and_preserves_fixed_types() {
        let out = assert_ok("x = 42\ny = [1, 2]\nz = (True, \"ok\")\n");
        assert_eq!(out.model.module_vars["x"].ty, Type::Int);
        assert_eq!(
            out.model.module_vars["y"].ty,
            Type::List(Box::new(Type::Int))
        );
        assert_eq!(
            out.model.module_vars["z"].ty,
            Type::Tuple(vec![Type::Bool, Type::Str])
        );
    }

    #[test]
    fn allows_global_reads_after_assignment_and_local_shadowing() {
        // Function defined BEFORE global assignment, called AFTER global assignment.
        assert_ok(concat!(
            "def leer() -> int:\n",
            "    return BASE + 1\n",
            "BASE: int = 41\n",
            "print(leer())\n",
        ));

        // Local assignment inside function shadows global for the entire function body:
        // reading before local assignment must report E2003 (Python UnboundLocal rule).
        assert_err_code(
            concat!(
                "BASE: int = 10\n",
                "def sombra() -> int:\n",
                "    y: int = BASE\n",
                "    BASE = 20\n",
                "    return y\n",
            ),
            codes::E2003_UNBOUND_VARIABLE,
        );
    }

    #[test]
    fn catches_transitive_unbound_global_reads_on_top_level_calls() {
        assert_err_code(
            concat!(
                "def interna() -> int:\n",
                "    return SECRETO\n",
                "def externa() -> int:\n",
                "    return interna()\n",
                "print(externa())\n",
                "SECRETO: int = 7\n",
            ),
            codes::E2003_UNBOUND_VARIABLE,
        );
    }

    #[test]
    fn supports_range_with_one_two_or_three_int_arguments() {
        assert_ok(concat!(
            "for a in range(5):\n    print(a)\n",
            "for b in range(1, 5):\n    print(b)\n",
            "for c in range(10, 0, -2):\n    print(c)\n",
        ));
        assert_err_code("r = range()\n", codes::E0309_WRONG_ARITY);
        assert_err_code("r = range(1, 2, 3, 4)\n", codes::E0309_WRONG_ARITY);
        assert_err_code("r = range(1, 2.0)\n", codes::E0302_TYPE_MISMATCH_ARGUMENT);
    }

    #[test]
    fn validates_mutable_list_index_assignments_and_rejects_immutable_targets() {
        assert_ok(concat!(
            "matriz: list[list[int]] = [[1, 2], [3, 4]]\n",
            "matriz[0] = []\n",
            "xs: list[int] = [10, 20]\n",
            "xs[1] = 99\n",
        ));
        assert_err_code(
            "xs: list[int] = [1]\nxs[\"0\"] = 2\n",
            codes::E0314_INVALID_INDEX,
        );
        assert_err_code(
            "s: str = \"abc\"\ns[0] = \"z\"\n",
            codes::E0304_INVALID_OPERATION,
        );
        assert_err_code("n: None = None\nn[0] = 1\n", codes::E0311_INVALID_NONE_USE);
    }

    #[test]
    fn emits_unreachable_code_warning_without_failing_valid_program() {
        let src = SourceFile::new(
            "warn.pyzen",
            "def f() -> int:\n    return 1\n    print(2)\n",
        );
        let out = check(&src);
        assert!(!out.has_errors());
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::W2001_UNREACHABLE_CODE)
        );
    }

    #[test]
    fn rejects_non_iterable_and_empty_tuple_in_for_loop() {
        assert_err_code("for x in 123:\n    print(x)\n", codes::E0316_NOT_ITERABLE);
        assert_err_code(
            "t: tuple[] = ()\nfor x in t:\n    pass\n",
            codes::E0313_TUPLE_MISMATCH,
        );
    }

    #[test]
    fn rejects_using_function_as_first_class_value() {
        assert_err_code(
            "def f() -> int:\n    return 1\nx = f\n",
            codes::E2008_INVALID_SCOPE,
        );
    }
}
