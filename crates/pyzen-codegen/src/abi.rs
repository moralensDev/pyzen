//! Native ABI mappings, symbol naming, and backend target checks (Phases 7–8).

use cranelift_codegen::ir::{AbiParam, Signature, Type as ClifType, types};
use cranelift_codegen::isa::CallConv;
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{IrFunction, IrModule, IrType};

/// Exported C-ABI entry symbol for top-level module initialization (`$module_init`).
pub const MODULE_INIT_SYMBOL: &str = "pyzen_module_init";

/// Mangled object symbol for a user-defined Pyzen function (avoids colliding with `main`/`libc`
/// and encodes multi-module `pkg.mod::fn` names into portable ASCII symbol identifiers).
#[must_use]
pub fn mangle_user_function(name: &str) -> String {
    if name.contains(':') || name.contains('.') {
        format!("pyzen_mfn_{}", encode_qualified_symbol(name))
    } else {
        format!("pyzen_fn_{name}")
    }
}

/// Mangled object data symbol for a module-level global variable slot.
#[must_use]
pub fn mangle_global_slot(id: u32, name: &str) -> String {
    if name.contains(':') || name.contains('.') {
        format!("pyzen_mglobal_{id}_{}", encode_qualified_symbol(name))
    } else {
        format!("pyzen_global_{id}_{name}")
    }
}

fn encode_qualified_symbol(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            '_' => out.push_str("__"),
            '.' => out.push_str("_d_"),
            ':' => out.push_str("_c_"),
            c if c.is_ascii_alphanumeric() => out.push(c),
            c => {
                out.push_str(&format!("_u{:x}_", u32::from(c)));
            }
        }
    }
    out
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
    /// `void pyzen_rt_eprint_int(int64_t)`
    EprintInt,
    /// `void pyzen_rt_eprint_float(double)`
    EprintFloat,
    /// `void pyzen_rt_eprint_bool(uint8_t)`
    EprintBool,
    /// `void pyzen_rt_eprint_str(uint64_t)`
    EprintStr,
    /// `int64_t pyzen_rt_parse_int(uint64_t, uint32_t, uint32_t)`
    ParseInt,
    /// `double pyzen_rt_parse_float(uint64_t, uint32_t, uint32_t)`
    ParseFloat,
    /// `int64_t pyzen_rt_ord(uint64_t, uint32_t, uint32_t)`
    Ord,
    /// `uint64_t pyzen_rt_chr(int64_t, uint32_t, uint32_t)`
    Chr,
    /// `uint64_t pyzen_rt_str_trim(uint64_t, uint32_t, uint32_t)`
    StrTrim,
    /// `uint64_t pyzen_rt_str_upper(uint64_t, uint32_t, uint32_t)`
    StrUpper,
    /// `uint64_t pyzen_rt_str_lower(uint64_t, uint32_t, uint32_t)`
    StrLower,
    /// `uint8_t pyzen_rt_str_starts_with(uint64_t, uint64_t)`
    StrStartsWith,
    /// `uint8_t pyzen_rt_str_ends_with(uint64_t, uint64_t)`
    StrEndsWith,
    /// `uint8_t pyzen_rt_str_contains(uint64_t, uint64_t)`
    StrContains,
    /// `int64_t pyzen_rt_str_find(uint64_t, uint64_t)`
    StrFind,
    /// `uint64_t pyzen_rt_str_replace(uint64_t, uint64_t, uint64_t, uint32_t, uint32_t)`
    StrReplace,
    /// `uint64_t pyzen_rt_str_slice(uint64_t, int64_t, int64_t, uint32_t, uint32_t)`
    StrSlice,
    /// `uint64_t pyzen_rt_str_split(uint64_t, uint64_t, uint32_t, uint32_t)`
    StrSplit,
    /// `uint64_t pyzen_rt_str_join(uint64_t, uint64_t, uint32_t, uint32_t)`
    StrJoin,
    /// `void pyzen_rt_list_push(uint64_t, uint64_t, uint32_t, uint32_t)`
    ListPush,
    /// `uint64_t pyzen_rt_list_pop(uint64_t, uint32_t, uint32_t)`
    ListPop,
    /// `uint64_t pyzen_rt_list_concat(uint64_t, uint64_t, uint32_t, uint32_t)`
    ListConcat,
    /// `uint64_t pyzen_rt_list_slice(uint64_t, int64_t, int64_t, uint32_t, uint32_t)`
    ListSlice,
    /// `uint64_t pyzen_rt_tuple_to_list(uint64_t, uint32_t, uint32_t)`
    TupleToList,
    /// `uint64_t pyzen_rt_object_new(int64_t, uint32_t, uint32_t)`
    ObjectNew,
    /// `uint64_t pyzen_rt_object_get(uint64_t, int64_t, uint32_t, uint32_t)`
    ObjectGet,
    /// `void pyzen_rt_object_set(uint64_t, int64_t, uint64_t, uint32_t, uint32_t)`
    ObjectSet,
    /// `int64_t pyzen_rt_abs_int(int64_t, uint32_t, uint32_t)`
    AbsInt,
    /// `double pyzen_rt_min_float(double, double)`
    MinFloat,
    /// `double pyzen_rt_max_float(double, double)`
    MaxFloat,
    /// `int64_t pyzen_rt_sum_int(uint64_t, uint32_t, uint32_t)`
    SumInt,
    /// `double pyzen_rt_sum_float(uint64_t)`
    SumFloat,
    /// `int64_t pyzen_rt_pow_int(int64_t, int64_t, uint32_t, uint32_t)`
    PowInt,
    /// `double pyzen_rt_pow_float(double, double)`
    PowFloat,
    /// `double pyzen_rt_sqrt(double, uint32_t, uint32_t)`
    Sqrt,
    /// `int64_t pyzen_rt_floor(double, uint32_t, uint32_t)`
    Floor,
    /// `int64_t pyzen_rt_ceil(double, uint32_t, uint32_t)`
    Ceil,
    /// `int64_t pyzen_rt_round(double, uint32_t, uint32_t)`
    Round,
    /// `int64_t pyzen_rt_clamp_int(int64_t, int64_t, int64_t, uint32_t, uint32_t)`
    ClampInt,
    /// `double pyzen_rt_clamp_float(double, double, double, uint32_t, uint32_t)`
    ClampFloat,
    /// `void pyzen_rt_assert_true(uint8_t, uint64_t, uint32_t, uint32_t)`
    AssertTrue,
    /// `void pyzen_rt_panic(uint64_t, uint32_t, uint32_t)`
    Panic,
    /// `uint64_t pyzen_rt_read_file(uint64_t, uint32_t, uint32_t)`
    ReadFile,
    /// `void pyzen_rt_write_file(uint64_t, uint64_t, uint32_t, uint32_t)`
    WriteFile,
    /// `void pyzen_rt_append_file(uint64_t, uint64_t, uint32_t, uint32_t)`
    AppendFile,
    /// `uint8_t pyzen_rt_file_exists(uint64_t)`
    FileExists,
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
        Self::EprintInt,
        Self::EprintFloat,
        Self::EprintBool,
        Self::EprintStr,
        Self::ParseInt,
        Self::ParseFloat,
        Self::Ord,
        Self::Chr,
        Self::StrTrim,
        Self::StrUpper,
        Self::StrLower,
        Self::StrStartsWith,
        Self::StrEndsWith,
        Self::StrContains,
        Self::StrFind,
        Self::StrReplace,
        Self::StrSlice,
        Self::StrSplit,
        Self::StrJoin,
        Self::ListPush,
        Self::ListPop,
        Self::ListConcat,
        Self::ListSlice,
        Self::TupleToList,
        Self::ObjectNew,
        Self::ObjectGet,
        Self::ObjectSet,
        Self::AbsInt,
        Self::MinFloat,
        Self::MaxFloat,
        Self::SumInt,
        Self::SumFloat,
        Self::PowInt,
        Self::PowFloat,
        Self::Sqrt,
        Self::Floor,
        Self::Ceil,
        Self::Round,
        Self::ClampInt,
        Self::ClampFloat,
        Self::AssertTrue,
        Self::Panic,
        Self::ReadFile,
        Self::WriteFile,
        Self::AppendFile,
        Self::FileExists,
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
            Self::EprintInt => "pyzen_rt_eprint_int",
            Self::EprintFloat => "pyzen_rt_eprint_float",
            Self::EprintBool => "pyzen_rt_eprint_bool",
            Self::EprintStr => "pyzen_rt_eprint_str",
            Self::ParseInt => "pyzen_rt_parse_int",
            Self::ParseFloat => "pyzen_rt_parse_float",
            Self::Ord => "pyzen_rt_ord",
            Self::Chr => "pyzen_rt_chr",
            Self::StrTrim => "pyzen_rt_str_trim",
            Self::StrUpper => "pyzen_rt_str_upper",
            Self::StrLower => "pyzen_rt_str_lower",
            Self::StrStartsWith => "pyzen_rt_str_starts_with",
            Self::StrEndsWith => "pyzen_rt_str_ends_with",
            Self::StrContains => "pyzen_rt_str_contains",
            Self::StrFind => "pyzen_rt_str_find",
            Self::StrReplace => "pyzen_rt_str_replace",
            Self::StrSlice => "pyzen_rt_str_slice",
            Self::StrSplit => "pyzen_rt_str_split",
            Self::StrJoin => "pyzen_rt_str_join",
            Self::ListPush => "pyzen_rt_list_push",
            Self::ListPop => "pyzen_rt_list_pop",
            Self::ListConcat => "pyzen_rt_list_concat",
            Self::ListSlice => "pyzen_rt_list_slice",
            Self::TupleToList => "pyzen_rt_tuple_to_list",
            Self::ObjectNew => "pyzen_rt_object_new",
            Self::ObjectGet => "pyzen_rt_object_get",
            Self::ObjectSet => "pyzen_rt_object_set",
            Self::AbsInt => "pyzen_rt_abs_int",
            Self::MinFloat => "pyzen_rt_min_float",
            Self::MaxFloat => "pyzen_rt_max_float",
            Self::SumInt => "pyzen_rt_sum_int",
            Self::SumFloat => "pyzen_rt_sum_float",
            Self::PowInt => "pyzen_rt_pow_int",
            Self::PowFloat => "pyzen_rt_pow_float",
            Self::Sqrt => "pyzen_rt_sqrt",
            Self::Floor => "pyzen_rt_floor",
            Self::Ceil => "pyzen_rt_ceil",
            Self::Round => "pyzen_rt_round",
            Self::ClampInt => "pyzen_rt_clamp_int",
            Self::ClampFloat => "pyzen_rt_clamp_float",
            Self::AssertTrue => "pyzen_rt_assert_true",
            Self::Panic => "pyzen_rt_panic",
            Self::ReadFile => "pyzen_rt_read_file",
            Self::WriteFile => "pyzen_rt_write_file",
            Self::AppendFile => "pyzen_rt_append_file",
            Self::FileExists => "pyzen_rt_file_exists",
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
            Self::PrintInt | Self::PrintStr | Self::EprintInt | Self::EprintStr => {
                sig.params.push(AbiParam::new(types::I64));
            }
            Self::PrintFloat | Self::EprintFloat => {
                sig.params.push(AbiParam::new(types::F64));
            }
            Self::PrintBool | Self::EprintBool => {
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
            Self::StrConcat
            | Self::ListGet
            | Self::ObjectGet
            | Self::StrSplit
            | Self::StrJoin
            | Self::ListConcat
            | Self::PowInt => {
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
            Self::StrStartsWith | Self::StrEndsWith | Self::StrContains => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I8));
            }
            Self::FileExists => {
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I8));
            }
            Self::StrLenChars | Self::ListLen | Self::TupleLen | Self::RangeLen => {
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::SumFloat => {
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::F64));
            }
            Self::StrFromInt
            | Self::ListNew
            | Self::ObjectNew
            | Self::TupleNew
            | Self::ParseInt
            | Self::Ord
            | Self::Chr
            | Self::StrTrim
            | Self::StrUpper
            | Self::StrLower
            | Self::ListPop
            | Self::TupleToList
            | Self::AbsInt
            | Self::SumInt
            | Self::ReadFile => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::ParseFloat => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::F64));
            }
            Self::StrFromFloat | Self::Floor | Self::Ceil | Self::Round => {
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::Sqrt => {
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::F64));
            }
            Self::MinFloat | Self::MaxFloat | Self::PowFloat => {
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::F64));
                sig.returns.push(AbiParam::new(types::F64));
            }
            Self::StrFromBool => {
                sig.params.push(AbiParam::new(types::I8));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::ListSet | Self::ObjectSet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
            Self::ListPush | Self::WriteFile | Self::AppendFile => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
            Self::AssertTrue => {
                sig.params.push(AbiParam::new(types::I8));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
            Self::Panic => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
            Self::TupleInitSet => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
            }
            Self::TupleGet | Self::RangeGet | Self::StrFind => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::RangeNew
            | Self::StrReplace
            | Self::StrSlice
            | Self::ListSlice
            | Self::ClampInt => {
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::I64));
            }
            Self::ClampFloat => {
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::F64));
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
                sig.returns.push(AbiParam::new(types::F64));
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
        IrType::Int
        | IrType::Str
        | IrType::List(_)
        | IrType::Tuple(_)
        | IrType::Range
        | IrType::Class(_) => types::I64,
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
        | IrType::Range
        | IrType::Class(_) => 8,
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
