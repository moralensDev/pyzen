//! Static type checker and semantic analyzer for Pyzen 0.1.
//!
//! Consolidates the type representation ([`Type`]), function signatures
//! ([`FuncSig`]), scope resolution, safe global variable reads, local type
//! explicit type annotations, definite-assignment analysis, and return-path verification.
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
mod modules;
mod types;

use pyzen_ast::Program;
use pyzen_diagnostics::Diagnostic;
use pyzen_parser::parse;
use pyzen_source::SourceFile;

pub use modules::{
    CheckedModule, FileSystemResolver, InMemoryResolver, LocalDependencyRoot, ModuleDiagnostic,
    ModuleGraphOutput, ModuleResolveError, ModuleResolver, check_module_graph,
};
pub use types::{
    Builtin, ClassFieldInfo, ClassId, ClassInfo, FuncSig, QualifiedSymbol, ResolvedConstruction,
    ResolvedFieldAccess, ResolvedMethodCall, SemanticModel, Type, VarSymbol,
};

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
    fn requires_explicit_annotations_and_preserves_fixed_types() {
        let out =
            assert_ok("x: int = 42\ny: list[int] = [1, 2]\nz: tuple[bool, str] = (True, \"ok\")\n");
        assert_eq!(out.model.module_vars["x"].ty, Type::Int);
        assert_eq!(
            out.model.module_vars["y"].ty,
            Type::List(Box::new(Type::Int))
        );
        assert_eq!(
            out.model.module_vars["z"].ty,
            Type::Tuple(vec![Type::Bool, Type::Str])
        );

        // Reassignment keeps the declared type.
        assert_ok("x: int = 1\nx = x + 1\n");

        // New variables require an explicit annotation.
        assert_err_code("x = 42\n", codes::E0320_MISSING_TYPE_ANNOTATION);
        // And the declared type cannot change.
        assert_err_code(
            "x: int = 1\nx = \"no\"\n",
            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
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

    #[test]
    fn validates_phase_11_stdlib_signatures_and_rejects_mismatches() {
        assert_ok(concat!(
            "eprint(\"aviso\")\n",
            "n: int = parse_int(str_trim(\"  42 \"))\n",
            "f: float = parse_float(\"3.5\")\n",
            "c: int = ord(chr(65))\n",
            "partes: list[str] = str_split(str_lower(str_upper(\"A,B\")), \",\")\n",
            "unido: str = str_join(partes, \"-\")\n",
            "sub: str = str_slice(str_replace(unido, \"-\", \":\"), 0, 1)\n",
            "ok: bool = str_starts_with(sub, \"a\") and str_ends_with(sub, \"a\") and str_contains(sub, \"a\")\n",
            "pos: int = str_find(unido, \"b\")\n",
            "xs: list[int] = tuple_to_list((1, 2, 3))\n",
            "list_push(xs, 4)\n",
            "ultimo: int = list_pop(xs)\n",
            "ys: list[int] = list_slice(list_concat(xs, []), 0, 2)\n",
            "total_i: int = sum(ys) + abs(-5) + min(1, 2) + max(3, 4) + pow_int(2, 8) + clamp_int(ultimo, 0, 10)\n",
            "total_f: float = sum([1.5, 2.5]) + abs(-1.5) + min(1.0, 2.0) + max(1.0, 2.0) + pow_float(2.0, 3.0) + sqrt(9.0) + clamp_float(f, 0.0, 5.0)\n",
            "redondeo: int = floor(total_f) + ceil(total_f) + round(total_f) + n + c + pos + total_i\n",
            "assert_true(ok and redondeo > 0, \"invariante\")\n",
            "if file_exists(\"demo.txt\"):\n",
            "    txt: str = read_file(\"demo.txt\")\n",
            "    write_file(\"out.txt\", txt)\n",
            "    append_file(\"out.txt\", \"\\n\")\n",
            "else:\n",
            "    panic(\"faltante\")\n",
        ));

        assert_err_code(
            "x: int = min(1, 2.0)\n",
            codes::E0302_TYPE_MISMATCH_ARGUMENT,
        );
        assert_err_code(
            "x: int = sum([\"a\", \"b\"])\n",
            codes::E0302_TYPE_MISMATCH_ARGUMENT,
        );
        assert_err_code(
            "xs: list[int] = [1]\nlist_push(xs, \"no\")\n",
            codes::E0302_TYPE_MISMATCH_ARGUMENT,
        );
        assert_err_code(
            "ys: list[int] = tuple_to_list((1, \"dos\"))\n",
            codes::E0313_TUPLE_MISMATCH,
        );
        assert_err_code(
            "assert_true(1, \"no bool\")\n",
            codes::E0302_TYPE_MISMATCH_ARGUMENT,
        );
        assert_err_code("x: int = parse_int()\n", codes::E0309_WRONG_ARITY);
    }

    #[test]
    fn resolves_class_fields_methods_and_constructions() {
        let out = assert_ok(concat!(
            "class Usuario:\n",
            "    nombre: str\n",
            "    edad: int\n",
            "    def __init__(self, nombre: str, edad: int) -> None:\n",
            "        self.nombre = nombre\n",
            "        self.edad = edad\n",
            "    def obtener(self) -> int:\n",
            "        return self.edad\n",
            "u: Usuario = Usuario(\"Ana\", 30)\n",
            "u.edad = u.obtener() + 1\n",
            "print(u.edad)\n",
        ));
        let user = &out.model.classes["Usuario"];
        assert_eq!(user.fields.len(), 2);
        assert_eq!(user.fields[1].ty, Type::Int);
        assert!(user.has_init);
        assert_eq!(user.init_params.len(), 2);
        assert_eq!(user.methods["obtener"].return_type, Type::Int);
        assert_eq!(out.model.module_vars["u"].ty, Type::Class(user.id.clone()));
        assert!(out.model.method_locals.contains_key("Usuario.__init__"));
        assert_eq!(out.model.resolved_constructions.len(), 1);
        assert_eq!(out.model.resolved_field_gets.len(), 2);
        assert_eq!(out.model.resolved_field_sets.len(), 3);
        assert_eq!(out.model.resolved_method_calls.len(), 1);
    }

    #[test]
    fn supports_mutually_recursive_class_types() {
        assert_ok(concat!(
            "class A:\n",
            "    b: B\n",
            "    def __init__(self, b: B) -> None:\n",
            "        self.b = b\n",
            "class B:\n",
            "    a: A\n",
            "    def __init__(self, a: A) -> None:\n",
            "        self.a = a\n",
        ));
    }

    #[test]
    fn rejects_invalid_class_programs() {
        assert_err_code(
            "class A:\n    x: int\n    def __init__(self) -> None:\n        pass\n",
            codes::E2013_UNINITIALIZED_FIELD,
        );
        assert_err_code(
            "class A:\n    def f() -> int:\n        return 1\n",
            codes::E0319_INVALID_SELF,
        );
        assert_err_code(
            concat!(
                "class A:\n",
                "    x: int\n",
                "    def __init__(self) -> None:\n",
                "        self.x = 1\n",
                "a: A = A()\n",
                "print(a.z)\n",
            ),
            codes::E0318_UNKNOWN_MEMBER,
        );
        assert_err_code(
            concat!(
                "class A:\n",
                "    x: int\n",
                "    def __init__(self, x: int) -> None:\n",
                "        self.x = x\n",
                "a: A = A(\"no\")\n",
            ),
            codes::E0302_TYPE_MISMATCH_ARGUMENT,
        );
        assert_err_code(
            concat!(
                "class A:\n",
                "    _x: int\n",
                "    def __init__(self) -> None:\n",
                "        self._x = 1\n",
                "a: A = A()\n",
                "print(a._x)\n",
            ),
            codes::E2011_PRIVATE_SYMBOL,
        );
    }

    #[test]
    fn resolves_multimodule_graph_and_catches_cycles_private_symbols_and_duplicates() {
        use super::{InMemoryResolver, check_module_graph};

        // 1. Valid multi-module diamond (`main -> a, b` and `a, b -> core`) with same-named functions in `a` and `b`!
        let mut resolver = InMemoryResolver::new();
        resolver.insert(
            "core.constantes",
            "src/core/constantes.pyzen",
            "FACTOR: int = 10\n_SECRETO: int = 99\ndef _interno(x: int) -> int:\n    return x\n",
        );
        resolver.insert(
            "mod_a",
            "src/mod_a.pyzen",
            "import core.constantes as c\ndef calcular(x: int) -> int:\n    return x * c.FACTOR\n",
        );
        resolver.insert(
            "mod_b",
            "src/mod_b.pyzen",
            "from core.constantes import FACTOR\ndef calcular(x: int) -> int:\n    return x + FACTOR\n",
        );

        let entry = SourceFile::new(
            "src/main.pyzen",
            concat!(
                "import mod_a\n",
                "import mod_b as b\n",
                "from core.constantes import FACTOR as F\n",
                "res: int = mod_a.calcular(3) + b.calcular(4) + F\n",
                "print(res)\n",
            ),
        );
        let graph = check_module_graph(entry, Some("main"), &mut resolver);
        assert!(!graph.has_errors(), "{:?}", graph.diagnostics);
        assert_eq!(graph.modules.len(), 4);
        assert_eq!(graph.modules[0].id, "core.constantes");
        assert!(graph.modules[3].is_entry);

        // 2. Circular import (`main -> x -> y -> x`) reports E2010 attributed to `src/y.pyzen`!
        let mut cyc_res = InMemoryResolver::new();
        cyc_res.insert("x", "src/x.pyzen", "import y\n");
        cyc_res.insert("y", "src/y.pyzen", "import x\n");
        let cyc_out = check_module_graph(
            SourceFile::new("src/main.pyzen", "import x\n"),
            Some("main"),
            &mut cyc_res,
        );
        assert!(cyc_out.diagnostics.iter().any(|md| {
            md.diagnostic.code() == codes::E2010_CIRCULAR_IMPORT
                && md.source.name() == "src/y.pyzen"
        }));

        // 3. Private `_` symbol access (`E2011`) and duplicate import name (`E2002`).
        let bad_entry = SourceFile::new(
            "src/main.pyzen",
            concat!(
                "import core.constantes as c\n",
                "from core.constantes import _SECRETO\n",
                "from mod_a import calcular\n",
                "from mod_b import calcular\n",
                "x: int = c._interno(1)\n",
            ),
        );
        let bad_out = check_module_graph(bad_entry, Some("main"), &mut resolver);
        let bad_codes: Vec<_> = bad_out
            .diagnostics
            .iter()
            .map(|md| md.diagnostic.code())
            .collect();
        assert_eq!(
            bad_codes
                .iter()
                .filter(|&&c| c == codes::E2011_PRIVATE_SYMBOL)
                .count(),
            2
        );
        assert!(bad_codes.contains(&codes::E2002_DUPLICATE_DEFINITION));
    }
}
