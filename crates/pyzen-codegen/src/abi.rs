//! Native ABI mappings, symbol naming, and Phase 7 backend restriction checks.

use cranelift_codegen::ir::{AbiParam, Signature, Type as ClifType, types};
use cranelift_codegen::isa::CallConv;
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{InstKind, IrBuiltin, IrFunction, IrModule, IrType};
use pyzen_source::Span;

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

/// External runtime symbols imported by generated object files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeSymbol {
    /// `void pyzen_rt_print_int(int64_t value)`
    PrintInt,
    /// `void pyzen_rt_print_float(double value)`
    PrintFloat,
    /// `void pyzen_rt_print_bool(uint8_t value)`
    PrintBool,
    /// `void pyzen_rt_trap_div_zero(uint32_t line, uint32_t col)` (noreturn)
    TrapDivZero,
    /// `void pyzen_rt_trap_overflow(uint32_t line, uint32_t col)` (noreturn)
    TrapOverflow,
}

impl RuntimeSymbol {
    /// Symbol name in the object file's external symbol table.
    #[must_use]
    pub const fn symbol_name(self) -> &'static str {
        match self {
            Self::PrintInt => "pyzen_rt_print_int",
            Self::PrintFloat => "pyzen_rt_print_float",
            Self::PrintBool => "pyzen_rt_print_bool",
            Self::TrapDivZero => "pyzen_rt_trap_div_zero",
            Self::TrapOverflow => "pyzen_rt_trap_overflow",
        }
    }

    /// Builds the Cranelift C-ABI [`Signature`] for this runtime helper.
    #[must_use]
    pub fn signature(self, call_conv: CallConv) -> Signature {
        let mut sig = Signature::new(call_conv);
        match self {
            Self::PrintInt => {
                sig.params.push(AbiParam::new(types::I64));
            }
            Self::PrintFloat => {
                sig.params.push(AbiParam::new(types::F64));
            }
            Self::PrintBool => {
                sig.params.push(AbiParam::new(types::I8));
            }
            Self::TrapDivZero | Self::TrapOverflow => {
                sig.params.push(AbiParam::new(types::I32));
                sig.params.push(AbiParam::new(types::I32));
            }
        }
        sig
    }
}

/// Maps a supported Phase 7 primitive [`IrType`] to its Cranelift scalar [`ClifType`].
#[must_use]
pub const fn clif_type(ty: &IrType) -> Option<ClifType> {
    match ty {
        IrType::Int => Some(types::I64),
        IrType::Float => Some(types::F64),
        IrType::Bool | IrType::Unit => Some(types::I8),
        IrType::Str | IrType::List(_) | IrType::Tuple(_) | IrType::Range => None,
    }
}

/// Storage size in bytes for global data slots of a Phase 7 primitive [`IrType`].
#[must_use]
pub const fn storage_size_bytes(ty: &IrType) -> Option<usize> {
    match ty {
        IrType::Int | IrType::Float => Some(8),
        IrType::Bool | IrType::Unit => Some(1),
        IrType::Str | IrType::List(_) | IrType::Tuple(_) | IrType::Range => None,
    }
}

/// Builds the Cranelift [`Signature`] for an [`IrFunction`].
///
/// The module entry function (`is_entry == true`) uses C-compatible `() -> ()`
/// (`void pyzen_module_init(void)`), while user functions map every parameter
/// and return [`IrType`] via [`clif_type`].
#[must_use]
pub fn function_signature(
    func: &IrFunction,
    is_entry: bool,
    call_conv: CallConv,
) -> Option<Signature> {
    let mut sig = Signature::new(call_conv);
    if is_entry {
        return Some(sig);
    }
    for (_, param_ty) in &func.params {
        sig.params.push(AbiParam::new(clif_type(param_ty)?));
    }
    sig.returns
        .push(AbiParam::new(clif_type(&func.return_type)?));
    Some(sig)
}

/// Validates that `module` uses only types and operations supported by the
/// Phase 7 primitive backend, returning `E5001` diagnostics otherwise.
pub fn check_backend_restrictions(module: &IrModule) -> Result<(), Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();

    for global in &module.globals {
        if clif_type(&global.ty).is_none() {
            diagnostics.push(unsupported_type_diag(
                &global.ty,
                None,
                &format!("variable global `{}`", global.name),
            ));
        }
    }

    for func in &module.functions {
        for (local_id, param_ty) in &func.params {
            if clif_type(param_ty).is_none() {
                let pname = func
                    .locals
                    .get(local_id.0 as usize)
                    .map_or("?", |s| s.name.as_str());
                diagnostics.push(unsupported_type_diag(
                    param_ty,
                    Some(func.span),
                    &format!("parámetro `{pname}` de `{}`", func.name),
                ));
            }
        }

        if clif_type(&func.return_type).is_none() {
            diagnostics.push(unsupported_type_diag(
                &func.return_type,
                Some(func.span),
                &format!("retorno de `{}`", func.name),
            ));
        }

        for local in &func.locals {
            if clif_type(&local.ty).is_none() {
                diagnostics.push(unsupported_type_diag(
                    &local.ty,
                    Some(func.span),
                    &format!("variable local `{}` en `{}`", local.name, func.name),
                ));
            }
        }

        for block in &func.blocks {
            for inst in &block.instructions {
                check_inst_restrictions(func, &inst.kind, inst.span, &mut diagnostics);
            }
        }
    }

    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

fn check_inst_restrictions(
    func: &IrFunction,
    kind: &InstKind,
    span: Span,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match kind {
        InstKind::Const { dst, .. }
        | InstKind::LoadLocal { dst, .. }
        | InstKind::LoadGlobal { dst, .. }
        | InstKind::Unary { dst, .. }
        | InstKind::Binary { dst, .. }
        | InstKind::Cmp { dst, .. }
        | InstKind::Call { dst, .. } => {
            if let Some(ty) = func.temps.get(dst.0 as usize)
                && clif_type(ty).is_none()
            {
                diagnostics.push(unsupported_type_diag(ty, Some(span), "expresión"));
            }
        }

        InstKind::StoreLocal { .. } | InstKind::StoreGlobal { .. } => {}

        InstKind::MakeList { elem_ty, .. } => {
            diagnostics.push(unsupported_type_diag(
                &IrType::List(Box::new(elem_ty.clone())),
                Some(span),
                "construcción de lista",
            ));
        }
        InstKind::MakeTuple { elem_tys, .. } => {
            diagnostics.push(unsupported_type_diag(
                &IrType::Tuple(elem_tys.clone()),
                Some(span),
                "construcción de tupla",
            ));
        }
        InstKind::MakeRange { .. } | InstKind::RangeLen { .. } | InstKind::RangeGet { .. } => {
            diagnostics.push(unsupported_type_diag(
                &IrType::Range,
                Some(span),
                "operación de `range`",
            ));
        }
        InstKind::ListGet { .. } | InstKind::ListSet { .. } => {
            diagnostics.push(
                Diagnostic::error(
                    codes::E5001_UNSUPPORTED_TYPE,
                    "las operaciones sobre `list[T]` en código nativo requieren el runtime de arena (Fase 8)",
                )
                .with_label(span, "operación prevista para la Fase 8"),
            );
        }
        InstKind::TupleGet { .. } => {
            diagnostics.push(
                Diagnostic::error(
                    codes::E5001_UNSUPPORTED_TYPE,
                    "las operaciones sobre `tuple[...]` en código nativo requieren el runtime de arena (Fase 8)",
                )
                .with_label(span, "operación prevista para la Fase 8"),
            );
        }
        InstKind::CallBuiltin { builtin, .. } => match builtin {
            IrBuiltin::PrintInt
            | IrBuiltin::PrintFloat
            | IrBuiltin::PrintBool
            | IrBuiltin::IntFromFloat
            | IrBuiltin::FloatFromInt => {}
            IrBuiltin::PrintStr
            | IrBuiltin::LenStr
            | IrBuiltin::LenList
            | IrBuiltin::LenTuple
            | IrBuiltin::StrFromInt
            | IrBuiltin::StrFromFloat
            | IrBuiltin::StrFromBool
            | IrBuiltin::Input => {
                diagnostics.push(
                    Diagnostic::error(
                        codes::E5001_UNSUPPORTED_TYPE,
                        "este builtin requiere cadenas o colecciones del runtime nativo (Fase 8)",
                    )
                    .with_label(span, "builtin previsto para la Fase 8"),
                );
            }
        },
    }
}

fn unsupported_type_diag(ty: &IrType, span: Option<Span>, context: &str) -> Diagnostic {
    let diag = Diagnostic::error(
        codes::E5001_UNSUPPORTED_TYPE,
        format!(
            "el tipo `{ty}` ({context}) aún no está soportado por el backend nativo de la Fase 7"
        ),
    )
    .with_help(
        "la Fase 7 genera código máquina para `int`, `float`, `bool` y `None`; cadenas y colecciones llegan en la Fase 8",
    );
    match span {
        Some(s) => diag.with_label(s, format!("tipo `{ty}` pendiente de runtime (Fase 8)")),
        None => diag,
    }
}
