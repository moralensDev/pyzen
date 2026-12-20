//! AST + [`SemanticModel`] lowering into verified Pyzen [`IrModule`]s.

use std::collections::BTreeMap;

use pyzen_ast::{
    AssignTarget, BinaryOp, Block, BoolOp, CmpOp, Expr, ExprKind, Ident, Program, Stmt, StmtKind,
    TypeExpr, TypeExprKind, UnaryOp,
};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_sema::{Builtin, CheckedModule, SemanticModel, Type};
use pyzen_source::{SourceFile, Span};

use crate::ir::{
    BasicBlock, BlockId, ConstValue, FuncId, GlobalId, GlobalSlot, Inst, InstKind, IrBinOp,
    IrBuiltin, IrCmpDomain, IrCmpOp, IrFunction, IrModule, IrType, IrUnaryOp, LocalId, LocalSlot,
    TempId, Terminator,
};

struct LowerUnit<'a> {
    mod_id: &'a str,
    program: &'a Program,
    model: &'a SemanticModel,
    span_offset: usize,
}

fn qualify_symbol(mod_id: &str, name: &str) -> String {
    if mod_id.is_empty() {
        name.to_owned()
    } else {
        format!("{mod_id}::{name}")
    }
}

pub(crate) fn lower_program(
    program: &Program,
    model: &SemanticModel,
) -> Result<IrModule, Vec<Diagnostic>> {
    let units = [LowerUnit {
        mod_id: "",
        program,
        model,
        span_offset: 0,
    }];
    lower_units(&units)
}

pub(crate) fn lower_checked_modules(
    modules: &[CheckedModule],
) -> Result<(IrModule, SourceFile), Vec<Diagnostic>> {
    if modules.is_empty() {
        return Err(vec![Diagnostic::error(
            codes::E4001_INVALID_IR,
            "grafo de módulos vacío al construir IR",
        )]);
    }

    if modules.len() == 1 {
        let m = &modules[0];
        let units = [LowerUnit {
            mod_id: &m.id,
            program: &m.program,
            model: &m.model,
            span_offset: 0,
        }];
        let ir = lower_units(&units)?;
        return Ok((ir, m.source.clone()));
    }

    let entry_name = modules.iter().rfind(|m| m.is_entry).map_or_else(
        || modules[0].source.name().to_owned(),
        |m| m.source.name().to_owned(),
    );

    let mut bundle_text = String::new();
    let mut offsets = Vec::with_capacity(modules.len());
    for m in modules {
        let header = format!("# === módulo: {} ===\n", m.source.name());
        bundle_text.push_str(&header);
        offsets.push(bundle_text.len());
        bundle_text.push_str(m.source.text());
        if !bundle_text.ends_with('\n') {
            bundle_text.push('\n');
        }
    }

    let units: Vec<LowerUnit<'_>> = modules
        .iter()
        .zip(offsets)
        .map(|(m, span_offset)| LowerUnit {
            mod_id: &m.id,
            program: &m.program,
            model: &m.model,
            span_offset,
        })
        .collect();

    let ir = lower_units(&units)?;
    Ok((ir, SourceFile::new(entry_name, bundle_text)))
}

fn lower_units(units: &[LowerUnit<'_>]) -> Result<IrModule, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();

    // 1. Allocate module-level global variable slots in topological module order.
    let mut globals = Vec::new();
    let mut global_map = BTreeMap::new();
    for unit in units {
        for (name, sym) in &unit.model.module_vars {
            let qname = qualify_symbol(unit.mod_id, name);
            let Some(ir_ty) = convert_sema_type(&sym.ty) else {
                diagnostics.push(
                    Diagnostic::error(
                        codes::E4001_INVALID_IR,
                        format!("no se puede traducir variable global `{qname}` con tipo de error"),
                    )
                    .with_label(sym.decl_span, "tipo inválido para generación de IR"),
                );
                continue;
            };
            let id = GlobalId(u32::try_from(globals.len()).unwrap_or(u32::MAX));
            global_map.insert(qname.clone(), (id, ir_ty.clone()));
            globals.push(GlobalSlot {
                id,
                name: qname,
                ty: ir_ty,
            });
        }
    }

    // 2. Reserve FuncIds: FuncId(0) is `$module_init`, followed by functions in topological order.
    let entry_func = FuncId(0);
    let mut func_map = BTreeMap::new();
    let mut next_func_idx = 1u32;

    for unit in units {
        for stmt in &unit.program.statements {
            if let StmtKind::ClassDef { name, methods, .. } = &stmt.kind
                && let Some(info) = unit.model.classes.get(&name.name)
            {
                for method in methods {
                    let Some(sig) = info.methods.get(&method.name.name) else {
                        continue;
                    };
                    let qname = info.id.canonical_method_ir_name(&method.name.name);
                    let Some(ret_ir) = convert_sema_type(&sig.return_type) else {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::E4001_INVALID_IR,
                                format!("tipo de retorno inválido en el método `{qname}`"),
                            )
                            .with_label(method.name.span, "no traducible a IR"),
                        );
                        continue;
                    };
                    let mut param_tys = Vec::with_capacity(sig.params.len() + 1);
                    if method.has_self {
                        param_tys.push(IrType::Class(info.id.canonical_ir_name()));
                    }
                    for (_, pty) in &sig.params {
                        if let Some(irty) = convert_sema_type(pty) {
                            param_tys.push(irty);
                        }
                    }
                    let fid = FuncId(next_func_idx);
                    next_func_idx += 1;
                    func_map.insert(qname, (fid, param_tys, ret_ir));
                }
            }
        }

        for stmt in &unit.program.statements {
            if let StmtKind::FuncDef { name, .. } = &stmt.kind
                && let Some(sig) = unit.model.functions.get(&name.name)
            {
                let qname = qualify_symbol(unit.mod_id, &name.name);
                let Some(ret_ir) = convert_sema_type(&sig.return_type) else {
                    diagnostics.push(
                        Diagnostic::error(
                            codes::E4001_INVALID_IR,
                            format!("tipo de retorno inválido en `{qname}`"),
                        )
                        .with_label(name.span, "no traducible a IR"),
                    );
                    continue;
                };
                let mut param_tys = Vec::with_capacity(sig.params.len());
                for (_, pty) in &sig.params {
                    if let Some(irty) = convert_sema_type(pty) {
                        param_tys.push(irty);
                    }
                }
                let fid = FuncId(next_func_idx);
                next_func_idx += 1;
                func_map.insert(qname, (fid, param_tys, ret_ir));
            }
        }
    }

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let ctx = ModuleLowerCtx {
        global_map,
        func_map,
    };

    let mut functions = Vec::with_capacity(next_func_idx as usize);
    let last_unit = &units[units.len() - 1];

    // 3. Lower top-level executable statements of every module in topological dependency order
    //    into `fn0 @$module_init() -> unit`.
    let mut init_builder = FunctionBuilder::new(
        &ctx,
        last_unit.mod_id,
        last_unit.model,
        last_unit.span_offset,
        entry_func,
        "$module_init".to_owned(),
        IrType::Unit,
        last_unit.program.span,
        true,
    );
    for unit in units {
        init_builder.set_active_module(unit.mod_id, unit.model, unit.span_offset);
        for stmt in &unit.program.statements {
            if matches!(
                stmt.kind,
                StmtKind::FuncDef { .. }
                    | StmtKind::ClassDef { .. }
                    | StmtKind::Import { .. }
                    | StmtKind::FromImport { .. }
            ) {
                continue;
            }
            if init_builder.is_terminated() {
                break;
            }
            init_builder.lower_stmt(stmt);
        }
    }
    init_builder.set_active_module(last_unit.mod_id, last_unit.model, last_unit.span_offset);
    if !init_builder.is_terminated() {
        let unit_tmp = init_builder.emit_const(ConstValue::Unit, last_unit.program.span);
        init_builder.terminate(Terminator::Return(unit_tmp), last_unit.program.span);
    }
    functions.push(init_builder.finish(&mut diagnostics));

    // 4. Lower every user-defined function across all modules in FuncId order.
    for unit in units {
        for stmt in &unit.program.statements {
            if let StmtKind::FuncDef {
                name, params, body, ..
            } = &stmt.kind
            {
                let qname = qualify_symbol(unit.mod_id, &name.name);
                let Some((fid, param_tys, ret_ty)) = ctx.func_map.get(&qname).cloned() else {
                    continue;
                };
                let mut fn_builder = FunctionBuilder::new(
                    &ctx,
                    unit.mod_id,
                    unit.model,
                    unit.span_offset,
                    fid,
                    qname.clone(),
                    ret_ty.clone(),
                    stmt.span,
                    false,
                );

                // Register parameters and pre-allocate user locals from SemanticModel.
                for (param, pty) in params.iter().zip(param_tys.iter()) {
                    fn_builder.add_param(&param.name.name, pty.clone());
                }
                if let Some(locals_table) = unit.model.function_locals.get(&name.name) {
                    for (local_name, sym) in locals_table {
                        if !fn_builder.local_map.contains_key(local_name)
                            && let Some(lty) = convert_sema_type(&sym.ty)
                        {
                            fn_builder.get_or_alloc_user_local(local_name, lty);
                        }
                    }
                }

                fn_builder.lower_block(body);

                if !fn_builder.is_terminated() {
                    if ret_ty == IrType::Unit {
                        let unit_tmp = fn_builder.emit_const(ConstValue::Unit, body.span);
                        fn_builder.terminate(Terminator::Return(unit_tmp), body.span);
                    } else {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::E4003_MALFORMED_BLOCK,
                                format!(
                                    "bloque final sin terminador en función no unitaria `{qname}`"
                                ),
                            )
                            .with_label(name.span, "ruta sin `ret` al construir IR"),
                        );
                    }
                }

                functions.push(fn_builder.finish(&mut diagnostics));
            }
        }
    }

    // 5. Lower every class method as an ordinary IR function named `<Clase>.<metodo>`.
    for unit in units {
        for stmt in &unit.program.statements {
            let StmtKind::ClassDef { name, methods, .. } = &stmt.kind else {
                continue;
            };
            let Some(info) = unit.model.classes.get(&name.name) else {
                continue;
            };
            for method in methods {
                let qname = info.id.canonical_method_ir_name(&method.name.name);
                let Some((fid, param_tys, ret_ty)) = ctx.func_map.get(&qname).cloned() else {
                    continue;
                };
                let mut fn_builder = FunctionBuilder::new(
                    &ctx,
                    unit.mod_id,
                    unit.model,
                    unit.span_offset,
                    fid,
                    qname.clone(),
                    ret_ty.clone(),
                    method.span,
                    false,
                );

                let mut ty_iter = param_tys.iter();
                if method.has_self {
                    fn_builder.add_param("self", ty_iter.next().cloned().unwrap_or(IrType::Unit));
                }
                for param in &method.params {
                    fn_builder.add_param(
                        &param.name.name,
                        ty_iter.next().cloned().unwrap_or(IrType::Unit),
                    );
                }

                let locals_key = format!("{}.{}", name.name, method.name.name);
                if let Some(locals_table) = unit.model.method_locals.get(&locals_key) {
                    for (local_name, sym) in locals_table {
                        if !fn_builder.local_map.contains_key(local_name)
                            && let Some(lty) = convert_sema_type(&sym.ty)
                        {
                            fn_builder.get_or_alloc_user_local(local_name, lty);
                        }
                    }
                }

                fn_builder.lower_block(&method.body);

                if !fn_builder.is_terminated() {
                    if ret_ty == IrType::Unit {
                        let unit_tmp = fn_builder.emit_const(ConstValue::Unit, method.body.span);
                        fn_builder.terminate(Terminator::Return(unit_tmp), method.body.span);
                    } else {
                        diagnostics.push(
                            Diagnostic::error(
                                codes::E4003_MALFORMED_BLOCK,
                                format!(
                                    "bloque final sin terminador en método no unitario `{qname}`"
                                ),
                            )
                            .with_label(method.name.span, "ruta sin `ret` al construir IR"),
                        );
                    }
                }

                functions.push(fn_builder.finish(&mut diagnostics));
            }
        }
    }

    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    // FuncIds were reserved in registration order (methods first, then functions),
    // while functions are lowered grouped by kind; restore the `FuncId == index` invariant.
    functions.sort_by_key(|f| f.id.0);

    Ok(IrModule {
        globals,
        functions,
        entry_func,
    })
}

fn convert_sema_type(ty: &Type) -> Option<IrType> {
    match ty {
        Type::Int => Some(IrType::Int),
        Type::Float => Some(IrType::Float),
        Type::Bool => Some(IrType::Bool),
        Type::Str => Some(IrType::Str),
        Type::None => Some(IrType::Unit),
        Type::Range => Some(IrType::Range),
        Type::Class(id) => Some(IrType::Class(id.canonical_ir_name())),
        Type::List(inner) => Some(IrType::List(Box::new(convert_sema_type(inner)?))),
        Type::Tuple(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(convert_sema_type(item)?);
            }
            Some(IrType::Tuple(out))
        }
        Type::Error => None,
    }
}

fn resolve_ast_type(ty_expr: &TypeExpr) -> Option<IrType> {
    match &ty_expr.kind {
        TypeExprKind::None => Some(IrType::Unit),
        TypeExprKind::List(inner) => Some(IrType::List(Box::new(resolve_ast_type(inner)?))),
        TypeExprKind::Tuple(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(resolve_ast_type(item)?);
            }
            Some(IrType::Tuple(out))
        }
        TypeExprKind::Named(ident) => match ident.name.as_str() {
            "int" => Some(IrType::Int),
            "float" => Some(IrType::Float),
            "bool" => Some(IrType::Bool),
            "str" => Some(IrType::Str),
            "range" => Some(IrType::Range),
            _ => None,
        },
        TypeExprKind::Qualified(_) | TypeExprKind::Error => None,
    }
}

struct ModuleLowerCtx {
    global_map: BTreeMap<String, (GlobalId, IrType)>,
    func_map: BTreeMap<String, (FuncId, Vec<IrType>, IrType)>,
}

struct BlockInProgress {
    id: BlockId,
    instructions: Vec<Inst>,
    terminator: Option<(Terminator, Span)>,
}

struct LoopTargets {
    continue_target: BlockId,
    break_target: BlockId,
}

struct FunctionBuilder<'a> {
    ctx: &'a ModuleLowerCtx,
    active_mod_id: &'a str,
    active_model: &'a SemanticModel,
    span_offset: usize,
    id: FuncId,
    name: String,
    return_type: IrType,
    span: Span,
    is_module_init: bool,
    params: Vec<(LocalId, IrType)>,
    locals: Vec<LocalSlot>,
    local_map: BTreeMap<String, (LocalId, IrType)>,
    synth_counter: u32,
    temps: Vec<IrType>,
    blocks: Vec<BlockInProgress>,
    current_block: BlockId,
    loop_stack: Vec<LoopTargets>,
}

impl<'a> FunctionBuilder<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        ctx: &'a ModuleLowerCtx,
        active_mod_id: &'a str,
        active_model: &'a SemanticModel,
        span_offset: usize,
        id: FuncId,
        name: String,
        return_type: IrType,
        span: Span,
        is_module_init: bool,
    ) -> Self {
        let entry = BlockId(0);
        let shifted_span = Span::new(span.start() + span_offset, span.end() + span_offset);
        Self {
            ctx,
            active_mod_id,
            active_model,
            span_offset,
            id,
            name,
            return_type,
            span: shifted_span,
            is_module_init,
            params: Vec::new(),
            locals: Vec::new(),
            local_map: BTreeMap::new(),
            synth_counter: 0,
            temps: Vec::new(),
            blocks: vec![BlockInProgress {
                id: entry,
                instructions: Vec::new(),
                terminator: None,
            }],
            current_block: entry,
            loop_stack: Vec::new(),
        }
    }

    fn set_active_module(&mut self, mod_id: &'a str, model: &'a SemanticModel, span_offset: usize) {
        self.active_mod_id = mod_id;
        self.active_model = model;
        self.span_offset = span_offset;
    }

    const fn shift_span(&self, span: Span) -> Span {
        Span::new(
            span.start() + self.span_offset,
            span.end() + self.span_offset,
        )
    }

    fn add_param(&mut self, name: &str, ty: IrType) -> LocalId {
        let id = self.get_or_alloc_user_local(name, ty.clone());
        self.params.push((id, ty));
        id
    }

    fn get_or_alloc_user_local(&mut self, name: &str, ty: IrType) -> LocalId {
        if let Some((id, _)) = self.local_map.get(name) {
            return *id;
        }
        let id = LocalId(u32::try_from(self.locals.len()).unwrap_or(u32::MAX));
        self.locals.push(LocalSlot {
            id,
            name: name.to_owned(),
            ty: ty.clone(),
        });
        self.local_map.insert(name.to_owned(), (id, ty));
        id
    }

    fn alloc_synth_local(&mut self, prefix: &str, ty: IrType) -> LocalId {
        let idx = self.synth_counter;
        self.synth_counter += 1;
        let id = LocalId(u32::try_from(self.locals.len()).unwrap_or(u32::MAX));
        self.locals.push(LocalSlot {
            id,
            name: format!("${prefix}{idx}"),
            ty,
        });
        id
    }

    fn new_temp(&mut self, ty: IrType) -> TempId {
        let id = TempId(u32::try_from(self.temps.len()).unwrap_or(u32::MAX));
        self.temps.push(ty);
        id
    }

    fn new_block(&mut self) -> BlockId {
        let id = BlockId(u32::try_from(self.blocks.len()).unwrap_or(u32::MAX));
        self.blocks.push(BlockInProgress {
            id,
            instructions: Vec::new(),
            terminator: None,
        });
        id
    }

    fn switch_to(&mut self, block: BlockId) {
        self.current_block = block;
    }

    fn is_terminated(&self) -> bool {
        self.blocks
            .get(self.current_block.0 as usize)
            .is_none_or(|b| b.terminator.is_some())
    }

    fn emit(&mut self, kind: InstKind, span: Span) {
        let shifted = self.shift_span(span);
        if let Some(block) = self.blocks.get_mut(self.current_block.0 as usize)
            && block.terminator.is_none()
        {
            block.instructions.push(Inst {
                kind,
                span: shifted,
            });
        }
    }

    fn emit_const(&mut self, value: ConstValue, span: Span) -> TempId {
        let dst = self.new_temp(value.ty());
        self.emit(InstKind::Const { dst, value }, span);
        dst
    }

    fn terminate(&mut self, term: Terminator, span: Span) {
        let shifted = self.shift_span(span);
        if let Some(block) = self.blocks.get_mut(self.current_block.0 as usize)
            && block.terminator.is_none()
        {
            block.terminator = Some((term, shifted));
        }
    }

    fn finish(self, diagnostics: &mut Vec<Diagnostic>) -> IrFunction {
        let mut out_blocks = Vec::with_capacity(self.blocks.len());
        for b in self.blocks {
            let (terminator, terminator_span) = if let Some(pair) = b.terminator {
                pair
            } else {
                diagnostics.push(
                    Diagnostic::error(
                        codes::E4003_MALFORMED_BLOCK,
                        format!(
                            "bloque bb{} sin terminador al finalizar `{}`",
                            b.id.0, self.name
                        ),
                    )
                    .with_label(self.span, "bloque básico incompleto"),
                );
                (Terminator::Jump(BlockId(0)), self.span)
            };
            out_blocks.push(BasicBlock {
                id: b.id,
                instructions: b.instructions,
                terminator,
                terminator_span,
            });
        }

        IrFunction {
            id: self.id,
            name: self.name,
            params: self.params,
            locals: self.locals,
            temps: self.temps,
            return_type: self.return_type,
            blocks: out_blocks,
            entry: BlockId(0),
            span: self.span,
        }
    }

    fn lower_block(&mut self, block: &Block) {
        for stmt in &block.statements {
            if self.is_terminated() {
                break;
            }
            self.lower_stmt(stmt);
        }
    }

    fn lower_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::VarDecl { name, ty, value } => {
                let decl_ty = self
                    .lookup_target_type(&name.name)
                    .or_else(|| resolve_ast_type(ty))
                    .unwrap_or(IrType::Unit);
                if let Some(expr) = value {
                    let (val_tmp, _) = self.lower_expr(expr, Some(&decl_ty));
                    self.store_named_binding(&name.name, decl_ty, val_tmp, stmt.span);
                } else if !self.is_module_init {
                    self.get_or_alloc_user_local(&name.name, decl_ty);
                }
            }

            StmtKind::Assign { target, value } => match target {
                AssignTarget::Name(name) => {
                    let expected = self.lookup_target_type(&name.name);
                    let (val_tmp, val_ty) = self.lower_expr(value, expected.as_ref());
                    self.store_named_binding(&name.name, val_ty, val_tmp, stmt.span);
                }
                AssignTarget::Index { object, index, .. } => {
                    let (list_tmp, list_ty) = self.lower_expr(object, None);
                    let (idx_tmp, _) = self.lower_expr(index, Some(&IrType::Int));
                    let elem_expected = match &list_ty {
                        IrType::List(inner) => Some(inner.as_ref()),
                        _ => None,
                    };
                    let (val_tmp, _) = self.lower_expr(value, elem_expected);
                    self.emit(
                        InstKind::ListSet {
                            list: list_tmp,
                            index: idx_tmp,
                            value: val_tmp,
                        },
                        stmt.span,
                    );
                }
                AssignTarget::Attr { object, span, attr } => {
                    let Some(field) = self.active_model.resolved_field_sets.get(span).cloned()
                    else {
                        let _ = self.lower_expr(object, None);
                        let _ = self.lower_expr(value, None);
                        return;
                    };
                    let field_ty = convert_sema_type(&field.field_ty).unwrap_or(IrType::Unit);
                    let (obj_tmp, _) = self.lower_expr(object, None);
                    let (val_tmp, _) = self.lower_expr(value, Some(&field_ty));
                    self.emit(
                        InstKind::ObjectSet {
                            object: obj_tmp,
                            field: field.field_index,
                            value: val_tmp,
                            field_ty,
                        },
                        attr.span,
                    );
                }
            },

            StmtKind::Expr(expr) => {
                let _ = self.lower_expr(expr, None);
            }

            StmtKind::Return(value) => {
                let ret_ty = self.return_type.clone();
                let val_tmp = match value {
                    Some(expr) => self.lower_expr(expr, Some(&ret_ty)).0,
                    None => self.emit_const(ConstValue::Unit, stmt.span),
                };
                self.terminate(Terminator::Return(val_tmp), stmt.span);
            }

            StmtKind::Pass => {}

            StmtKind::Break => {
                if let Some(targets) = self.loop_stack.last() {
                    self.terminate(Terminator::Jump(targets.break_target), stmt.span);
                }
            }

            StmtKind::Continue => {
                if let Some(targets) = self.loop_stack.last() {
                    self.terminate(Terminator::Jump(targets.continue_target), stmt.span);
                }
            }

            StmtKind::If {
                branches,
                else_body,
            } => {
                let mut merge_bb: Option<BlockId> = None;

                for (idx, branch) in branches.iter().enumerate() {
                    let (cond_tmp, _) = self.lower_expr(&branch.condition, Some(&IrType::Bool));
                    let then_bb = self.new_block();
                    let has_more = idx + 1 < branches.len() || else_body.is_some();
                    let next_bb = if has_more {
                        self.new_block()
                    } else {
                        *merge_bb.get_or_insert_with(|| self.new_block())
                    };

                    self.terminate(
                        Terminator::Branch {
                            cond: cond_tmp,
                            then_block: then_bb,
                            else_block: next_bb,
                        },
                        branch.condition.span,
                    );

                    self.switch_to(then_bb);
                    self.lower_block(&branch.body);
                    if !self.is_terminated() {
                        let m_bb = *merge_bb.get_or_insert_with(|| self.new_block());
                        self.terminate(Terminator::Jump(m_bb), branch.body.span);
                    }

                    if has_more {
                        self.switch_to(next_bb);
                    }
                }

                if let Some(else_block) = else_body {
                    self.lower_block(else_block);
                    if !self.is_terminated() {
                        let m_bb = *merge_bb.get_or_insert_with(|| self.new_block());
                        self.terminate(Terminator::Jump(m_bb), else_block.span);
                    }
                }

                if let Some(m_bb) = merge_bb {
                    self.switch_to(m_bb);
                }
            }

            StmtKind::While { condition, body } => {
                let cond_bb = self.new_block();
                let body_bb = self.new_block();
                let exit_bb = self.new_block();

                self.terminate(Terminator::Jump(cond_bb), stmt.span);

                self.switch_to(cond_bb);
                let (cond_tmp, _) = self.lower_expr(condition, Some(&IrType::Bool));
                self.terminate(
                    Terminator::Branch {
                        cond: cond_tmp,
                        then_block: body_bb,
                        else_block: exit_bb,
                    },
                    condition.span,
                );

                self.loop_stack.push(LoopTargets {
                    continue_target: cond_bb,
                    break_target: exit_bb,
                });
                self.switch_to(body_bb);
                self.lower_block(body);
                if !self.is_terminated() {
                    self.terminate(Terminator::Jump(cond_bb), body.span);
                }
                self.loop_stack.pop();

                self.switch_to(exit_bb);
            }

            StmtKind::For { target, iter, body } => {
                self.lower_for_loop(target, iter, body, stmt.span);
            }

            StmtKind::FuncDef { .. }
            | StmtKind::ClassDef { .. }
            | StmtKind::Import { .. }
            | StmtKind::FromImport { .. } => {}
        }
    }

    fn lower_for_loop(&mut self, target: &Ident, iter: &Expr, body: &Block, span: Span) {
        let (iter_tmp, iter_ty) = self.lower_expr(iter, None);
        let iter_slot = self.alloc_synth_local("iter", iter_ty.clone());
        self.emit(
            InstKind::StoreLocal {
                local: iter_slot,
                src: iter_tmp,
            },
            iter.span,
        );

        let idx_slot = self.alloc_synth_local("idx", IrType::Int);
        let zero = self.emit_const(ConstValue::Int(0), span);
        self.emit(
            InstKind::StoreLocal {
                local: idx_slot,
                src: zero,
            },
            span,
        );

        let len_slot = self.alloc_synth_local("len", IrType::Int);
        let len_tmp = match &iter_ty {
            IrType::Range => {
                let r_reload = self.new_temp(IrType::Range);
                self.emit(
                    InstKind::LoadLocal {
                        dst: r_reload,
                        local: iter_slot,
                    },
                    iter.span,
                );
                let dst = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::RangeLen {
                        dst,
                        range: r_reload,
                    },
                    iter.span,
                );
                dst
            }
            IrType::List(_) => {
                let l_reload = self.new_temp(iter_ty.clone());
                self.emit(
                    InstKind::LoadLocal {
                        dst: l_reload,
                        local: iter_slot,
                    },
                    iter.span,
                );
                let dst = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::CallBuiltin {
                        dst,
                        builtin: IrBuiltin::LenList,
                        args: vec![l_reload],
                    },
                    iter.span,
                );
                dst
            }
            IrType::Tuple(elems) => {
                let count = i64::try_from(elems.len()).unwrap_or(0);
                self.emit_const(ConstValue::Int(count), iter.span)
            }
            _ => self.emit_const(ConstValue::Int(0), iter.span),
        };
        self.emit(
            InstKind::StoreLocal {
                local: len_slot,
                src: len_tmp,
            },
            iter.span,
        );

        let cond_bb = self.new_block();
        let fetch_bb = self.new_block();
        let body_bb = self.new_block();
        let latch_bb = self.new_block();
        let exit_bb = self.new_block();

        self.terminate(Terminator::Jump(cond_bb), span);

        // Header: `idx < len`
        self.switch_to(cond_bb);
        let cur_idx = self.new_temp(IrType::Int);
        self.emit(
            InstKind::LoadLocal {
                dst: cur_idx,
                local: idx_slot,
            },
            span,
        );
        let total_len = self.new_temp(IrType::Int);
        self.emit(
            InstKind::LoadLocal {
                dst: total_len,
                local: len_slot,
            },
            span,
        );
        let has_next = self.new_temp(IrType::Bool);
        self.emit(
            InstKind::Cmp {
                dst: has_next,
                op: IrCmpOp::Lt,
                domain: IrCmpDomain::Int,
                lhs: cur_idx,
                rhs: total_len,
            },
            span,
        );
        self.terminate(
            Terminator::Branch {
                cond: has_next,
                then_block: fetch_bb,
                else_block: exit_bb,
            },
            span,
        );

        // Fetch element and bind `target`
        self.switch_to(fetch_bb);
        match &iter_ty {
            IrType::Range => {
                let r_val = self.new_temp(IrType::Range);
                self.emit(
                    InstKind::LoadLocal {
                        dst: r_val,
                        local: iter_slot,
                    },
                    span,
                );
                let i_val = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::LoadLocal {
                        dst: i_val,
                        local: idx_slot,
                    },
                    span,
                );
                let elem = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::RangeGet {
                        dst: elem,
                        range: r_val,
                        index: i_val,
                    },
                    span,
                );
                self.store_named_binding(&target.name, IrType::Int, elem, target.span);
                self.terminate(Terminator::Jump(body_bb), span);
            }
            IrType::List(elem_ty) => {
                let l_val = self.new_temp(iter_ty.clone());
                self.emit(
                    InstKind::LoadLocal {
                        dst: l_val,
                        local: iter_slot,
                    },
                    span,
                );
                let i_val = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::LoadLocal {
                        dst: i_val,
                        local: idx_slot,
                    },
                    span,
                );
                let elem = self.new_temp((**elem_ty).clone());
                self.emit(
                    InstKind::ListGet {
                        dst: elem,
                        list: l_val,
                        index: i_val,
                    },
                    span,
                );
                self.store_named_binding(&target.name, (**elem_ty).clone(), elem, target.span);
                self.terminate(Terminator::Jump(body_bb), span);
            }
            IrType::Tuple(elems) => {
                let elem_ty = elems.first().cloned().unwrap_or(IrType::Unit);
                for field_idx in 0..elems.len() {
                    let extract_bb = self.new_block();
                    if field_idx + 1 < elems.len() {
                        let next_check_bb = self.new_block();
                        let i_val = self.new_temp(IrType::Int);
                        self.emit(
                            InstKind::LoadLocal {
                                dst: i_val,
                                local: idx_slot,
                            },
                            span,
                        );
                        let c_val = self.emit_const(
                            ConstValue::Int(i64::try_from(field_idx).unwrap_or(0)),
                            span,
                        );
                        let is_match = self.new_temp(IrType::Bool);
                        self.emit(
                            InstKind::Cmp {
                                dst: is_match,
                                op: IrCmpOp::Eq,
                                domain: IrCmpDomain::Int,
                                lhs: i_val,
                                rhs: c_val,
                            },
                            span,
                        );
                        self.terminate(
                            Terminator::Branch {
                                cond: is_match,
                                then_block: extract_bb,
                                else_block: next_check_bb,
                            },
                            span,
                        );
                        self.switch_to(extract_bb);
                        let t_val = self.new_temp(iter_ty.clone());
                        self.emit(
                            InstKind::LoadLocal {
                                dst: t_val,
                                local: iter_slot,
                            },
                            span,
                        );
                        let elem = self.new_temp(elem_ty.clone());
                        self.emit(
                            InstKind::TupleGet {
                                dst: elem,
                                tuple: t_val,
                                index: field_idx,
                            },
                            span,
                        );
                        self.store_named_binding(&target.name, elem_ty.clone(), elem, target.span);
                        self.terminate(Terminator::Jump(body_bb), span);
                        self.switch_to(next_check_bb);
                    } else {
                        self.terminate(Terminator::Jump(extract_bb), span);
                        self.switch_to(extract_bb);
                        let t_val = self.new_temp(iter_ty.clone());
                        self.emit(
                            InstKind::LoadLocal {
                                dst: t_val,
                                local: iter_slot,
                            },
                            span,
                        );
                        let elem = self.new_temp(elem_ty.clone());
                        self.emit(
                            InstKind::TupleGet {
                                dst: elem,
                                tuple: t_val,
                                index: field_idx,
                            },
                            span,
                        );
                        self.store_named_binding(&target.name, elem_ty.clone(), elem, target.span);
                        self.terminate(Terminator::Jump(body_bb), span);
                    }
                }
            }
            _ => {
                self.terminate(Terminator::Jump(exit_bb), span);
            }
        }

        // Loop body
        self.loop_stack.push(LoopTargets {
            continue_target: latch_bb,
            break_target: exit_bb,
        });
        self.switch_to(body_bb);
        self.lower_block(body);
        if !self.is_terminated() {
            self.terminate(Terminator::Jump(latch_bb), body.span);
        }
        self.loop_stack.pop();

        // Latch: `idx = idx + 1`
        self.switch_to(latch_bb);
        let prev_i = self.new_temp(IrType::Int);
        self.emit(
            InstKind::LoadLocal {
                dst: prev_i,
                local: idx_slot,
            },
            span,
        );
        let one = self.emit_const(ConstValue::Int(1), span);
        let next_i = self.new_temp(IrType::Int);
        self.emit(
            InstKind::Binary {
                dst: next_i,
                op: IrBinOp::AddInt,
                lhs: prev_i,
                rhs: one,
            },
            span,
        );
        self.emit(
            InstKind::StoreLocal {
                local: idx_slot,
                src: next_i,
            },
            span,
        );
        self.terminate(Terminator::Jump(cond_bb), span);

        self.switch_to(exit_bb);
    }

    fn lower_expr(&mut self, expr: &Expr, expected: Option<&IrType>) -> (TempId, IrType) {
        // Cross-module global variable read (`from m import CONST` or `m.CONST`).
        if let Some(qsym) = self.active_model.resolved_attrs.get(&expr.span)
            && let Some((gid, ty)) = self.ctx.global_map.get(&qsym.canonical_ir_name()).cloned()
        {
            let dst = self.new_temp(ty.clone());
            self.emit(InstKind::LoadGlobal { dst, global: gid }, expr.span);
            return (dst, ty);
        }

        match &expr.kind {
            ExprKind::Int(v) => (self.emit_const(ConstValue::Int(*v), expr.span), IrType::Int),
            ExprKind::Float(v) => (
                self.emit_const(ConstValue::Float(*v), expr.span),
                IrType::Float,
            ),
            ExprKind::Bool(v) => (
                self.emit_const(ConstValue::Bool(*v), expr.span),
                IrType::Bool,
            ),
            ExprKind::Str(s) => (
                self.emit_const(ConstValue::Str(s.clone()), expr.span),
                IrType::Str,
            ),
            ExprKind::None | ExprKind::Error => {
                (self.emit_const(ConstValue::Unit, expr.span), IrType::Unit)
            }

            ExprKind::Paren(inner) => self.lower_expr(inner, expected),

            ExprKind::Name(ident) => self.load_named_binding(&ident.name, expr.span),

            ExprKind::Attr { object, .. } => {
                if let Some(field) = self
                    .active_model
                    .resolved_field_gets
                    .get(&expr.span)
                    .cloned()
                {
                    let field_ty = convert_sema_type(&field.field_ty).unwrap_or(IrType::Unit);
                    let (obj_tmp, _) = self.lower_expr(object, None);
                    let dst = self.new_temp(field_ty.clone());
                    self.emit(
                        InstKind::ObjectGet {
                            dst,
                            object: obj_tmp,
                            field: field.field_index,
                            field_ty: field_ty.clone(),
                        },
                        expr.span,
                    );
                    return (dst, field_ty);
                }
                (self.emit_const(ConstValue::Unit, expr.span), IrType::Unit)
            }

            ExprKind::MethodCall { object, args, .. } => {
                if let Some(construction) = self
                    .active_model
                    .resolved_constructions
                    .get(&expr.span)
                    .cloned()
                {
                    return self.lower_construction(&construction, args, expr.span);
                }
                if let Some(mcall) = self
                    .active_model
                    .resolved_method_calls
                    .get(&expr.span)
                    .cloned()
                {
                    let key = mcall.class_id.canonical_method_ir_name(&mcall.method_name);
                    if let Some((fid, param_tys, ret_ty)) = self.ctx.func_map.get(&key).cloned() {
                        let (recv_tmp, _) = self.lower_expr(object, param_tys.first());
                        let mut arg_tmps = Vec::with_capacity(args.len() + 1);
                        arg_tmps.push(recv_tmp);
                        for (arg, expected) in args.iter().zip(param_tys.iter().skip(1)) {
                            arg_tmps.push(self.lower_expr(arg, Some(expected)).0);
                        }
                        let dst = self.new_temp(ret_ty.clone());
                        self.emit(
                            InstKind::Call {
                                dst,
                                func: fid,
                                args: arg_tmps,
                            },
                            expr.span,
                        );
                        return (dst, ret_ty);
                    }
                }
                if let Some(qsym) = self.active_model.resolved_calls.get(&expr.span).cloned()
                    && let Some((fid, param_tys, ret_ty)) =
                        self.ctx.func_map.get(&qsym.canonical_ir_name()).cloned()
                {
                    return self.emit_direct_user_call(fid, &param_tys, ret_ty, args, expr.span);
                }
                (self.emit_const(ConstValue::Unit, expr.span), IrType::Unit)
            }

            ExprKind::Unary { op, operand } => {
                let (src, src_ty) = self.lower_expr(operand, None);
                match (op, &src_ty) {
                    (UnaryOp::Pos, _) => (src, src_ty),
                    (UnaryOp::Neg, IrType::Int) => {
                        let dst = self.new_temp(IrType::Int);
                        self.emit(
                            InstKind::Unary {
                                dst,
                                op: IrUnaryOp::NegInt,
                                src,
                            },
                            expr.span,
                        );
                        (dst, IrType::Int)
                    }
                    (UnaryOp::Neg, IrType::Float) => {
                        let dst = self.new_temp(IrType::Float);
                        self.emit(
                            InstKind::Unary {
                                dst,
                                op: IrUnaryOp::NegFloat,
                                src,
                            },
                            expr.span,
                        );
                        (dst, IrType::Float)
                    }
                    (UnaryOp::Not, _) => {
                        let dst = self.new_temp(IrType::Bool);
                        self.emit(
                            InstKind::Unary {
                                dst,
                                op: IrUnaryOp::NotBool,
                                src,
                            },
                            expr.span,
                        );
                        (dst, IrType::Bool)
                    }
                    _ => (src, src_ty),
                }
            }

            ExprKind::Binary { left, op, right } => {
                let (lhs, lty) = self.lower_expr(left, None);
                let (rhs, _) = self.lower_expr(right, None);
                let (ir_op, out_ty) = match (op, &lty) {
                    (BinaryOp::Add, IrType::Int) => (IrBinOp::AddInt, IrType::Int),
                    (BinaryOp::Sub, IrType::Int) => (IrBinOp::SubInt, IrType::Int),
                    (BinaryOp::Mul, IrType::Int) => (IrBinOp::MulInt, IrType::Int),
                    (BinaryOp::Div, IrType::Int) => (IrBinOp::DivIntToFloat, IrType::Float),
                    (BinaryOp::FloorDiv, IrType::Int) => (IrBinOp::FloorDivInt, IrType::Int),
                    (BinaryOp::Mod, IrType::Int) => (IrBinOp::ModInt, IrType::Int),
                    (BinaryOp::Add, IrType::Float) => (IrBinOp::AddFloat, IrType::Float),
                    (BinaryOp::Sub, IrType::Float) => (IrBinOp::SubFloat, IrType::Float),
                    (BinaryOp::Mul, IrType::Float) => (IrBinOp::MulFloat, IrType::Float),
                    (BinaryOp::Div, IrType::Float) => (IrBinOp::DivFloat, IrType::Float),
                    (BinaryOp::FloorDiv, IrType::Float) => (IrBinOp::FloorDivFloat, IrType::Float),
                    (BinaryOp::Mod, IrType::Float) => (IrBinOp::ModFloat, IrType::Float),
                    (BinaryOp::Add, IrType::Str) => (IrBinOp::ConcatStr, IrType::Str),
                    _ => return (lhs, lty),
                };
                let dst = self.new_temp(out_ty.clone());
                self.emit(
                    InstKind::Binary {
                        dst,
                        op: ir_op,
                        lhs,
                        rhs,
                    },
                    expr.span,
                );
                (dst, out_ty)
            }

            ExprKind::BoolOp { left, op, right } => {
                let res_slot = self.alloc_synth_local("bool", IrType::Bool);
                let (lhs_tmp, _) = self.lower_expr(left, Some(&IrType::Bool));
                self.emit(
                    InstKind::StoreLocal {
                        local: res_slot,
                        src: lhs_tmp,
                    },
                    left.span,
                );

                let rhs_bb = self.new_block();
                let join_bb = self.new_block();

                let (then_block, else_block) = match op {
                    BoolOp::And => (rhs_bb, join_bb),
                    BoolOp::Or => (join_bb, rhs_bb),
                };
                self.terminate(
                    Terminator::Branch {
                        cond: lhs_tmp,
                        then_block,
                        else_block,
                    },
                    expr.span,
                );

                self.switch_to(rhs_bb);
                let (rhs_tmp, _) = self.lower_expr(right, Some(&IrType::Bool));
                self.emit(
                    InstKind::StoreLocal {
                        local: res_slot,
                        src: rhs_tmp,
                    },
                    right.span,
                );
                self.terminate(Terminator::Jump(join_bb), right.span);

                self.switch_to(join_bb);
                let dst = self.new_temp(IrType::Bool);
                self.emit(
                    InstKind::LoadLocal {
                        dst,
                        local: res_slot,
                    },
                    expr.span,
                );
                (dst, IrType::Bool)
            }

            ExprKind::Compare { left, op, right } => {
                let (lhs, lty) = self.lower_expr(left, None);
                let (rhs, _) = self.lower_expr(right, None);
                let ir_op = match op {
                    CmpOp::Eq => IrCmpOp::Eq,
                    CmpOp::NotEq => IrCmpOp::NotEq,
                    CmpOp::Lt => IrCmpOp::Lt,
                    CmpOp::LtEq => IrCmpOp::LtEq,
                    CmpOp::Gt => IrCmpOp::Gt,
                    CmpOp::GtEq => IrCmpOp::GtEq,
                };
                let domain = match lty {
                    IrType::Int => IrCmpDomain::Int,
                    IrType::Float => IrCmpDomain::Float,
                    IrType::Bool => IrCmpDomain::Bool,
                    IrType::Str => IrCmpDomain::Str,
                    _ => IrCmpDomain::Unit,
                };
                let dst = self.new_temp(IrType::Bool);
                self.emit(
                    InstKind::Cmp {
                        dst,
                        op: ir_op,
                        domain,
                        lhs,
                        rhs,
                    },
                    expr.span,
                );
                (dst, IrType::Bool)
            }

            ExprKind::Call { callee, args } => self.lower_call(callee, args, expr.span),

            ExprKind::Index { object, index } => {
                let (obj_tmp, obj_ty) = self.lower_expr(object, None);
                match obj_ty {
                    IrType::List(elem_ty) => {
                        let (idx_tmp, _) = self.lower_expr(index, Some(&IrType::Int));
                        let dst = self.new_temp((*elem_ty).clone());
                        self.emit(
                            InstKind::ListGet {
                                dst,
                                list: obj_tmp,
                                index: idx_tmp,
                            },
                            expr.span,
                        );
                        (dst, *elem_ty)
                    }
                    IrType::Tuple(elem_tys) => {
                        let field_idx = match index.kind {
                            ExprKind::Int(k) if k >= 0 => usize::try_from(k).unwrap_or(0),
                            _ => 0,
                        };
                        let field_ty = elem_tys.get(field_idx).cloned().unwrap_or(IrType::Unit);
                        let dst = self.new_temp(field_ty.clone());
                        self.emit(
                            InstKind::TupleGet {
                                dst,
                                tuple: obj_tmp,
                                index: field_idx,
                            },
                            expr.span,
                        );
                        (dst, field_ty)
                    }
                    other => (obj_tmp, other),
                }
            }

            ExprKind::List(items) => {
                let expected_elem = match expected {
                    Some(IrType::List(inner)) => Some(inner.as_ref()),
                    _ => None,
                };
                let mut elem_temps = Vec::with_capacity(items.len());
                let mut elem_ty = expected_elem.cloned();

                for item in items {
                    let (tmp, ity) = self.lower_expr(item, expected_elem);
                    if elem_ty.is_none() {
                        elem_ty = Some(ity);
                    }
                    elem_temps.push(tmp);
                }

                let resolved_elem = elem_ty.unwrap_or(IrType::Unit);
                let list_ty = IrType::List(Box::new(resolved_elem.clone()));
                let dst = self.new_temp(list_ty.clone());
                self.emit(
                    InstKind::MakeList {
                        dst,
                        elem_ty: resolved_elem,
                        elements: elem_temps,
                    },
                    expr.span,
                );
                (dst, list_ty)
            }

            ExprKind::Tuple(items) => {
                let expected_elems = match expected {
                    Some(IrType::Tuple(ts)) if ts.len() == items.len() => Some(ts.as_slice()),
                    _ => None,
                };
                let mut elem_temps = Vec::with_capacity(items.len());
                let mut elem_tys = Vec::with_capacity(items.len());

                for (idx, item) in items.iter().enumerate() {
                    let exp = expected_elems.and_then(|ts| ts.get(idx));
                    let (tmp, ity) = self.lower_expr(item, exp);
                    elem_temps.push(tmp);
                    elem_tys.push(ity);
                }

                let tup_ty = IrType::Tuple(elem_tys.clone());
                let dst = self.new_temp(tup_ty.clone());
                self.emit(
                    InstKind::MakeTuple {
                        dst,
                        elem_tys,
                        elements: elem_temps,
                    },
                    expr.span,
                );
                (dst, tup_ty)
            }
        }
    }

    fn lower_construction(
        &mut self,
        construction: &pyzen_sema::ResolvedConstruction,
        args: &[Expr],
        span: Span,
    ) -> (TempId, IrType) {
        let class_ty = IrType::Class(construction.class_id.canonical_ir_name());
        let field_tys: Vec<IrType> = construction
            .field_types
            .iter()
            .map(|ty| convert_sema_type(ty).unwrap_or(IrType::Unit))
            .collect();
        let obj_dst = self.new_temp(class_ty.clone());
        self.emit(
            InstKind::ObjectNew {
                dst: obj_dst,
                class: construction.class_id.canonical_ir_name(),
                field_tys,
            },
            span,
        );

        if construction.has_init {
            let key = construction.class_id.canonical_method_ir_name("__init__");
            if let Some((fid, param_tys, ret_ty)) = self.ctx.func_map.get(&key).cloned() {
                let mut arg_tmps = Vec::with_capacity(args.len() + 1);
                arg_tmps.push(obj_dst);
                for (arg, expected) in args.iter().zip(param_tys.iter().skip(1)) {
                    arg_tmps.push(self.lower_expr(arg, Some(expected)).0);
                }
                let dst = self.new_temp(ret_ty);
                self.emit(
                    InstKind::Call {
                        dst,
                        func: fid,
                        args: arg_tmps,
                    },
                    span,
                );
            }
        }
        (obj_dst, class_ty)
    }

    fn lower_call(&mut self, callee: &Ident, args: &[Expr], span: Span) -> (TempId, IrType) {
        if let Some(construction) = self.active_model.resolved_constructions.get(&span).cloned() {
            return self.lower_construction(&construction, args, span);
        }
        if let Some(qsym) = self.active_model.resolved_calls.get(&span).cloned()
            && let Some((fid, param_tys, ret_ty)) =
                self.ctx.func_map.get(&qsym.canonical_ir_name()).cloned()
        {
            return self.emit_direct_user_call(fid, &param_tys, ret_ty, args, span);
        }

        let local_fn_key = qualify_symbol(self.active_mod_id, &callee.name);
        if let Some((fid, param_tys, ret_ty)) = self.ctx.func_map.get(&local_fn_key).cloned() {
            return self.emit_direct_user_call(fid, &param_tys, ret_ty, args, span);
        }

        let Some(builtin) = Builtin::from_name(&callee.name) else {
            return (self.emit_const(ConstValue::Unit, span), IrType::Unit);
        };

        // Handle bidirectional expected types for `str_join`, `list_push`, and `list_concat`
        // so empty list literals like `list_concat(xs, [])` or `str_join([], ",")` lower with exact types!
        if builtin == Builtin::StrJoin {
            let list_str_ty = IrType::List(Box::new(IrType::Str));
            let (a0, _) = self.lower_expr(&args[0], Some(&list_str_ty));
            let (a1, _) = self.lower_expr(&args[1], Some(&IrType::Str));
            return self.emit_builtin_call(IrBuiltin::StrJoin, vec![a0, a1], IrType::Str, span);
        }
        if builtin == Builtin::ListPush {
            let (l_tmp, l_ty) = self.lower_expr(&args[0], None);
            let elem_expected = match &l_ty {
                IrType::List(inner) => Some(inner.as_ref()),
                _ => None,
            };
            let (v_tmp, _) = self.lower_expr(&args[1], elem_expected);
            return self.emit_builtin_call(
                IrBuiltin::ListPush,
                vec![l_tmp, v_tmp],
                IrType::Unit,
                span,
            );
        }
        if builtin == Builtin::ListConcat {
            let (a_tmp, a_ty) = self.lower_expr(&args[0], None);
            let (b_tmp, _) = self.lower_expr(&args[1], Some(&a_ty));
            return self.emit_builtin_call(IrBuiltin::ListConcat, vec![a_tmp, b_tmp], a_ty, span);
        }

        let evaluated: Vec<(TempId, IrType)> =
            args.iter().map(|a| self.lower_expr(a, None)).collect();

        match builtin {
            Builtin::Input => {
                self.emit_builtin_call(IrBuiltin::Input, Vec::new(), IrType::Str, span)
            }

            Builtin::Print | Builtin::Eprint => {
                let (arg_tmp, arg_ty) = evaluated[0].clone();
                let is_err = builtin == Builtin::Eprint;
                let op = match (is_err, arg_ty) {
                    (false, IrType::Int) => IrBuiltin::PrintInt,
                    (false, IrType::Float) => IrBuiltin::PrintFloat,
                    (false, IrType::Bool) => IrBuiltin::PrintBool,
                    (false, _) => IrBuiltin::PrintStr,
                    (true, IrType::Int) => IrBuiltin::EprintInt,
                    (true, IrType::Float) => IrBuiltin::EprintFloat,
                    (true, IrType::Bool) => IrBuiltin::EprintBool,
                    (true, _) => IrBuiltin::EprintStr,
                };
                self.emit_builtin_call(op, vec![arg_tmp], IrType::Unit, span)
            }

            Builtin::Len => {
                let (arg_tmp, arg_ty) = evaluated[0].clone();
                let op = match arg_ty {
                    IrType::Str => IrBuiltin::LenStr,
                    IrType::List(_) => IrBuiltin::LenList,
                    _ => IrBuiltin::LenTuple,
                };
                let dst = self.new_temp(IrType::Int);
                self.emit(
                    InstKind::CallBuiltin {
                        dst,
                        builtin: op,
                        args: vec![arg_tmp],
                    },
                    span,
                );
                (dst, IrType::Int)
            }

            Builtin::Range => {
                let (start, stop, step) = match evaluated.len() {
                    1 => {
                        let zero = self.emit_const(ConstValue::Int(0), span);
                        let one = self.emit_const(ConstValue::Int(1), span);
                        (zero, evaluated[0].0, one)
                    }
                    2 => {
                        let one = self.emit_const(ConstValue::Int(1), span);
                        (evaluated[0].0, evaluated[1].0, one)
                    }
                    _ => (evaluated[0].0, evaluated[1].0, evaluated[2].0),
                };
                let dst = self.new_temp(IrType::Range);
                self.emit(
                    InstKind::MakeRange {
                        dst,
                        start,
                        stop,
                        step,
                    },
                    span,
                );
                (dst, IrType::Range)
            }

            Builtin::Int => {
                let (arg_tmp, arg_ty) = evaluated[0].clone();
                if arg_ty == IrType::Int {
                    (arg_tmp, IrType::Int)
                } else {
                    let dst = self.new_temp(IrType::Int);
                    self.emit(
                        InstKind::CallBuiltin {
                            dst,
                            builtin: IrBuiltin::IntFromFloat,
                            args: vec![arg_tmp],
                        },
                        span,
                    );
                    (dst, IrType::Int)
                }
            }

            Builtin::Float => {
                let (arg_tmp, arg_ty) = evaluated[0].clone();
                if arg_ty == IrType::Float {
                    (arg_tmp, IrType::Float)
                } else {
                    let dst = self.new_temp(IrType::Float);
                    self.emit(
                        InstKind::CallBuiltin {
                            dst,
                            builtin: IrBuiltin::FloatFromInt,
                            args: vec![arg_tmp],
                        },
                        span,
                    );
                    (dst, IrType::Float)
                }
            }

            Builtin::Str => {
                let (arg_tmp, arg_ty) = evaluated[0].clone();
                let op = match arg_ty {
                    IrType::Str => return (arg_tmp, IrType::Str),
                    IrType::Int => IrBuiltin::StrFromInt,
                    IrType::Float => IrBuiltin::StrFromFloat,
                    _ => IrBuiltin::StrFromBool,
                };
                let dst = self.new_temp(IrType::Str);
                self.emit(
                    InstKind::CallBuiltin {
                        dst,
                        builtin: op,
                        args: vec![arg_tmp],
                    },
                    span,
                );
                (dst, IrType::Str)
            }

            Builtin::Bool => (self.emit_const(ConstValue::Bool(false), span), IrType::Bool),

            Builtin::ParseInt => {
                self.emit_builtin_call(IrBuiltin::ParseInt, vec![evaluated[0].0], IrType::Int, span)
            }
            Builtin::ParseFloat => self.emit_builtin_call(
                IrBuiltin::ParseFloat,
                vec![evaluated[0].0],
                IrType::Float,
                span,
            ),
            Builtin::Ord => {
                self.emit_builtin_call(IrBuiltin::Ord, vec![evaluated[0].0], IrType::Int, span)
            }
            Builtin::Chr => {
                self.emit_builtin_call(IrBuiltin::Chr, vec![evaluated[0].0], IrType::Str, span)
            }
            Builtin::StrTrim => {
                self.emit_builtin_call(IrBuiltin::StrTrim, vec![evaluated[0].0], IrType::Str, span)
            }
            Builtin::StrUpper => {
                self.emit_builtin_call(IrBuiltin::StrUpper, vec![evaluated[0].0], IrType::Str, span)
            }
            Builtin::StrLower => {
                self.emit_builtin_call(IrBuiltin::StrLower, vec![evaluated[0].0], IrType::Str, span)
            }
            Builtin::StrStartsWith => self.emit_builtin_call(
                IrBuiltin::StrStartsWith,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Bool,
                span,
            ),
            Builtin::StrEndsWith => self.emit_builtin_call(
                IrBuiltin::StrEndsWith,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Bool,
                span,
            ),
            Builtin::StrContains => self.emit_builtin_call(
                IrBuiltin::StrContains,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Bool,
                span,
            ),
            Builtin::StrFind => self.emit_builtin_call(
                IrBuiltin::StrFind,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Int,
                span,
            ),
            Builtin::StrReplace => self.emit_builtin_call(
                IrBuiltin::StrReplace,
                vec![evaluated[0].0, evaluated[1].0, evaluated[2].0],
                IrType::Str,
                span,
            ),
            Builtin::StrSlice => self.emit_builtin_call(
                IrBuiltin::StrSlice,
                vec![evaluated[0].0, evaluated[1].0, evaluated[2].0],
                IrType::Str,
                span,
            ),
            Builtin::StrSplit => self.emit_builtin_call(
                IrBuiltin::StrSplit,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::List(Box::new(IrType::Str)),
                span,
            ),
            Builtin::ListPop => {
                let elem_ty = match &evaluated[0].1 {
                    IrType::List(inner) => (**inner).clone(),
                    _ => IrType::Unit,
                };
                self.emit_builtin_call(IrBuiltin::ListPop, vec![evaluated[0].0], elem_ty, span)
            }
            Builtin::ListSlice => {
                let list_ty = evaluated[0].1.clone();
                self.emit_builtin_call(
                    IrBuiltin::ListSlice,
                    vec![evaluated[0].0, evaluated[1].0, evaluated[2].0],
                    list_ty,
                    span,
                )
            }
            Builtin::TupleToList => {
                let elem_ty = match &evaluated[0].1 {
                    IrType::Tuple(items) => items.first().cloned().unwrap_or(IrType::Unit),
                    _ => IrType::Unit,
                };
                self.emit_builtin_call(
                    IrBuiltin::TupleToList,
                    vec![evaluated[0].0],
                    IrType::List(Box::new(elem_ty)),
                    span,
                )
            }
            Builtin::Abs => {
                let (t0, ty0) = evaluated[0].clone();
                let op = if ty0 == IrType::Float {
                    IrBuiltin::AbsFloat
                } else {
                    IrBuiltin::AbsInt
                };
                self.emit_builtin_call(op, vec![t0], ty0, span)
            }
            Builtin::Min => {
                let ty = evaluated[0].1.clone();
                let op = if ty == IrType::Float {
                    IrBuiltin::MinFloat
                } else {
                    IrBuiltin::MinInt
                };
                self.emit_builtin_call(op, vec![evaluated[0].0, evaluated[1].0], ty, span)
            }
            Builtin::Max => {
                let ty = evaluated[0].1.clone();
                let op = if ty == IrType::Float {
                    IrBuiltin::MaxFloat
                } else {
                    IrBuiltin::MaxInt
                };
                self.emit_builtin_call(op, vec![evaluated[0].0, evaluated[1].0], ty, span)
            }
            Builtin::Sum => {
                let is_float =
                    matches!(&evaluated[0].1, IrType::List(inner) if **inner == IrType::Float);
                let (op, ret_ty) = if is_float {
                    (IrBuiltin::SumFloat, IrType::Float)
                } else {
                    (IrBuiltin::SumInt, IrType::Int)
                };
                self.emit_builtin_call(op, vec![evaluated[0].0], ret_ty, span)
            }
            Builtin::PowInt => self.emit_builtin_call(
                IrBuiltin::PowInt,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Int,
                span,
            ),
            Builtin::PowFloat => self.emit_builtin_call(
                IrBuiltin::PowFloat,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Float,
                span,
            ),
            Builtin::Sqrt => {
                self.emit_builtin_call(IrBuiltin::Sqrt, vec![evaluated[0].0], IrType::Float, span)
            }
            Builtin::Floor => {
                self.emit_builtin_call(IrBuiltin::Floor, vec![evaluated[0].0], IrType::Int, span)
            }
            Builtin::Ceil => {
                self.emit_builtin_call(IrBuiltin::Ceil, vec![evaluated[0].0], IrType::Int, span)
            }
            Builtin::Round => {
                self.emit_builtin_call(IrBuiltin::Round, vec![evaluated[0].0], IrType::Int, span)
            }
            Builtin::ClampInt => self.emit_builtin_call(
                IrBuiltin::ClampInt,
                vec![evaluated[0].0, evaluated[1].0, evaluated[2].0],
                IrType::Int,
                span,
            ),
            Builtin::ClampFloat => self.emit_builtin_call(
                IrBuiltin::ClampFloat,
                vec![evaluated[0].0, evaluated[1].0, evaluated[2].0],
                IrType::Float,
                span,
            ),
            Builtin::AssertTrue => self.emit_builtin_call(
                IrBuiltin::AssertTrue,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Unit,
                span,
            ),
            Builtin::Panic => {
                self.emit_builtin_call(IrBuiltin::Panic, vec![evaluated[0].0], IrType::Unit, span)
            }
            Builtin::ReadFile => {
                self.emit_builtin_call(IrBuiltin::ReadFile, vec![evaluated[0].0], IrType::Str, span)
            }
            Builtin::WriteFile => self.emit_builtin_call(
                IrBuiltin::WriteFile,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Unit,
                span,
            ),
            Builtin::AppendFile => self.emit_builtin_call(
                IrBuiltin::AppendFile,
                vec![evaluated[0].0, evaluated[1].0],
                IrType::Unit,
                span,
            ),
            Builtin::FileExists => self.emit_builtin_call(
                IrBuiltin::FileExists,
                vec![evaluated[0].0],
                IrType::Bool,
                span,
            ),
            Builtin::StrJoin | Builtin::ListPush | Builtin::ListConcat => {
                (self.emit_const(ConstValue::Unit, span), IrType::Unit)
            }
        }
    }

    fn emit_direct_user_call(
        &mut self,
        fid: FuncId,
        param_tys: &[IrType],
        ret_ty: IrType,
        args: &[Expr],
        span: Span,
    ) -> (TempId, IrType) {
        let mut arg_temps = Vec::with_capacity(args.len());
        for (idx, arg) in args.iter().enumerate() {
            let exp = param_tys.get(idx);
            let (tmp, _) = self.lower_expr(arg, exp);
            arg_temps.push(tmp);
        }
        let dst = self.new_temp(ret_ty.clone());
        self.emit(
            InstKind::Call {
                dst,
                func: fid,
                args: arg_temps,
            },
            span,
        );
        (dst, ret_ty)
    }

    fn emit_builtin_call(
        &mut self,
        builtin: IrBuiltin,
        args: Vec<TempId>,
        ret_ty: IrType,
        span: Span,
    ) -> (TempId, IrType) {
        let dst = self.new_temp(ret_ty.clone());
        self.emit(InstKind::CallBuiltin { dst, builtin, args }, span);
        (dst, ret_ty)
    }

    fn lookup_target_type(&self, name: &str) -> Option<IrType> {
        if self.is_module_init {
            let qname = qualify_symbol(self.active_mod_id, name);
            self.ctx.global_map.get(&qname).map(|(_, ty)| ty.clone())
        } else {
            self.local_map.get(name).map(|(_, ty)| ty.clone())
        }
    }

    fn store_named_binding(&mut self, name: &str, ty: IrType, src: TempId, span: Span) {
        if self.is_module_init {
            let qname = qualify_symbol(self.active_mod_id, name);
            if let Some(gid) = self.ctx.global_map.get(&qname).map(|(gid, _)| *gid) {
                self.emit(InstKind::StoreGlobal { global: gid, src }, span);
            }
        } else {
            let local = self.get_or_alloc_user_local(name, ty);
            self.emit(InstKind::StoreLocal { local, src }, span);
        }
    }

    fn load_named_binding(&mut self, name: &str, span: Span) -> (TempId, IrType) {
        if !self.is_module_init
            && let Some((lid, ty)) = self.local_map.get(name).cloned()
        {
            let dst = self.new_temp(ty.clone());
            self.emit(InstKind::LoadLocal { dst, local: lid }, span);
            return (dst, ty);
        }

        let qname = qualify_symbol(self.active_mod_id, name);
        if let Some((gid, ty)) = self.ctx.global_map.get(&qname).cloned() {
            let dst = self.new_temp(ty.clone());
            self.emit(InstKind::LoadGlobal { dst, global: gid }, span);
            return (dst, ty);
        }

        (self.emit_const(ConstValue::Unit, span), IrType::Unit)
    }
}
