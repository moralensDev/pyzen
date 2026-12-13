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
pub use verify::verify_module;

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

#[cfg(test)]
mod tests {
    use pyzen_diagnostics::codes;
    use pyzen_source::{SourceFile, Span};

    use super::{
        BasicBlock, BlockId, ConstValue, FuncId, Inst, InstKind, IrBinOp, IrFunction, IrModule,
        IrType, TempId, Terminator, format_module, lower_source, verify_module,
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
}
