//! Cranelift native machine-code backend and executable linker for Pyzen (Phases 7–9).
//!
//! Translates verified [`pyzen_ir::IrModule`]s into native relocatable object
//! files (`.o` — ELF on Linux `x86-64`, COFF on Windows, Mach-O on macOS) and
//! links them with `pyzen-runtime` (`libpyzen_runtime.a`) to produce standalone
//! native executables that run without any Python installation.
//!
//! # Example
//!
//! ```
//! use pyzen_codegen::compile_source_to_object;
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new("hello.pyzen", "print(\"Hola, Pyzen\")\n");
//! let obj_bytes = compile_source_to_object(&source).expect("compiles to native object");
//! assert!(obj_bytes.len() > 64);
//! ```

#![forbid(unsafe_code)]

mod abi;
mod linker;
mod translate;

use std::fs;
use std::path::Path;

use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{
    CheckedModule, IrModule, lower_and_optimize_checked_modules, lower_and_optimize_source,
    verify_module,
};
use pyzen_source::SourceFile;
use target_lexicon::Triple;

pub use abi::{
    MODULE_INIT_SYMBOL, RuntimeSymbol, check_backend_restrictions, clif_type, mangle_global_slot,
    mangle_user_function,
};
pub use linker::{LinkOptions, link_executable, resolve_runtime_archive};
pub use pyzen_ir::{OptLevel, OptStats};

/// Compiles `source` through the entire frontend, conservative IR optimizer
/// ([`OptLevel::Speed`]), IR verifier, and Cranelift backend into relocatable
/// native object file bytes (without C `main`).
///
/// # Errors
///
/// Returns structured diagnostics if any compilation or verification phase fails.
pub fn compile_source_to_object(source: &SourceFile) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_source_to_object_with_opt(source, OptLevel::Speed)
}

/// Compiles `source` at an explicit [`OptLevel`] (`OptLevel::None` for debug `-O0`,
/// `OptLevel::Speed` for optimized `-O1`) into relocatable native object bytes.
///
/// # Errors
///
/// Returns structured diagnostics if any compilation, optimization, or verification phase fails.
pub fn compile_source_to_object_with_opt(
    source: &SourceFile,
    opt_level: OptLevel,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let ir_module = lower_and_optimize_source(source, opt_level)?;
    compile_ir_to_object_with_opt(&ir_module, Some(source), source.name(), opt_level)
}

/// Compiles `source` (`OptLevel::Speed`) and writes the resulting relocatable `.o` object file to `output_path`.
///
/// # Errors
///
/// Returns diagnostics on compilation failure or `E7003` on file I/O failure.
pub fn write_source_object_file(
    source: &SourceFile,
    output_path: &Path,
) -> Result<(), Vec<Diagnostic>> {
    write_source_object_file_with_opt(source, output_path, OptLevel::Speed)
}

/// Compiles `source` at `opt_level` and writes the resulting relocatable `.o` object file to `output_path`.
///
/// # Errors
///
/// Returns diagnostics on compilation failure or `E7003` on file I/O failure.
pub fn write_source_object_file_with_opt(
    source: &SourceFile,
    output_path: &Path,
    opt_level: OptLevel,
) -> Result<(), Vec<Diagnostic>> {
    let bytes = compile_source_to_object_with_opt(source, opt_level)?;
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

/// Compiles `source` end-to-end (`OptLevel::Speed`) and links it with
/// `pyzen-runtime` into a standalone native executable at `output_executable`.
///
/// # Errors
///
/// Returns structured diagnostics on frontend, IR, codegen, or linking (`E5003`) errors.
pub fn compile_source_to_executable(
    source: &SourceFile,
    output_executable: &Path,
    link_options: &LinkOptions,
) -> Result<(), Vec<Diagnostic>> {
    compile_source_to_executable_with_opt(source, output_executable, OptLevel::Speed, link_options)
}

/// Compiles `source` end-to-end at an explicit [`OptLevel`] (`None` / `Speed`)
/// and links it with `pyzen-runtime` into a standalone native executable.
///
/// # Errors
///
/// Returns structured diagnostics on frontend, IR, optimization, codegen, or linking (`E5003`) errors.
pub fn compile_source_to_executable_with_opt(
    source: &SourceFile,
    output_executable: &Path,
    opt_level: OptLevel,
    link_options: &LinkOptions,
) -> Result<(), Vec<Diagnostic>> {
    let ir_module = lower_and_optimize_source(source, opt_level)?;
    verify_module(&ir_module)?;
    let isa = translate::build_host_isa(opt_level).map_err(|d| vec![d])?;
    let obj_bytes = translate::emit_object(&ir_module, Some(source), source.name(), isa, true)?;
    link_executable(&obj_bytes, output_executable, link_options)
}

/// Compiles a topologically checked multi-module graph into relocatable native object bytes.
///
/// # Errors
///
/// Returns diagnostics on IR lowering, optimization, verification, or Cranelift emission errors.
pub fn compile_modules_to_object_with_opt(
    modules: &[CheckedModule],
    opt_level: OptLevel,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let (ir_module, bundle_source) = lower_and_optimize_checked_modules(modules, opt_level)?;
    compile_ir_to_object_with_opt(
        &ir_module,
        Some(&bundle_source),
        bundle_source.name(),
        opt_level,
    )
}

/// Compiles a topologically checked multi-module graph and links it with `pyzen-runtime`
/// into a standalone native executable at `output_executable`.
///
/// # Errors
///
/// Returns structured diagnostics on IR, optimization, codegen, or linking (`E5003`) errors.
pub fn compile_modules_to_executable_with_opt(
    modules: &[CheckedModule],
    output_executable: &Path,
    opt_level: OptLevel,
    link_options: &LinkOptions,
) -> Result<(), Vec<Diagnostic>> {
    let (ir_module, bundle_source) = lower_and_optimize_checked_modules(modules, opt_level)?;
    verify_module(&ir_module)?;
    let isa = translate::build_host_isa(opt_level).map_err(|d| vec![d])?;
    let obj_bytes = translate::emit_object(
        &ir_module,
        Some(&bundle_source),
        bundle_source.name(),
        isa,
        true,
    )?;
    link_executable(&obj_bytes, output_executable, link_options)
}

/// Compiles an [`IrModule`] into relocatable native object file bytes for the host architecture (`OptLevel::Speed`).
///
/// Always runs [`pyzen_ir::verify_module`] before invoking Cranelift so invalid
/// IR is never accepted by the backend.
///
/// # Errors
///
/// Returns diagnostics on IR verification (`E4001`–`E4003`), target checks (`E5001`),
/// or Cranelift compilation failure (`E5002`).
pub fn compile_ir_to_object(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_ir_to_object_with_opt(ir_module, source, module_name, OptLevel::Speed)
}

/// Compiles an [`IrModule`] into relocatable native object file bytes at `opt_level` for Cranelift ISA codegen.
///
/// # Errors
///
/// Returns diagnostics on IR verification (`E4001`–`E4003`), target checks (`E5001`),
/// or Cranelift compilation failure (`E5002`).
pub fn compile_ir_to_object_with_opt(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
    opt_level: OptLevel,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    verify_module(ir_module)?;
    let isa = translate::build_host_isa(opt_level).map_err(|d| vec![d])?;
    translate::emit_object(ir_module, source, module_name, isa, false)
}

/// Compiles an [`IrModule`] into relocatable object bytes for an explicit target [`Triple`] (`OptLevel::Speed`).
///
/// # Errors
///
/// Returns diagnostics on IR verification, 32-bit target restriction (`E5001`), or codegen errors.
pub fn compile_ir_for_target(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
    target: Triple,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    compile_ir_for_target_with_opt(ir_module, source, module_name, target, OptLevel::Speed)
}

/// Compiles an [`IrModule`] into relocatable object bytes for an explicit target [`Triple`] and [`OptLevel`].
///
/// # Errors
///
/// Returns diagnostics on IR verification, 32-bit target restriction (`E5001`), or codegen errors.
pub fn compile_ir_for_target_with_opt(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
    target: Triple,
    opt_level: OptLevel,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    verify_module(ir_module)?;
    let isa = translate::build_target_isa(target, opt_level).map_err(|d| vec![d])?;
    translate::emit_object(ir_module, source, module_name, isa, false)
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use object::{Object, ObjectSymbol};
    use pyzen_diagnostics::codes;
    use pyzen_ir::{
        BasicBlock, BlockId, ConstValue, FuncId, Inst, InstKind, IrFunction, IrModule, IrType,
        TempId, Terminator,
    };
    use pyzen_source::{SourceFile, Span};
    use target_lexicon::Triple;

    use super::{
        LinkOptions, MODULE_INIT_SYMBOL, RuntimeSymbol, compile_ir_for_target,
        compile_ir_to_object, compile_source_to_object, link_executable, mangle_user_function,
    };

    #[test]
    fn emits_valid_elf_object_with_expected_exported_and_imported_symbols() {
        let src = SourceFile::new(
            "full.pyzen",
            concat!(
                "SALUDO: str = \"Hola\"\n",
                "def eco(xs: list[int]) -> int:\n",
                "    return len(xs)\n",
                "print(SALUDO)\n",
                "print(eco([1, 2, 3]))\n",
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
                .any(|n| n.contains(&mangle_user_function("eco")))
        );
        assert!(
            sym_names
                .iter()
                .any(|n| n.contains(RuntimeSymbol::PrintStr.symbol_name()))
        );
        assert!(
            sym_names
                .iter()
                .any(|n| n.contains(RuntimeSymbol::ListNew.symbol_name()))
        );
    }

    #[test]
    fn backend_refuses_unverified_invalid_ir() {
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
    fn rejects_32_bit_targets_with_e5001_and_missing_linker_with_e5003() {
        let src = SourceFile::new("x.pyzen", "print(1)\n");
        let ir = pyzen_ir::lower_source(&src).expect("lower");
        if let Ok(triple32) = Triple::from_str("i686-unknown-linux-gnu") {
            let errs = compile_ir_for_target(&ir, Some(&src), "x", triple32)
                .expect_err("32-bit unsupported");
            assert!(errs.iter().any(|d| {
                d.code() == codes::E5001_UNSUPPORTED_TYPE
                    || d.code() == codes::E5002_CODEGEN_FAILURE
            }));
        }

        let obj = compile_source_to_object(&src).expect("object");
        let opts = LinkOptions {
            runtime_archive: None,
            linker_driver: Some("/nonexistent/pyzen_fake_linker_binary".to_owned()),
        };
        let link_errs = link_executable(&obj, std::path::Path::new("/tmp/pyzen_nope"), &opts)
            .expect_err("missing linker driver must report E5003");
        assert!(
            link_errs
                .iter()
                .any(|d| d.code() == codes::E5003_LINK_FAILURE)
        );
    }
}
