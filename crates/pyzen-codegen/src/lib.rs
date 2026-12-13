//! Cranelift native machine-code backend for Pyzen (Phase 7).
//!
//! Translates verified [`pyzen_ir::IrModule`]s into native relocatable object
//! files (`.o` — ELF on Linux `x86-64`, COFF on Windows, Mach-O on macOS).
//!
//! Following the Phase 7 strategy, this crate generates complete, checked
//! native machine code for primitive types (`int`, `float`, `bool`, `None`),
//! functions, recursion, globals, comparisons, and control flow, while
//! validating incoming IR with [`pyzen_ir::verify_module`] and rejecting
//! non-primitive arena types cleanly with `E5001` until Phase 8 (`pyzen-runtime`).
//!
//! # Example
//!
//! ```
//! use pyzen_codegen::compile_source_to_object;
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new(
//!     "fact.pyzen",
//!     "def factorial(n: int) -> int:\n    if n <= 1:\n        return 1\n    return n * factorial(n - 1)\nprint(factorial(5))\n",
//! );
//! let obj_bytes = compile_source_to_object(&source).expect("compiles to native object");
//! assert!(obj_bytes.len() > 64);
//! ```

#![forbid(unsafe_code)]

mod abi;
mod translate;

use std::fs;
use std::path::Path;

use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{IrModule, lower_source, verify_module};
use pyzen_source::SourceFile;
use target_lexicon::Triple;

pub use abi::{
    MODULE_INIT_SYMBOL, RuntimeSymbol, check_backend_restrictions, clif_type, mangle_global_slot,
    mangle_user_function,
};

/// Compiles `source` through the entire frontend, IR verifier, and Cranelift
/// backend into native object file bytes for the host architecture.
///
/// # Errors
///
/// Returns structured diagnostics if lexing, parsing, type-checking, IR
/// verification, backend restriction checks (`E5001`), or Cranelift code
/// emission (`E5002`) fails.
pub fn compile_source_to_object(source: &SourceFile) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let ir_module = lower_source(source)?;
    compile_ir_to_object(&ir_module, Some(source), source.name())
}

/// Compiles `source` and writes the resulting native `.o` object file to `output_path`.
///
/// # Errors
///
/// Returns diagnostics on compilation failure or `E7003` if writing `output_path` fails.
pub fn write_source_object_file(
    source: &SourceFile,
    output_path: &Path,
) -> Result<(), Vec<Diagnostic>> {
    let bytes = compile_source_to_object(source)?;
    fs::write(output_path, bytes).map_err(|err| {
        vec![Diagnostic::error(
            codes::E7003_FILE_IO_ERROR,
            format!(
                "no se pudo escribir el archivo objeto `{}`: {err}",
                output_path.display()
            ),
        )]
    })
}

/// Compiles an [`IrModule`] into native object file bytes for the host architecture.
///
/// Always runs [`pyzen_ir::verify_module`] and [`check_backend_restrictions`]
/// before invoking Cranelift so invalid IR is never accepted by the backend.
///
/// # Errors
///
/// Returns diagnostics on IR verification (`E4001`–`E4003`), unsupported Phase 7
/// types (`E5001`), or Cranelift compilation failure (`E5002`).
pub fn compile_ir_to_object(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    verify_module(ir_module)?;
    check_backend_restrictions(ir_module)?;
    let isa = translate::build_host_isa().map_err(|d| vec![d])?;
    translate::emit_object(ir_module, source, module_name, isa)
}

/// Compiles an [`IrModule`] into native object file bytes for an explicit target [`Triple`].
///
/// # Errors
///
/// Returns diagnostics on IR verification, unsupported types, or target ISA setup errors.
pub fn compile_ir_for_target(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
    target: Triple,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    verify_module(ir_module)?;
    check_backend_restrictions(ir_module)?;
    let isa = translate::build_target_isa(target).map_err(|d| vec![d])?;
    translate::emit_object(ir_module, source, module_name, isa)
}

#[cfg(test)]
mod tests {
    use object::{Object, ObjectSymbol};
    use pyzen_diagnostics::codes;
    use pyzen_ir::{
        BasicBlock, BlockId, ConstValue, FuncId, Inst, InstKind, IrFunction, IrModule, IrType,
        TempId, Terminator,
    };
    use pyzen_source::{SourceFile, Span};

    use super::{
        MODULE_INIT_SYMBOL, RuntimeSymbol, compile_ir_to_object, compile_source_to_object,
        mangle_user_function,
    };

    #[test]
    fn emits_valid_elf_object_with_expected_exported_and_imported_symbols() {
        let src = SourceFile::new(
            "math.pyzen",
            concat!(
                "FACTOR: int = 10\n",
                "def calcular(a: int, b: int) -> int:\n",
                "    return (a + b) * FACTOR\n",
                "print(calcular(2, 3))\n",
            ),
        );
        let bytes = compile_source_to_object(&src).expect("should compile to object");
        let parsed = object::File::parse(&*bytes).expect("valid native object file");

        let sym_names: Vec<String> = parsed
            .symbols()
            .filter_map(|s| s.name().ok().map(str::to_owned))
            .collect();

        assert!(sym_names.iter().any(|n| n.contains(MODULE_INIT_SYMBOL)));
        assert!(
            sym_names
                .iter()
                .any(|n| n.contains(&mangle_user_function("calcular")))
        );
        assert!(
            sym_names
                .iter()
                .any(|n| n.contains(RuntimeSymbol::PrintInt.symbol_name()))
        );
    }

    #[test]
    fn backend_refuses_unverified_invalid_ir() {
        // Malformed IR: returns an `int` from a `unit` entry function.
        let bad_module = IrModule {
            globals: Vec::new(),
            functions: vec![IrFunction {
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
                            value: ConstValue::Int(1),
                        },
                        span: Span::empty(0),
                    }],
                    terminator: Terminator::Return(TempId(0)),
                    terminator_span: Span::empty(0),
                }],
                entry: BlockId(0),
                span: Span::empty(0),
            }],
            entry_func: FuncId(0),
        };

        let errs =
            compile_ir_to_object(&bad_module, None, "bad.o").expect_err("must reject invalid IR");
        assert!(
            errs.iter()
                .any(|d| d.code() == codes::E4002_IR_VERIFICATION_FAILED)
        );
    }

    #[test]
    fn backend_reports_e5001_for_arena_types_deferred_to_phase_8() {
        for deferred_src in [
            "s: str = \"hola\"\nprint(s)\n",
            "xs: list[int] = [1, 2]\n",
            "t: tuple[int, int] = (1, 2)\n",
            "for i in range(3):\n    print(i)\n",
        ] {
            let src = SourceFile::new("deferred.pyzen", deferred_src);
            let errs = compile_source_to_object(&src)
                .expect_err("Phase 7 must reject arena types cleanly");
            assert!(
                errs.iter()
                    .any(|d| d.code() == codes::E5001_UNSUPPORTED_TYPE),
                "expected E5001 for:\n{deferred_src}\ngot: {errs:?}"
            );
        }
    }
}
