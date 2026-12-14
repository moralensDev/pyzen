//! Native ABI mappings, symbol naming, and backend target checks (Phases 7–8).

use cranelift_codegen::ir::{AbiParam, Signature, Type as ClifType, types};
use cranelift_codegen::isa::CallConv;
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{IrFunction, IrModule, IrType};

/// Exported C-ABI entry symbol for top-level module initialization (`$module_init`).
pub const MODULE_INIT_SYMBOL: &str = "pyzen_module_init";

/// Mangled object symbol for a user-defined Pyzen function (avoids colliding with `main`/`libc`).
#[must_use]
pub fn mangle_user_function(name: &str) -> String {
    format!("pyzen_fn_{name}")
}

/// Mangled object data symbol for a module-level global variable slot.
#[must_use]
pub fn mangle_global_slot(id: u32, name: &str) -> String {
    format!("pyzen_global_{id}_{name}")
}

/// External runtime symbols imported by generated object files from `libpyzen_runtime.a`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeSymbol {
    /// `int32_t pyzen_rt_run_main(const uint8_t*, uintptr_t, const uint8_t*, uintptr_t, void(*)(void))`
    RunMain,
    /// `void pyzen_rt_print_int(int64_t)`
    PrintInt,
    /// `void pyzen_rt_print_float(double)`
    PrintFloat,
    /// `void pyzen_rt_print_bool(uint8_t)`
    PrintBool,
    /// `void pyzen_rt_print_str(uint64_t)`
    PrintStr,
    /// `uint64_t pyzen_rt_input(uint32_t, uint32_t)`
    Input,
    /// `uint64_t pyzen_rt_str_const(const uint8_t*, uintptr_t)`
    StrConst,
    /// `uint64_t pyzen_rt_str_concat(uint64_t, uint64_t, uint32_t, uint32_t)`
    StrConcat,
    /// `int32_t pyzen_rt_str_cmp(uint64_t, uint64_t)`
    StrCmp,
    /// `int64_t pyzen_rt_str_len_chars(uint64_t)`
    StrLenChars,
    /// `uint64_t pyzen_rt_str_from_int(int64_t, uint32_t, uint32_t)`
    StrFromInt,
    /// `uint64_t pyzen_rt_str_from_float(double, uint32_t, uint32_t)`
    StrFromFloat,
    /// `uint64_t pyzen_rt_str_from_bool(uint8_t, uint32_t, uint32_t)`
    StrFromBool,
    /// `uint64_t pyzen_rt_list_new(int64_t, uint32_t, uint32_t)`
    ListNew,
    /// `int64_t pyzen_rt_list_len(uint64_t)`
    ListLen,
    /// `uint64_t pyzen_rt_list_get(uint64_t, int64_t, uint32_t, uint32_t)`
    ListGet,
    /// `void pyzen_rt_list_set(uint64_t, int64_t, uint64_t, uint32_t, uint32_t)`
    ListSet,
    /// `uint64_t pyzen_rt_tuple_new(int64_t, uint32_t, uint32_t)`
    TupleNew,
    /// `void pyzen_rt_tuple_init_set(uint64_t, int64_t, uint64_t)`
    TupleInitSet,
    /// `int64_t pyzen_rt_tuple_len(uint64_t)`
    TupleLen,
    /// `uint64_t pyzen_rt_tuple_get(uint64_t, int64_t)`
    TupleGet,
    /// `uint64_t pyzen_rt_range_new(int64_t, int64_t, int64_t, uint32_t, uint32_t)`
    RangeNew,
    /// `int64_t pyzen_rt_range_len(uint64_t)`
    RangeLen,
    /// `int64_t pyzen_rt_range_get(uint64_t, int64_t)`
    RangeGet,
    /// `void pyzen_rt_trap_div_zero(uint32_t, uint32_t)` (noreturn)
    TrapDivZero,
    /// `void pyzen_rt_trap_overflow(uint32_t, uint32_t)` (noreturn)
    TrapOverflow,
}

impl RuntimeSymbol {
    /// All runtime symbols imported by full Pyzen object modules.
    pub const ALL: &'static [Self] = &[
        Self::RunMain,
        Self::PrintInt,
        Self::PrintFloat,
        Self::PrintBool,
        Self::PrintStr,
        Self::Input,
        Self::StrConst,
        Self::StrConcat,
        Self::StrCmp,
        Self::StrLenChars,
        Self::StrFromInt,
        Self::StrFromFloat,
        Self::StrFromBool,
        Self::ListNew,
        Self::ListLen,
        Self::ListGet,
        Self::ListSet,
        Self::TupleNew,
        Self::TupleInitSet,
        Self::TupleLen,
        Self::TupleGet,
        Self::RangeNew,
        Self::RangeLen,
        Self::RangeGet,
        Self::TrapDivZero,
        Self::TrapOverflow,
    ];

    /// Symbol name in the object file's external symbol table.
    #[must_use]
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::RunMain => "pyzen_rt_run_main",
            Self::PrintInt => "pyzen_rt_print_int",
            Self::PrintFloat => "pyzen_rt_print_float",
            Self::PrintBool => "pyzen_rt_print_bool",
            Self::PrintStr => "pyzen_rt_print_str",
            Self::Input => "pyzen_rt_input",
            Self::StrConst => "pyzen_rt_str_const",
            Self::StrConcat => "pyzen_rt_str_concat",
            Self::StrCmp => "pyzen_rt_str_cmp",
            Self::StrLenChars => "pyzen_rt_str_len_chars",
            Self::StrFromInt => "pyzen_rt_str_from_int",
            Self::StrFromFloat => "pyzen_rt_str_from_float",
            Self::StrFromBool => "pyzen_rt_str_from_bool",
            Self::ListNew => "pyzen_rt_list_new",
            Self::ListLen => "pyzen_rt_list_len",
            Self::ListGet => "pyzen_rt_list_get",
            Self::ListSet => "pyzen_rt_list_set",
            Self::TupleNew => "pyzen_rt_tuple_new",
            Self::TupleInitSet => "pyzen_rt_tuple_init_set",
            Self::TupleLen => "pyzen_rt_tuple_len",
            Self::TupleGet => "pyzen_rt_tuple_get",
            Self::RangeNew => "pyzen_rt_range_new",
            Self::RangeLen => "pyzen_rt_range_len",
            Self::RangeGet => "pyzen_rt_range_get",
            Self::TrapDivZero => "pyzen_rt_trap_div_zero",
            Self::TrapOverflow => "pyzen_rt_trap_overflow",
        }
    }

    /// Builds the Cranelift C-ABI [`Signature`] for this runtime helper.
    #[must_use]
    pub fn signature(self, call_conv: CallConv, ptr_ty: ClifType) -> Signature {
        let mut sig = Signature::new(call_conv);
        match self {
            Self::RunMain => {
                for _ in 0..5 {
                    sig.params.push(AbiParam::new(ptr_ty));
                }
                sig.returns.push(AbiParam::new(types::I32));
            }
            Self::PrintInt | Self::PrintStr => {
                sig.params.push(AbiParam::new(types::I64));
            }
            Self::PrintFloat => {
                sig.params.push(AbiParam::new(types::F64));
            }
            Self::PrintBool => {
                sig.params.push(AbiParam::new(types::I8));
            }
            Self::Input => {
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrConst => {
                sig.params.push(AbiParam::new(ptr_ty));
                sig.params.push(AbiParam::new(ptr_ty));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrConcat | Self::ListGet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrCmp => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I32));
            }
            Self::StrLenChars | Self::ListLen | Self::TupleLen | Self::RangeLen => {
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrFromInt | Self::ListNew | Self::TupleNew => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrFromFloat => {
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::StrFromBool => {
                sig.params.push(AbiParam::new(types::I8));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::ListSet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
            Self::TupleInitSet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
            }
            Self::TupleGet | Self::RangeGet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::RangeNew => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::TrapDivZero | Self::TrapOverflow => {
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
        }
        sig
    }
}

/// Maps any Pyzen 0.1 [`IrType`] to its Cranelift scalar representation:
/// - `Int`, `Str`, `List`, `Tuple`, `Range` -> `I64` (scalar or 64-bit arena handle)
/// - `Float` -> `F64`
/// - `Bool`, `Unit` -> `I8`
#[must_use]
pub const fn clif_type(ty: &IrType) -> ClifType {
    match ty {
        IrType::Int | IrType::Str | IrType::List(_) | IrType::Tuple(_) | IrType::Range => {
            types::I64
        }
        IrType::Float => types::F64,
        IrType::Bool | IrType::Unit => types::I8,
    }
}

/// Storage size in bytes for global data slots of [`IrType`].
#[must_use]
pub const fn storage_size_bytes(ty: &IrType) -> usize {
    match ty {
        IrType::Int
        | IrType::Float
        | IrType::Str
        | IrType::List(_)
        | IrType::Tuple(_)
        | IrType::Range => 8,
        IrType::Bool | IrType::Unit => 1,
    }
}

/// Builds the Cranelift [`Signature`] for an [`IrFunction`].
#[must_use]
pub fn function_signature(func: &IrFunction, is_entry: bool, call_conv: CallConv) -> Signature {
    let mut sig = Signature::new(call_conv);
    if is_entry {
        return sig;
    }
    for (_, param_ty) in &func.params {
        sig.params.push(AbiParam::new(clif_type(param_ty)));
    }
    sig.returns
        .push(AbiParam::new(clif_type(&func.return_type)));
    sig
}

/// Validates target architecture constraints prior to code generation.
///
/// Pyzen 0.1 targets 64-bit architectures (`Linux x86-64`, `Windows x86-64`,
/// `macOS ARM64`); 32-bit targets are rejected cleanly with `E5001`.
pub fn check_backend_restrictions(
    _module: &IrModule,
    ptr_ty: ClifType,
) -> Result<(), Vec<Diagnostic>> {
    if ptr_ty != types::I64 {
        return Err(vec![Diagnostic::error(
            codes::E5001_UNSUPPORTED_TYPE,
            "el backend nativo de Pyzen 0.1 requiere una arquitectura objetivo de 64 bits",
        )]);
    }
    Ok(())
}
