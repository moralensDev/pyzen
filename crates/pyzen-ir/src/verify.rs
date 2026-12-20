//! Internal IR verifier ensuring structural, control-flow, and type invariants
//! prior to optimization or Cranelift code generation.

use std::collections::BTreeSet;

use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_source::Span;

use crate::ir::{
    BasicBlock, BlockId, InstKind, IrBinOp, IrBuiltin, IrCmpDomain, IrCmpOp, IrFunction, IrModule,
    IrType, IrUnaryOp, TempId, Terminator,
};

/// Verifies all functions, basic blocks, instructions, and types of `module`.
///
/// # Errors
///
/// Returns one or more structured diagnostics (`E4001`, `E4002`, `E4003`) if any
/// IR invariant is violated.
pub fn verify_module(module: &IrModule) -> Result<(), Vec<Diagnostic>> {
    let mut verifier = Verifier {
        module,
        diagnostics: Vec::new(),
    };
    verifier.run();

    if verifier.diagnostics.is_empty() {
        Ok(())
    } else {
        Err(verifier.diagnostics)
    }
}

struct Verifier<'a> {
    module: &'a IrModule,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Verifier<'a> {
    fn run(&mut self) {
        for (idx, global) in self.module.globals.iter().enumerate() {
            if global.id.0 as usize != idx {
                self.diagnostics.push(Diagnostic::error(
                    codes::E4001_INVALID_IR,
                    format!(
                        "ID de variable global desalineado: índice {idx} tiene @g{}",
                        global.id.0
                    ),
                ));
            }
        }

        let Some(entry_fn) = self.module.functions.get(self.module.entry_func.0 as usize) else {
            self.diagnostics.push(Diagnostic::error(
                codes::E4001_INVALID_IR,
                format!(
                    "función de entrada fn{} fuera de rango",
                    self.module.entry_func.0
                ),
            ));
            return;
        };

        if !entry_fn.params.is_empty() || entry_fn.return_type != IrType::Unit {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4002_IR_VERIFICATION_FAILED,
                    "la función de entrada del módulo debe tener firma `() -> unit`",
                )
                .with_label(entry_fn.span, "firma inválida en función de entrada"),
            );
        }

        for (idx, func) in self.module.functions.iter().enumerate() {
            if func.id.0 as usize != idx {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E4001_INVALID_IR,
                        format!(
                            "ID de función desalineado: índice {idx} tiene fn{}",
                            func.id.0
                        ),
                    )
                    .with_label(func.span, "identificador inconsistente"),
                );
            }
            self.verify_function(func);
        }
    }

    fn verify_function(&mut self, func: &IrFunction) {
        if func.blocks.is_empty() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4003_MALFORMED_BLOCK,
                    format!("la función `{}` no contiene bloques básicos", func.name),
                )
                .with_label(func.span, "CFG vacío"),
            );
            return;
        }

        if (func.entry.0 as usize) >= func.blocks.len() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4003_MALFORMED_BLOCK,
                    format!(
                        "bloque de entrada bb{} fuera de rango en `{}`",
                        func.entry.0, func.name
                    ),
                )
                .with_label(func.span, "entrada inválida"),
            );
        }

        for (idx, local) in func.locals.iter().enumerate() {
            if local.id.0 as usize != idx {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E4001_INVALID_IR,
                        format!(
                            "ID de local desalineado en `{}`: índice {idx} tiene $l{}",
                            func.name, local.id.0
                        ),
                    )
                    .with_label(func.span, "tabla de locales inconsistente"),
                );
            }
        }

        for (param_local, param_ty) in &func.params {
            match func.locals.get(param_local.0 as usize) {
                None => {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!(
                                "parámetro $l{} fuera de rango en `{}`",
                                param_local.0, func.name
                            ),
                        )
                        .with_label(func.span, "parámetro sin slot local"),
                    );
                }
                Some(slot) if &slot.ty != param_ty => {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!(
                                "tipo de parámetro $l{} (`{param_ty}`) no coincide con slot local (`{}`)",
                                param_local.0, slot.ty
                            ),
                        )
                        .with_label(func.span, "inconsistencia de tipo en parámetro"),
                    );
                }
                Some(_) => {}
            }
        }

        // Each temporary across a function must be defined at most once, and only
        // read after its definition within the same basic block.
        let mut defined_in_func = BTreeSet::new();

        for (b_idx, block) in func.blocks.iter().enumerate() {
            if block.id.0 as usize != b_idx {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E4003_MALFORMED_BLOCK,
                        format!(
                            "ID de bloque básico desalineado en `{}`: índice {b_idx} tiene bb{}",
                            func.name, block.id.0
                        ),
                    )
                    .with_label(block.terminator_span, "numeración de bloque inválida"),
                );
            }
            self.verify_block(func, block, &mut defined_in_func);
        }
    }

    fn verify_block(
        &mut self,
        func: &IrFunction,
        block: &BasicBlock,
        defined_in_func: &mut BTreeSet<TempId>,
    ) {
        let mut defined_in_block = BTreeSet::new();

        for inst in &block.instructions {
            self.verify_inst(
                func,
                &inst.kind,
                inst.span,
                defined_in_func,
                &mut defined_in_block,
            );
        }

        match &block.terminator {
            Terminator::Jump(target) => {
                self.check_block_target(func, *target, block.terminator_span);
            }
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                if let Some(cond_ty) =
                    self.use_temp(func, *cond, &defined_in_block, block.terminator_span)
                    && cond_ty != &IrType::Bool
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!(
                                "condición de `br` en `{}` debe ser `bool`, es `{cond_ty}`",
                                func.name
                            ),
                        )
                        .with_label(block.terminator_span, "terminador `br` mal tipado"),
                    );
                }
                self.check_block_target(func, *then_block, block.terminator_span);
                self.check_block_target(func, *else_block, block.terminator_span);
            }
            Terminator::Return(val) => {
                if let Some(val_ty) =
                    self.use_temp(func, *val, &defined_in_block, block.terminator_span)
                    && val_ty != &func.return_type
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!(
                                "`ret` en `{}` devuelve `{val_ty}`, se esperaba `{}`",
                                func.name, func.return_type
                            ),
                        )
                        .with_label(block.terminator_span, "tipo de retorno IR incompatible"),
                    );
                }
            }
        }
    }

    fn verify_inst(
        &mut self,
        func: &IrFunction,
        kind: &InstKind,
        span: Span,
        defined_in_func: &mut BTreeSet<TempId>,
        defined_in_block: &mut BTreeSet<TempId>,
    ) {
        match kind {
            InstKind::Const { dst, value } => {
                self.def_temp(
                    func,
                    *dst,
                    &value.ty(),
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::LoadLocal { dst, local } => {
                let Some(slot) = func.locals.get(local.0 as usize) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("load_local referencia $l{} inexistente", local.0),
                        )
                        .with_label(span, "slot local fuera de rango"),
                    );
                    return;
                };
                self.def_temp(
                    func,
                    *dst,
                    &slot.ty,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::StoreLocal { local, src } => {
                let Some(slot) = func.locals.get(local.0 as usize) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("store_local referencia $l{} inexistente", local.0),
                        )
                        .with_label(span, "slot local fuera de rango"),
                    );
                    return;
                };
                if let Some(src_ty) = self.use_temp(func, *src, defined_in_block, span) {
                    self.expect_eq_ty(src_ty, &slot.ty, "store_local", span);
                }
            }

            InstKind::LoadGlobal { dst, global } => {
                let Some(slot) = self.module.globals.get(global.0 as usize) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("load_global referencia @g{} inexistente", global.0),
                        )
                        .with_label(span, "slot global fuera de rango"),
                    );
                    return;
                };
                self.def_temp(
                    func,
                    *dst,
                    &slot.ty,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::StoreGlobal { global, src } => {
                let Some(slot) = self.module.globals.get(global.0 as usize) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("store_global referencia @g{} inexistente", global.0),
                        )
                        .with_label(span, "slot global fuera de rango"),
                    );
                    return;
                };
                if let Some(src_ty) = self.use_temp(func, *src, defined_in_block, span) {
                    self.expect_eq_ty(src_ty, &slot.ty, "store_global", span);
                }
            }

            InstKind::Unary { dst, op, src } => {
                let expected = match op {
                    IrUnaryOp::NegInt => IrType::Int,
                    IrUnaryOp::NegFloat => IrType::Float,
                    IrUnaryOp::NotBool => IrType::Bool,
                };
                if let Some(src_ty) = self.use_temp(func, *src, defined_in_block, span) {
                    self.expect_eq_ty(src_ty, &expected, "operación unaria IR", span);
                }
                self.def_temp(
                    func,
                    *dst,
                    &expected,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::Binary { dst, op, lhs, rhs } => {
                let (operand_ty, result_ty) = match op {
                    IrBinOp::AddInt
                    | IrBinOp::SubInt
                    | IrBinOp::MulInt
                    | IrBinOp::FloorDivInt
                    | IrBinOp::ModInt => (IrType::Int, IrType::Int),
                    IrBinOp::DivIntToFloat => (IrType::Int, IrType::Float),
                    IrBinOp::AddFloat
                    | IrBinOp::SubFloat
                    | IrBinOp::MulFloat
                    | IrBinOp::DivFloat
                    | IrBinOp::FloorDivFloat
                    | IrBinOp::ModFloat => (IrType::Float, IrType::Float),
                    IrBinOp::ConcatStr => (IrType::Str, IrType::Str),
                };
                if let Some(lty) = self.use_temp(func, *lhs, defined_in_block, span) {
                    self.expect_eq_ty(lty, &operand_ty, "operando izquierdo binario IR", span);
                }
                if let Some(rty) = self.use_temp(func, *rhs, defined_in_block, span) {
                    self.expect_eq_ty(rty, &operand_ty, "operando derecho binario IR", span);
                }
                self.def_temp(
                    func,
                    *dst,
                    &result_ty,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::Cmp {
                dst,
                op,
                domain,
                lhs,
                rhs,
            } => {
                let dom_ty = match domain {
                    IrCmpDomain::Int => IrType::Int,
                    IrCmpDomain::Float => IrType::Float,
                    IrCmpDomain::Bool => IrType::Bool,
                    IrCmpDomain::Str => IrType::Str,
                    IrCmpDomain::Unit => IrType::Unit,
                };
                if matches!(domain, IrCmpDomain::Bool | IrCmpDomain::Unit)
                    && !matches!(op, IrCmpOp::Eq | IrCmpOp::NotEq)
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            "comparación de orden no válida sobre `bool` o `unit` en IR",
                        )
                        .with_label(span, "operador de comparación IR inválido"),
                    );
                }
                if let Some(lty) = self.use_temp(func, *lhs, defined_in_block, span) {
                    self.expect_eq_ty(lty, &dom_ty, "comparación izquierda IR", span);
                }
                if let Some(rty) = self.use_temp(func, *rhs, defined_in_block, span) {
                    self.expect_eq_ty(rty, &dom_ty, "comparación derecha IR", span);
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Bool,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::MakeList {
                dst,
                elem_ty,
                elements,
            } => {
                for elem in elements {
                    if let Some(ety) = self.use_temp(func, *elem, defined_in_block, span) {
                        self.expect_eq_ty(ety, elem_ty, "make_list", span);
                    }
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::List(Box::new(elem_ty.clone())),
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::MakeTuple {
                dst,
                elem_tys,
                elements,
            } => {
                if elem_tys.len() != elements.len() {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            "aridad inconsistente en `make_tuple`",
                        )
                        .with_label(span, "longitudes distintas"),
                    );
                }
                for (elem, expected_ty) in elements.iter().zip(elem_tys.iter()) {
                    if let Some(ety) = self.use_temp(func, *elem, defined_in_block, span) {
                        self.expect_eq_ty(ety, expected_ty, "make_tuple", span);
                    }
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Tuple(elem_tys.clone()),
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::MakeRange {
                dst,
                start,
                stop,
                step,
            } => {
                for operand in [start, stop, step] {
                    if let Some(oty) = self.use_temp(func, *operand, defined_in_block, span) {
                        self.expect_eq_ty(oty, &IrType::Int, "make_range", span);
                    }
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Range,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::RangeLen { dst, range } => {
                if let Some(rty) = self.use_temp(func, *range, defined_in_block, span) {
                    self.expect_eq_ty(rty, &IrType::Range, "range_len", span);
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Int,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::RangeGet { dst, range, index } => {
                if let Some(rty) = self.use_temp(func, *range, defined_in_block, span) {
                    self.expect_eq_ty(rty, &IrType::Range, "range_get", span);
                }
                if let Some(ity) = self.use_temp(func, *index, defined_in_block, span) {
                    self.expect_eq_ty(ity, &IrType::Int, "range_get index", span);
                }
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Int,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::ListGet { dst, list, index } => {
                let elem_ty = match self.use_temp(func, *list, defined_in_block, span) {
                    Some(IrType::List(inner)) => Some((**inner).clone()),
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`list_get` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "operando no es lista"),
                        );
                        None
                    }
                    None => None,
                };
                if let Some(ity) = self.use_temp(func, *index, defined_in_block, span) {
                    self.expect_eq_ty(ity, &IrType::Int, "list_get index", span);
                }
                if let Some(ety) = elem_ty {
                    self.def_temp(func, *dst, &ety, span, defined_in_func, defined_in_block);
                }
            }

            InstKind::ListSet { list, index, value } => {
                let elem_ty = match self.use_temp(func, *list, defined_in_block, span) {
                    Some(IrType::List(inner)) => Some((**inner).clone()),
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`list_set` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "destino no es lista"),
                        );
                        None
                    }
                    None => None,
                };
                if let Some(ity) = self.use_temp(func, *index, defined_in_block, span) {
                    self.expect_eq_ty(ity, &IrType::Int, "list_set index", span);
                }
                if let (Some(vty), Some(ety)) =
                    (self.use_temp(func, *value, defined_in_block, span), elem_ty)
                {
                    self.expect_eq_ty(vty, &ety, "list_set value", span);
                }
            }

            InstKind::TupleGet { dst, tuple, index } => {
                let field_ty = match self.use_temp(func, *tuple, defined_in_block, span) {
                    Some(IrType::Tuple(fields)) => match fields.get(*index) {
                        Some(fty) => Some(fty.clone()),
                        None => {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E4002_IR_VERIFICATION_FAILED,
                                    format!(
                                        "`tuple_get` índice {index} fuera de rango ({})",
                                        fields.len()
                                    ),
                                )
                                .with_label(span, "campo de tupla inexistente"),
                            );
                            None
                        }
                    },
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`tuple_get` requiere `tuple[...]`, recibió `{other}`"),
                            )
                            .with_label(span, "operando no es tupla"),
                        );
                        None
                    }
                    None => None,
                };
                if let Some(fty) = field_ty {
                    self.def_temp(func, *dst, &fty, span, defined_in_func, defined_in_block);
                }
            }

            InstKind::ObjectNew {
                dst,
                class,
                field_tys,
            } => {
                let _ = field_tys;
                self.def_temp(
                    func,
                    *dst,
                    &IrType::Class(class.clone()),
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::ObjectGet {
                dst,
                object,
                field,
                field_ty,
            } => {
                let _ = field;
                match self.use_temp(func, *object, defined_in_block, span) {
                    Some(IrType::Class(_)) => {}
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`object_get` requiere una instancia de clase, recibió `{other}`"),
                            )
                            .with_label(span, "operando no es objeto"),
                        );
                    }
                    None => {}
                }
                self.def_temp(
                    func,
                    *dst,
                    field_ty,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::ObjectSet {
                object,
                field,
                value,
                field_ty,
            } => {
                let _ = field;
                match self.use_temp(func, *object, defined_in_block, span) {
                    Some(IrType::Class(_)) => {}
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`object_set` requiere una instancia de clase, recibió `{other}`"),
                            )
                            .with_label(span, "destino no es objeto"),
                        );
                    }
                    None => {}
                }
                if let Some(vty) = self.use_temp(func, *value, defined_in_block, span) {
                    self.expect_eq_ty(vty, field_ty, "object_set value", span);
                }
            }

            InstKind::Call {
                dst,
                func: callee_id,
                args,
            } => {
                let Some(callee) = self.module.functions.get(callee_id.0 as usize) else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("llamada a función fn{} inexistente", callee_id.0),
                        )
                        .with_label(span, "función destino fuera de rango"),
                    );
                    return;
                };

                if args.len() != callee.params.len() {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!(
                                "aridad inválida en `call fn{}`: esperaba {}, recibió {}",
                                callee_id.0,
                                callee.params.len(),
                                args.len()
                            ),
                        )
                        .with_label(span, "aridad IR incorrecta"),
                    );
                }

                for (arg_temp, (_, param_ty)) in args.iter().zip(callee.params.iter()) {
                    if let Some(aty) = self.use_temp(func, *arg_temp, defined_in_block, span) {
                        self.expect_eq_ty(aty, param_ty, "argumento de call IR", span);
                    }
                }

                self.def_temp(
                    func,
                    *dst,
                    &callee.return_type,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }

            InstKind::CallBuiltin { dst, builtin, args } => {
                let expected_ret =
                    self.verify_builtin_args(func, *builtin, args, defined_in_block, span);
                self.def_temp(
                    func,
                    *dst,
                    &expected_ret,
                    span,
                    defined_in_func,
                    defined_in_block,
                );
            }
        }
    }

    fn verify_builtin_args(
        &mut self,
        func: &IrFunction,
        builtin: IrBuiltin,
        args: &[TempId],
        defined_in_block: &BTreeSet<TempId>,
        span: Span,
    ) -> IrType {
        let arg_tys: Vec<Option<&IrType>> = args
            .iter()
            .map(|a| self.use_temp(func, *a, defined_in_block, span))
            .collect();

        let op_name = builtin.mnemonic();
        match builtin {
            IrBuiltin::Input => {
                self.expect_arity(args.len(), 0, op_name, span);
                IrType::Str
            }
            IrBuiltin::PrintInt | IrBuiltin::EprintInt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Int], op_name, span);
                IrType::Unit
            }
            IrBuiltin::PrintFloat | IrBuiltin::EprintFloat => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Float], op_name, span);
                IrType::Unit
            }
            IrBuiltin::PrintBool | IrBuiltin::EprintBool => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Bool], op_name, span);
                IrType::Unit
            }
            IrBuiltin::PrintStr | IrBuiltin::EprintStr | IrBuiltin::Panic => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str], op_name, span);
                IrType::Unit
            }
            IrBuiltin::LenStr | IrBuiltin::ParseInt | IrBuiltin::Ord => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str], op_name, span);
                IrType::Int
            }
            IrBuiltin::ParseFloat => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str], op_name, span);
                IrType::Float
            }
            IrBuiltin::FileExists => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str], op_name, span);
                IrType::Bool
            }
            IrBuiltin::Chr | IrBuiltin::StrFromInt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Int], op_name, span);
                IrType::Str
            }
            IrBuiltin::StrTrim
            | IrBuiltin::StrUpper
            | IrBuiltin::StrLower
            | IrBuiltin::ReadFile => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str], op_name, span);
                IrType::Str
            }
            IrBuiltin::StrStartsWith | IrBuiltin::StrEndsWith | IrBuiltin::StrContains => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str, IrType::Str], op_name, span);
                IrType::Bool
            }
            IrBuiltin::StrFind => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str, IrType::Str], op_name, span);
                IrType::Int
            }
            IrBuiltin::StrReplace => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::Str, IrType::Str, IrType::Str],
                    op_name,
                    span,
                );
                IrType::Str
            }
            IrBuiltin::StrSlice => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::Str, IrType::Int, IrType::Int],
                    op_name,
                    span,
                );
                IrType::Str
            }
            IrBuiltin::StrSplit => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str, IrType::Str], op_name, span);
                IrType::List(Box::new(IrType::Str))
            }
            IrBuiltin::StrJoin => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::List(Box::new(IrType::Str)), IrType::Str],
                    op_name,
                    span,
                );
                IrType::Str
            }
            IrBuiltin::WriteFile | IrBuiltin::AppendFile => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Str, IrType::Str], op_name, span);
                IrType::Unit
            }
            IrBuiltin::AssertTrue => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Bool, IrType::Str], op_name, span);
                IrType::Unit
            }
            IrBuiltin::LenList => {
                self.expect_arity(args.len(), 1, op_name, span);
                if let Some(Some(ty)) = arg_tys.first()
                    && !matches!(ty, IrType::List(_))
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!("`{op_name}` requiere `list[T]`, recibió `{ty}`"),
                        )
                        .with_label(span, "argumento inválido"),
                    );
                }
                IrType::Int
            }
            IrBuiltin::LenTuple => {
                self.expect_arity(args.len(), 1, op_name, span);
                if let Some(Some(ty)) = arg_tys.first()
                    && !matches!(ty, IrType::Tuple(_))
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E4002_IR_VERIFICATION_FAILED,
                            format!("`{op_name}` requiere `tuple[...]`, recibió `{ty}`"),
                        )
                        .with_label(span, "argumento inválido"),
                    );
                }
                IrType::Int
            }
            IrBuiltin::ListPush => {
                self.expect_arity(args.len(), 2, op_name, span);
                if let (Some(Some(l_ty)), Some(Some(v_ty))) = (arg_tys.first(), arg_tys.get(1)) {
                    match l_ty {
                        IrType::List(elem) => self.expect_eq_ty(v_ty, elem, op_name, span),
                        other => self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`{op_name}` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "argumento inválido"),
                        ),
                    }
                }
                IrType::Unit
            }
            IrBuiltin::ListPop => {
                self.expect_arity(args.len(), 1, op_name, span);
                match arg_tys.first().and_then(|t| *t) {
                    Some(IrType::List(elem)) => (**elem).clone(),
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`{op_name}` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "argumento inválido"),
                        );
                        IrType::Unit
                    }
                    None => IrType::Unit,
                }
            }
            IrBuiltin::ListConcat => {
                self.expect_arity(args.len(), 2, op_name, span);
                match (
                    arg_tys.first().and_then(|t| *t),
                    arg_tys.get(1).and_then(|t| *t),
                ) {
                    (Some(a @ IrType::List(_)), Some(b)) => {
                        self.expect_eq_ty(b, a, op_name, span);
                        a.clone()
                    }
                    (Some(other), _) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`{op_name}` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "argumento inválido"),
                        );
                        IrType::Unit
                    }
                    _ => IrType::Unit,
                }
            }
            IrBuiltin::ListSlice => {
                self.expect_arity(args.len(), 3, op_name, span);
                if let Some(Some(t1)) = arg_tys.get(1) {
                    self.expect_eq_ty(t1, &IrType::Int, op_name, span);
                }
                if let Some(Some(t2)) = arg_tys.get(2) {
                    self.expect_eq_ty(t2, &IrType::Int, op_name, span);
                }
                match arg_tys.first().and_then(|t| *t) {
                    Some(l @ IrType::List(_)) => l.clone(),
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!("`{op_name}` requiere `list[T]`, recibió `{other}`"),
                            )
                            .with_label(span, "argumento inválido"),
                        );
                        IrType::Unit
                    }
                    None => IrType::Unit,
                }
            }
            IrBuiltin::TupleToList => {
                self.expect_arity(args.len(), 1, op_name, span);
                match arg_tys.first().and_then(|t| *t) {
                    Some(IrType::Tuple(elems)) if !elems.is_empty() => {
                        let first = &elems[0];
                        for e in elems.iter().skip(1) {
                            self.expect_eq_ty(e, first, op_name, span);
                        }
                        IrType::List(Box::new(first.clone()))
                    }
                    Some(other) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E4002_IR_VERIFICATION_FAILED,
                                format!(
                                    "`{op_name}` requiere tupla homogénea no vacía, recibió `{other}`"
                                ),
                            )
                            .with_label(span, "argumento inválido"),
                        );
                        IrType::Unit
                    }
                    None => IrType::Unit,
                }
            }
            IrBuiltin::IntFromFloat | IrBuiltin::Floor | IrBuiltin::Ceil | IrBuiltin::Round => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Float], op_name, span);
                IrType::Int
            }
            IrBuiltin::FloatFromInt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Int], op_name, span);
                IrType::Float
            }
            IrBuiltin::StrFromFloat => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Float], op_name, span);
                IrType::Str
            }
            IrBuiltin::StrFromBool => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Bool], op_name, span);
                IrType::Str
            }
            IrBuiltin::AbsInt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Int], op_name, span);
                IrType::Int
            }
            IrBuiltin::AbsFloat | IrBuiltin::Sqrt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Float], op_name, span);
                IrType::Float
            }
            IrBuiltin::MinInt | IrBuiltin::MaxInt | IrBuiltin::PowInt => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Int, IrType::Int], op_name, span);
                IrType::Int
            }
            IrBuiltin::MinFloat | IrBuiltin::MaxFloat | IrBuiltin::PowFloat => {
                self.expect_fixed_builtin(&arg_tys, &[IrType::Float, IrType::Float], op_name, span);
                IrType::Float
            }
            IrBuiltin::SumInt => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::List(Box::new(IrType::Int))],
                    op_name,
                    span,
                );
                IrType::Int
            }
            IrBuiltin::SumFloat => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::List(Box::new(IrType::Float))],
                    op_name,
                    span,
                );
                IrType::Float
            }
            IrBuiltin::ClampInt => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::Int, IrType::Int, IrType::Int],
                    op_name,
                    span,
                );
                IrType::Int
            }
            IrBuiltin::ClampFloat => {
                self.expect_fixed_builtin(
                    &arg_tys,
                    &[IrType::Float, IrType::Float, IrType::Float],
                    op_name,
                    span,
                );
                IrType::Float
            }
        }
    }

    fn expect_fixed_builtin(
        &mut self,
        arg_tys: &[Option<&IrType>],
        expected: &[IrType],
        op: &str,
        span: Span,
    ) {
        self.expect_arity(arg_tys.len(), expected.len(), op, span);
        for (actual_opt, exp) in arg_tys.iter().zip(expected.iter()) {
            if let Some(actual) = actual_opt {
                self.expect_eq_ty(actual, exp, op, span);
            }
        }
    }

    fn expect_arity(&mut self, actual: usize, expected: usize, op: &str, span: Span) {
        if actual != expected {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4002_IR_VERIFICATION_FAILED,
                    format!("`{op}` espera {expected} argumento(s), recibió {actual}"),
                )
                .with_label(span, "aridad de builtin IR incorrecta"),
            );
        }
    }

    fn check_block_target(&mut self, func: &IrFunction, target: BlockId, span: Span) {
        if (target.0 as usize) >= func.blocks.len() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4003_MALFORMED_BLOCK,
                    format!(
                        "salto a bloque inexistente bb{} en función `{}`",
                        target.0, func.name
                    ),
                )
                .with_label(span, "destino de salto fuera de rango"),
            );
        }
    }

    fn def_temp(
        &mut self,
        func: &IrFunction,
        dst: TempId,
        expected_ty: &IrType,
        span: Span,
        defined_in_func: &mut BTreeSet<TempId>,
        defined_in_block: &mut BTreeSet<TempId>,
    ) {
        let Some(declared_ty) = func.temps.get(dst.0 as usize) else {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4001_INVALID_IR,
                    format!("temporal %{} fuera de rango en `{}`", dst.0, func.name),
                )
                .with_label(span, "definición de temporal inválida"),
            );
            return;
        };

        if !defined_in_func.insert(dst) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4001_INVALID_IR,
                    format!(
                        "temporal %{} definido más de una vez en `{}`",
                        dst.0, func.name
                    ),
                )
                .with_label(span, "violación de asignación única de temporal"),
            );
        }

        defined_in_block.insert(dst);
        self.expect_eq_ty(declared_ty, expected_ty, "definición de temporal", span);
    }

    fn use_temp<'b>(
        &mut self,
        func: &'b IrFunction,
        temp: TempId,
        defined_in_block: &BTreeSet<TempId>,
        span: Span,
    ) -> Option<&'b IrType> {
        let Some(ty) = func.temps.get(temp.0 as usize) else {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4001_INVALID_IR,
                    format!(
                        "uso de temporal %{} fuera de rango en `{}`",
                        temp.0, func.name
                    ),
                )
                .with_label(span, "temporal inexistente"),
            );
            return None;
        };

        if !defined_in_block.contains(&temp) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4002_IR_VERIFICATION_FAILED,
                    format!(
                        "uso de temporal %{} no definido previamente en el mismo bloque básico de `{}`",
                        temp.0, func.name
                    ),
                )
                .with_label(span, "temporal usado antes de definirse o desde otro bloque"),
            );
            return None;
        }

        Some(ty)
    }

    fn expect_eq_ty(&mut self, actual: &IrType, expected: &IrType, context: &str, span: Span) {
        if actual != expected {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E4002_IR_VERIFICATION_FAILED,
                    format!(
                        "error de tipos en IR ({context}): se esperaba `{expected}`, se encontró `{actual}`"
                    ),
                )
                .with_label(span, "tipos incompatibles en instrucción IR"),
            );
        }
    }
}
