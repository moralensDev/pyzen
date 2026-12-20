//! Typed control-flow intermediate representation (IR) for Pyzen 0.1.
//!
//! Decouples the syntactic/semantic frontend from optimization and Cranelift
//! code generation. Every [`IrModule`] produced by [`lower_source`] is
//! automatically validated by [`verify_module`] before returning.
//!
//! # Example
//!
//! ```
//! use pyzen_ir::{format_module, lower_source};
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new(
//!     "main.pyzen",
//!     "def doble(x: int) -> int:\n    return x * 2\nprint(doble(5))\n",
//! );
//! let module = lower_source(&source).expect("valid program lowers to verified IR");
//! let text = format_module(&module);
//! assert!(text.contains("func fn1 @doble"));
//! assert!(text.contains("mul.int"));
//! ```

#![forbid(unsafe_code)]

mod display;
mod ir;
mod lower;
mod opt;
mod verify;

use pyzen_ast::Program;
use pyzen_diagnostics::Diagnostic;
use pyzen_sema::{SemanticModel, check};
use pyzen_source::SourceFile;

pub use display::format_module;
pub use ir::{
    BasicBlock, BlockId, ConstValue, FuncId, GlobalId, GlobalSlot, Inst, InstKind, IrBinOp,
    IrBuiltin, IrCmpDomain, IrCmpOp, IrFunction, IrModule, IrType, IrUnaryOp, LocalId, LocalSlot,
    TempId, Terminator,
};
pub use opt::{OptLevel, OptStats, optimize_module};
pub use pyzen_sema::CheckedModule;
pub use verify::verify_module;

/// Runs the full frontend (`pyzen-sema`) on `source`, lowers it to an [`IrModule`],
/// applies `opt_level` optimizations, and validates the result with [`verify_module`].
///
/// # Errors
///
/// Returns accumulated [`Diagnostic`]s if lexing, parsing, type-checking, IR
/// verification, or post-optimization verification fails.
pub fn lower_and_optimize_source(
    source: &SourceFile,
    opt_level: OptLevel,
) -> Result<IrModule, Vec<Diagnostic>> {
    let mut module = lower_source(source)?;
    optimize_module(&mut module, opt_level)?;
    Ok(module)
}

/// Runs the full frontend (`pyzen-sema`) on `source`, lowers it to an [`IrModule`],
/// and validates the result with [`verify_module`].
///
/// # Errors
///
/// Returns accumulated [`Diagnostic`]s if lexing, parsing, type-checking, or IR
/// verification fails.
pub fn lower_source(source: &SourceFile) -> Result<IrModule, Vec<Diagnostic>> {
    let checked = check(source);
    if checked.has_errors() {
        return Err(checked.diagnostics);
    }
    lower_checked(&checked.program, &checked.model)
}

/// Lowers an already type-checked [`Program`] and [`SemanticModel`] to a verified [`IrModule`].
///
/// # Errors
///
/// Returns IR diagnostics (`E4001`, `E4002`, `E4003`) if lowering or verification fails.
pub fn lower_checked(
    program: &Program,
    model: &SemanticModel,
) -> Result<IrModule, Vec<Diagnostic>> {
    let module = lower::lower_program(program, model)?;
    verify_module(&module)?;
    Ok(module)
}

/// Lowers a topologically ordered slice of [`CheckedModule`]s into a single linked,
/// verified [`IrModule`], applies `opt_level` optimizations, and returns the
/// composite runtime [`SourceFile`] for span-accurate runtime diagnostics across modules.
///
/// # Errors
///
/// Returns IR diagnostics (`E4001`–`E4003`) if lowering, optimization, or verification fails.
pub fn lower_and_optimize_checked_modules(
    modules: &[CheckedModule],
    opt_level: OptLevel,
) -> Result<(IrModule, SourceFile), Vec<Diagnostic>> {
    let (mut ir_module, bundle_source) = lower::lower_checked_modules(modules)?;
    optimize_module(&mut ir_module, opt_level)?;
    Ok((ir_module, bundle_source))
}

#[cfg(test)]
mod tests {
    use pyzen_diagnostics::codes;
    use pyzen_source::{SourceFile, Span};

    use super::{
        BasicBlock, BlockId, ConstValue, FuncId, Inst, InstKind, IrBinOp, IrFunction, IrModule,
        IrType, OptLevel, TempId, Terminator, format_module, lower_source, optimize_module,
        verify_module,
    };

    #[test]
    fn lowers_and_formats_functions_globals_and_control_flow() {
        let src = SourceFile::new(
            "demo.pyzen",
            concat!(
                "FACTOR: int = 3\n",
                "def calcular(n: int) -> int:\n",
                "    if n > 0 and True:\n",
                "        return n * FACTOR\n",
                "    return 0\n",
                "print(calcular(4))\n",
            ),
        );
        let module = lower_source(&src).expect("should lower cleanly");
        let dump = format_module(&module);
        assert!(dump.contains("global @g0 (FACTOR): int"));
        assert!(dump.contains("func fn0 @$module_init() -> unit"));
        assert!(dump.contains("func fn1 @calcular($l0(n): int) -> int"));
        assert!(dump.contains("load_global @g0"));
        assert!(dump.contains("call_builtin @print.int"));
    }

    #[test]
    fn verifier_rejects_temp_used_across_basic_blocks_or_before_def() {
        let bad_func = IrFunction {
            id: FuncId(0),
            name: "$module_init".to_owned(),
            params: Vec::new(),
            locals: Vec::new(),
            temps: vec![IrType::Int, IrType::Unit],
            return_type: IrType::Unit,
            blocks: vec![
                BasicBlock {
                    id: BlockId(0),
                    instructions: vec![Inst {
                        kind: InstKind::Const {
                            dst: TempId(0),
                            value: ConstValue::Int(1),
                        },
                        span: Span::empty(0),
                    }],
                    terminator: Terminator::Jump(BlockId(1)),
                    terminator_span: Span::empty(0),
                },
                BasicBlock {
                    id: BlockId(1),
                    instructions: vec![
                        // Uses %0 defined in bb0 (disallowed block-local invariant!)
                        Inst {
                            kind: InstKind::Binary {
                                dst: TempId(0), // Also duplicate definition!
                                op: IrBinOp::AddInt,
                                lhs: TempId(0),
                                rhs: TempId(0),
                            },
                            span: Span::empty(0),
                        },
                        Inst {
                            kind: InstKind::Const {
                                dst: TempId(1),
                                value: ConstValue::Unit,
                            },
                            span: Span::empty(0),
                        },
                    ],
                    terminator: Terminator::Return(TempId(1)),
                    terminator_span: Span::empty(0),
                },
            ],
            entry: BlockId(0),
            span: Span::empty(0),
        };

        let module = IrModule {
            globals: Vec::new(),
            functions: vec![bad_func],
            entry_func: FuncId(0),
        };

        let errs = verify_module(&module).expect_err("verifier must reject invalid IR");
        assert!(errs.iter().any(|d| d.code() == codes::E4001_INVALID_IR));
        assert!(
            errs.iter()
                .any(|d| d.code() == codes::E4002_IR_VERIFICATION_FAILED)
        );
    }

    #[test]
    fn verifier_rejects_out_of_range_jump_and_type_mismatch() {
        let bad_func = IrFunction {
            id: FuncId(0),
            name: "$module_init".to_owned(),
            params: Vec::new(),
            locals: Vec::new(),
            temps: vec![IrType::Int],
            return_type: IrType::Unit,
            blocks: vec![BasicBlock {
                id: BlockId(0),
                instructions: vec![Inst {
                    kind: InstKind::Const {
                        dst: TempId(0),
                        value: ConstValue::Int(42),
                    },
                    span: Span::empty(0),
                }],
                // Branch condition is Int instead of Bool, and jumps to non-existent bb99!
                terminator: Terminator::Branch {
                    cond: TempId(0),
                    then_block: BlockId(99),
                    else_block: BlockId(0),
                },
                terminator_span: Span::empty(0),
            }],
            entry: BlockId(0),
            span: Span::empty(0),
        };

        let module = IrModule {
            globals: Vec::new(),
            functions: vec![bad_func],
            entry_func: FuncId(0),
        };

        let errs = verify_module(&module).expect_err("verifier must reject malformed block");
        assert!(
            errs.iter()
                .any(|d| d.code() == codes::E4002_IR_VERIFICATION_FAILED)
        );
        assert!(
            errs.iter()
                .any(|d| d.code() == codes::E4003_MALFORMED_BLOCK)
        );
    }

    #[test]
    fn optimizer_folds_constants_and_eliminates_unreachable_branches() {
        let src = SourceFile::new(
            "fold.pyzen",
            concat!(
                "BASE: int = 10\n",
                "def constante() -> int:\n",
                "    x: int = 3 * 4 + 2\n",
                "    if x == 14 and not (not True):\n",
                "        return len(\"niño\") + (-7 // 2) + (-7 % 2)\n",
                "    else:\n",
                "        return 999\n",
                "print(BASE + 5)\n",
                "print(\"Hola, \" + \"Pyzen\")\n",
            ),
        );
        let mut module = lower_source(&src).expect("lower cleanly");
        let stats = optimize_module(&mut module, OptLevel::Speed).expect("optimize cleanly");
        assert!(stats.constants_folded >= 5);
        assert!(stats.branches_simplified >= 1);
        assert!(stats.unreachable_blocks_removed >= 1);

        let dump = format_module(&module);
        // Unreachable `else: return 999` branch must be completely eliminated,
        // and `len("niño") + (-7 // 2) + (-7 % 2)` == `4 + (-4) + 1 == 1` folded!
        assert!(!dump.contains("999"), "dead branch remained in IR:\n{dump}");
        assert!(
            dump.contains("const.int 15"),
            "module global constant propagation + folding missed `10 + 5`:\n{dump}"
        );
        assert!(
            dump.contains("const.str \"Hola, Pyzen\""),
            "string constant concatenation missed:\n{dump}"
        );
    }

    #[test]
    fn optimizer_performs_algebraic_simplification_and_local_cse() {
        let src = SourceFile::new(
            "cse_alg.pyzen",
            concat!(
                "def calc(a: int, b: int, s: str, f: float) -> int:\n",
                "    u: int = (a + 0) * 1\n",
                "    v: int = (u + b) + (b + a)\n",
                "    z: int = (a - a) + (b * 0) + (a % 1)\n",
                "    t: str = (s + \"\") + (\"\" + s)\n",
                "    same_int: bool = a == a\n",
                "    same_float: bool = f == f\n",
                "    if same_int and same_float and len(t) >= 0:\n",
                "        return v + z\n",
                "    return 0\n",
            ),
        );
        let mut module = lower_source(&src).expect("lower cleanly");
        let stats = optimize_module(&mut module, OptLevel::Speed).expect("optimize cleanly");
        assert!(stats.expressions_simplified >= 6);

        let dump = format_module(&module);
        // `(u + b)` and `(b + a)` become the same commutative `add.int` via store-to-load
        // forwarding + copy aliasing + CSE in `bb0` (2 `add.int`s: `t1 = a + b`, `v = t1 + t1`),
        // plus `return v + z` in `bb_ret` (since `z` is loaded across blocks).
        let add_count = dump.matches("add.int").count();
        assert_eq!(
            add_count, 3,
            "expected local CSE + `+ 0` elimination to leave 3 `add.int` ops:\n{dump}"
        );
        // IEEE-754: `f == f` MUST NOT be folded to `true` because `NaN != NaN`!
        assert!(
            dump.contains("cmp.eq.float"),
            "`f == f` on float must not be folded away (NaN semantics):\n{dump}"
        );
        // `a == a` on `int` MUST fold to `true`.
        assert!(
            !dump.contains("cmp.eq.int"),
            "`a == a` on int should simplify to `true`:\n{dump}"
        );
    }

    #[test]
    fn optimizer_never_folds_or_deletes_traps_or_side_effects() {
        let src = SourceFile::new(
            "traps.pyzen",
            concat!(
                "def efecto() -> int:\n",
                "    print(\"side-effect\")\n",
                "    return 7\n",
                "def peligro_div() -> int:\n",
                "    muerto: int = 10 // 0\n",
                "    return 1\n",
                "def peligro_ovf() -> int:\n",
                "    muerto: int = 9223372036854775807 + 1\n",
                "    return 1\n",
                "def peligro_f2i() -> int:\n",
                "    muerto: int = int(1e30)\n",
                "    return 1\n",
                "def peligro_idx(xs: list[int]) -> int:\n",
                "    muerto: int = xs[99]\n",
                "    return 1\n",
                "ignorado: int = efecto()\n",
            ),
        );
        let mut module = lower_source(&src).expect("lower cleanly");
        optimize_module(&mut module, OptLevel::Speed).expect("optimize cleanly");
        let dump = format_module(&module);

        assert!(
            dump.contains("floordiv.int"),
            "trapping `10 // 0` must not be folded or DCE'd:\n{dump}"
        );
        assert!(
            dump.contains("add.int"),
            "overflowing `i64::MAX + 1` must not be folded or DCE'd:\n{dump}"
        );
        assert!(
            dump.contains("call_builtin @int_from_float"),
            "out-of-range `int(1e30)` must not be folded or DCE'd:\n{dump}"
        );
        assert!(
            dump.contains("list_get"),
            "bounds-checked `xs[99]` must not be DCE'd:\n{dump}"
        );
        assert!(
            dump.contains("call fn1"),
            "unused user function call `efecto()` must not be DCE'd:\n{dump}"
        );
    }
}
