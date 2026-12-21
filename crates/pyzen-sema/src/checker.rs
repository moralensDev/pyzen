//! Two-pass static type checker, scope resolver, and control-flow analyzer.

use std::collections::{BTreeMap, BTreeSet};

use pyzen_ast::{
    AssignTarget, BinaryOp, Block, CmpOp, Expr, ExprKind, FieldDecl, Ident, ImportItem, MethodDef,
    Param, Program, Stmt, StmtKind, TypeExpr, TypeExprKind, UnaryOp,
};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_source::Span;

use crate::types::{
    Builtin, ClassFieldInfo, ClassId, ClassInfo, FuncSig, QualifiedSymbol, ResolvedConstruction,
    ResolvedFieldAccess, ResolvedMethodCall, SemanticModel, Type, VarSymbol,
};

#[derive(Clone, Debug)]
struct FlowState {
    assigned: BTreeSet<String>,
    reachable: bool,
}

impl FlowState {
    fn new() -> Self {
        Self {
            assigned: BTreeSet::new(),
            reachable: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AssignContext {
    AssignOrDecl,
    Argument,
    Return,
}

#[derive(Clone, Debug)]
struct TopLevelCallSite {
    callee: String,
    span: Span,
    assigned_globals: BTreeSet<String>,
}

struct FunctionCtx {
    name: String,
    return_type: Type,
    locals: BTreeMap<String, VarSymbol>,
    precollected_locals: BTreeSet<String>,
    direct_global_reads: BTreeSet<String>,
    direct_calls: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct ImportedFunc {
    module: String,
    original_name: String,
    sig: FuncSig,
    import_span: Span,
}

#[derive(Clone, Debug)]
struct ImportedVar {
    module: String,
    original_name: String,
    ty: Type,
    import_span: Span,
}

#[derive(Clone, Debug)]
struct ImportedClass {
    info: ClassInfo,
    import_span: Span,
}

/// Context active while checking a method body inside `class`.
#[derive(Clone, Debug)]
struct MethodCtx {
    class_id: ClassId,
    is_init: bool,
}

pub(crate) struct Checker<'a> {
    diagnostics: Vec<Diagnostic>,
    external_modules: Option<&'a BTreeMap<String, SemanticModel>>,
    suppressed_missing_modules: Option<&'a BTreeSet<String>>,
    import_id_remap: Option<&'a BTreeMap<String, String>>,
    imported_module_aliases: BTreeMap<String, (String, Span)>,
    imported_package_roots: BTreeMap<String, Span>,
    imported_funcs: BTreeMap<String, ImportedFunc>,
    imported_vars: BTreeMap<String, ImportedVar>,
    imported_classes: BTreeMap<String, ImportedClass>,
    resolved_calls: BTreeMap<Span, QualifiedSymbol>,
    resolved_attrs: BTreeMap<Span, QualifiedSymbol>,
    resolved_constructions: BTreeMap<Span, ResolvedConstruction>,
    resolved_method_calls: BTreeMap<Span, ResolvedMethodCall>,
    resolved_field_gets: BTreeMap<Span, ResolvedFieldAccess>,
    resolved_field_sets: BTreeMap<Span, ResolvedFieldAccess>,
    classes: BTreeMap<String, ClassInfo>,
    functions: BTreeMap<String, FuncSig>,
    duplicate_func_spans: BTreeSet<Span>,
    module_vars: BTreeMap<String, VarSymbol>,
    module_end_assigned: BTreeSet<String>,
    unassigned_globals_reported: BTreeSet<String>,
    function_locals: BTreeMap<String, BTreeMap<String, VarSymbol>>,
    method_locals: BTreeMap<String, BTreeMap<String, VarSymbol>>,
    func_global_reads: BTreeMap<String, BTreeSet<String>>,
    func_calls: BTreeMap<String, BTreeSet<String>>,
    top_level_calls: Vec<TopLevelCallSite>,
    current_fn: Option<FunctionCtx>,
    current_method: Option<MethodCtx>,
    current_module_id: String,
    loop_depth: usize,
}

impl<'a> Checker<'a> {
    pub(crate) fn new(initial_diagnostics: Vec<Diagnostic>) -> Self {
        Self::with_imports(initial_diagnostics, None, None, None, String::new())
    }

    pub(crate) fn with_imports(
        initial_diagnostics: Vec<Diagnostic>,
        external_modules: Option<&'a BTreeMap<String, SemanticModel>>,
        suppressed_missing_modules: Option<&'a BTreeSet<String>>,
        import_id_remap: Option<&'a BTreeMap<String, String>>,
        current_module_id: String,
    ) -> Self {
        Self {
            diagnostics: initial_diagnostics,
            external_modules,
            suppressed_missing_modules,
            import_id_remap,
            imported_module_aliases: BTreeMap::new(),
            imported_package_roots: BTreeMap::new(),
            imported_funcs: BTreeMap::new(),
            imported_vars: BTreeMap::new(),
            imported_classes: BTreeMap::new(),
            resolved_calls: BTreeMap::new(),
            resolved_attrs: BTreeMap::new(),
            resolved_constructions: BTreeMap::new(),
            resolved_method_calls: BTreeMap::new(),
            resolved_field_gets: BTreeMap::new(),
            resolved_field_sets: BTreeMap::new(),
            classes: BTreeMap::new(),
            functions: BTreeMap::new(),
            duplicate_func_spans: BTreeSet::new(),
            module_vars: BTreeMap::new(),
            module_end_assigned: BTreeSet::new(),
            unassigned_globals_reported: BTreeSet::new(),
            function_locals: BTreeMap::new(),
            method_locals: BTreeMap::new(),
            func_global_reads: BTreeMap::new(),
            func_calls: BTreeMap::new(),
            top_level_calls: Vec::new(),
            current_fn: None,
            current_method: None,
            current_module_id,
            loop_depth: 0,
        }
    }

    pub(crate) fn check_program(mut self, program: &Program) -> (SemanticModel, Vec<Diagnostic>) {
        // Pass 0: Process all top-level `import` and `from ... import ...` bindings first.
        for stmt in &program.statements {
            match &stmt.kind {
                StmtKind::Import { module, alias } => {
                    self.collect_import(module, alias.as_ref(), stmt.span);
                }
                StmtKind::FromImport { module, items } => {
                    self.collect_from_import(module, items, stmt.span);
                }
                _ => {}
            }
        }

        // Pass 1a: Reserve all top-level class names so fields/methods and functions can
        // reference classes declared later in the module (mutually recursive types included).
        for stmt in &program.statements {
            if let StmtKind::ClassDef { name, .. } = &stmt.kind {
                self.reserve_class_name(name);
            }
        }

        // Pass 1b: Resolve every class schema (fields, __init__, methods) before bodies.
        for stmt in &program.statements {
            if let StmtKind::ClassDef {
                name,
                fields,
                methods,
            } = &stmt.kind
            {
                self.collect_class_schema(name, fields, methods);
            }
        }

        // Pass 1c: Collect all top-level function signatures so forward references work.
        for stmt in &program.statements {
            if let StmtKind::FuncDef {
                name,
                params,
                return_type,
                ..
            } = &stmt.kind
            {
                self.collect_func_sig(name, params, return_type);
            }
        }

        // Pass 2: Check top-level executable statements in order, populating `module_vars`
        // and recording snapshots of assigned globals at every top-level function call.
        let mut module_flow = FlowState::new();
        let mut warned_unreachable = false;
        for stmt in &program.statements {
            if matches!(
                stmt.kind,
                StmtKind::FuncDef { .. }
                    | StmtKind::ClassDef { .. }
                    | StmtKind::Import { .. }
                    | StmtKind::FromImport { .. }
            ) {
                continue;
            }
            if !module_flow.reachable && !warned_unreachable {
                self.emit_unreachable(stmt.span);
                warned_unreachable = true;
            }
            self.check_stmt(stmt, &mut module_flow);
        }
        self.module_end_assigned = module_flow.assigned;

        // Pass 3: Check function bodies against function signatures and module variables.
        for stmt in &program.statements {
            if let StmtKind::FuncDef {
                name, params, body, ..
            } = &stmt.kind
            {
                if self.duplicate_func_spans.contains(&name.span) {
                    continue;
                }
                self.check_func_body(name, params, body);
            }
        }

        // Pass 3b: Check class method bodies (`self`, fields, methods) after all schemas exist.
        for stmt in &program.statements {
            if let StmtKind::ClassDef { name, methods, .. } = &stmt.kind {
                let Some(info) = self.classes.get(&name.name).cloned() else {
                    continue;
                };
                for method in methods {
                    self.check_method_body(&info, method);
                }
            }
        }

        // Pass 4: Verify transitive global reads for top-level calls so no call reads
        // a module variable before its definite assignment in top-level execution order.
        self.verify_top_level_global_reads();

        let model = SemanticModel {
            module_vars: self.module_vars,
            functions: self.functions,
            function_locals: self.function_locals,
            classes: self.classes,
            method_locals: self.method_locals,
            resolved_calls: self.resolved_calls,
            resolved_attrs: self.resolved_attrs,
            resolved_constructions: self.resolved_constructions,
            resolved_method_calls: self.resolved_method_calls,
            resolved_field_gets: self.resolved_field_gets,
            resolved_field_sets: self.resolved_field_sets,
        };
        (model, self.diagnostics)
    }

    fn canonical_import_id(&self, raw_mod_path: &str) -> String {
        self.import_id_remap
            .and_then(|m| m.get(raw_mod_path))
            .cloned()
            .unwrap_or_else(|| raw_mod_path.to_owned())
    }

    fn collect_import(&mut self, module: &[Ident], alias: Option<&Ident>, stmt_span: Span) {
        let raw_mod_path = join_module_idents(module);
        let canonical_id = self.canonical_import_id(&raw_mod_path);
        let Some(target_ok) =
            self.ensure_imported_module_loaded(&raw_mod_path, &canonical_id, stmt_span)
        else {
            return;
        };
        let _ = target_ok;

        if let Some(al) = alias {
            if let Some(prev_span) = self.existing_top_level_binding(&al.name) {
                self.emit_duplicate_binding(&al.name, al.span, prev_span);
                return;
            }
            self.imported_module_aliases
                .insert(al.name.clone(), (canonical_id, al.span));
        } else if module.len() == 1 {
            let id = &module[0];
            if let Some(prev_span) = self.existing_top_level_binding(&id.name) {
                self.emit_duplicate_binding(&id.name, id.span, prev_span);
                return;
            }
            self.imported_module_aliases
                .insert(id.name.clone(), (canonical_id, id.span));
        } else {
            // Dotted `import pkg.sub` without `as`: allow `pkg.sub.member` and reserve root `pkg`
            // against colliding functions/variables/direct aliases while allowing sibling `import pkg.other`!
            let root = &module[0];
            if let Some(prev_span) = self.existing_non_package_top_binding(&root.name) {
                self.emit_duplicate_binding(&root.name, root.span, prev_span);
                return;
            }
            self.imported_package_roots
                .entry(root.name.clone())
                .or_insert(root.span);
            self.imported_module_aliases
                .insert(raw_mod_path, (canonical_id, stmt_span));
        }
    }

    fn collect_from_import(&mut self, module: &[Ident], items: &[ImportItem], stmt_span: Span) {
        let raw_mod_path = join_module_idents(module);
        let canonical_id = self.canonical_import_id(&raw_mod_path);
        let Some(target_model) = self
            .ensure_imported_module_loaded(&raw_mod_path, &canonical_id, stmt_span)
            .cloned()
        else {
            return;
        };

        for item in items {
            let orig_name = &item.name.name;
            let bind_ident = item.alias.as_ref().unwrap_or(&item.name);

            if let Some(prev_span) = self.existing_top_level_binding(&bind_ident.name) {
                self.emit_duplicate_binding(&bind_ident.name, bind_ident.span, prev_span);
                continue;
            }

            let exists_in_target = target_model.functions.contains_key(orig_name)
                || target_model.module_vars.contains_key(orig_name)
                || target_model.classes.contains_key(orig_name);

            if orig_name.starts_with('_') && exists_in_target {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2011_PRIVATE_SYMBOL,
                        format!("el símbolo `{orig_name}` del módulo `{raw_mod_path}` es privado"),
                    )
                    .with_label(
                        item.name.span,
                        "los símbolos con prefijo `_` no son visibles fuera de su módulo",
                    ),
                );
                continue;
            }

            if let Some(sig) = target_model.functions.get(orig_name) {
                self.imported_funcs.insert(
                    bind_ident.name.clone(),
                    ImportedFunc {
                        module: canonical_id.clone(),
                        original_name: orig_name.clone(),
                        sig: sig.clone(),
                        import_span: bind_ident.span,
                    },
                );
            } else if let Some(var) = target_model.module_vars.get(orig_name) {
                self.imported_vars.insert(
                    bind_ident.name.clone(),
                    ImportedVar {
                        module: canonical_id.clone(),
                        original_name: orig_name.clone(),
                        ty: var.ty.clone(),
                        import_span: bind_ident.span,
                    },
                );
            } else if let Some(class) = target_model.classes.get(orig_name) {
                self.imported_classes.insert(
                    bind_ident.name.clone(),
                    ImportedClass {
                        info: class.clone(),
                        import_span: bind_ident.span,
                    },
                );
            } else {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2001_UNDEFINED_NAME,
                        format!(
                            "el módulo `{raw_mod_path}` no exporta ningún símbolo llamado `{orig_name}`"
                        ),
                    )
                    .with_label(item.name.span, "símbolo inexistente en el módulo importado"),
                );
            }
        }
    }

    fn ensure_imported_module_loaded(
        &mut self,
        raw_mod_path: &str,
        canonical_id: &str,
        span: Span,
    ) -> Option<&'a SemanticModel> {
        if let Some(ext) = self.external_modules
            && let Some(model) = ext.get(canonical_id)
        {
            return Some(model);
        }
        let already_reported = self
            .suppressed_missing_modules
            .is_some_and(|s| s.contains(raw_mod_path));
        if !already_reported {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2009_MODULE_NOT_FOUND,
                    format!("no se encontró el módulo `{raw_mod_path}`"),
                )
                .with_label(span, "módulo inexistente o fuera de las rutas del proyecto"),
            );
        }
        None
    }

    fn existing_non_package_top_binding(&self, name: &str) -> Option<Span> {
        self.module_vars
            .get(name)
            .map(|v| v.decl_span)
            .or_else(|| self.functions.get(name).map(|f| f.name_span))
            .or_else(|| self.classes.get(name).map(|c| c.name_span))
            .or_else(|| self.imported_funcs.get(name).map(|f| f.import_span))
            .or_else(|| self.imported_vars.get(name).map(|v| v.import_span))
            .or_else(|| self.imported_classes.get(name).map(|c| c.import_span))
            .or_else(|| self.imported_module_aliases.get(name).map(|(_, sp)| *sp))
    }

    fn existing_top_level_binding(&self, name: &str) -> Option<Span> {
        self.existing_non_package_top_binding(name)
            .or_else(|| self.imported_package_roots.get(name).copied())
    }

    fn emit_duplicate_binding(&mut self, name: &str, span: Span, prev_span: Span) {
        self.diagnostics.push(
            Diagnostic::error(
                codes::E2002_DUPLICATE_DEFINITION,
                format!("el nombre `{name}` ya está definido o importado en este módulo"),
            )
            .with_label(span, "definición duplicada")
            .with_secondary_label(prev_span, "declarado o importado previamente aquí"),
        );
    }

    fn collect_func_sig(&mut self, name: &Ident, params: &[Param], return_type: &TypeExpr) {
        if let Some(prev_span) = self.existing_top_level_binding(&name.name) {
            self.duplicate_func_spans.insert(name.span);
            self.emit_duplicate_binding(&name.name, name.span, prev_span);
            return;
        }

        let mut seen_params: BTreeMap<String, Span> = BTreeMap::new();
        let mut resolved_params = Vec::with_capacity(params.len());

        for param in params {
            let param_ty = self.resolve_type(&param.ty);
            if let Some(&prev_span) = seen_params.get(&param.name.name) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2002_DUPLICATE_DEFINITION,
                        format!(
                            "parámetro duplicado `{}` en la función `{}`",
                            param.name.name, name.name
                        ),
                    )
                    .with_label(param.name.span, "parámetro repetido")
                    .with_secondary_label(prev_span, "declarado previamente aquí"),
                );
            } else {
                seen_params.insert(param.name.name.clone(), param.name.span);
                resolved_params.push((param.name.name.clone(), param_ty));
            }
        }

        let ret_ty = self.resolve_type(return_type);
        self.functions.insert(
            name.name.clone(),
            FuncSig {
                name: name.name.clone(),
                params: resolved_params,
                return_type: ret_ty,
                name_span: name.span,
            },
        );
    }

    fn check_func_body(&mut self, name: &Ident, params: &[Param], body: &Block) {
        let Some(sig) = self.functions.get(&name.name).cloned() else {
            return;
        };

        let mut precollected_locals = BTreeSet::new();
        for (p_name, _) in &sig.params {
            precollected_locals.insert(p_name.clone());
        }
        collect_assigned_names_in_block(body, &mut precollected_locals);

        let mut locals = BTreeMap::new();
        let mut flow = FlowState::new();

        for param in params {
            if locals.contains_key(&param.name.name) {
                continue;
            }
            let ty = sig
                .params
                .iter()
                .find(|(p_name, _)| p_name == &param.name.name)
                .map_or(Type::Error, |(_, ty)| ty.clone());
            locals.insert(
                param.name.name.clone(),
                VarSymbol {
                    ty,
                    decl_span: param.name.span,
                },
            );
            flow.assigned.insert(param.name.name.clone());
        }

        self.current_fn = Some(FunctionCtx {
            name: name.name.clone(),
            return_type: sig.return_type.clone(),
            locals,
            precollected_locals,
            direct_global_reads: BTreeSet::new(),
            direct_calls: BTreeSet::new(),
        });

        let saved_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        self.check_block(body, &mut flow);
        self.loop_depth = saved_loop_depth;

        if sig.return_type != Type::None && !sig.return_type.contains_error() && flow.reachable {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2007_MISSING_RETURN,
                    format!(
                        "la función `{}` debe devolver un valor de tipo `{}` en todas las rutas",
                        name.name, sig.return_type
                    ),
                )
                .with_label(name.span, "existe al menos una ruta sin `return`"),
            );
        }

        if let Some(ctx) = self.current_fn.take() {
            self.func_global_reads
                .insert(ctx.name.clone(), ctx.direct_global_reads);
            self.func_calls.insert(ctx.name.clone(), ctx.direct_calls);
            self.function_locals.insert(ctx.name, ctx.locals);
        }
    }

    fn reserve_class_name(&mut self, name: &Ident) {
        if let Some(prev_span) = self.existing_top_level_binding(&name.name) {
            self.emit_duplicate_binding(&name.name, name.span, prev_span);
            return;
        }
        self.classes.insert(
            name.name.clone(),
            ClassInfo {
                id: ClassId {
                    module: self.current_module_id.clone(),
                    name: name.name.clone(),
                },
                fields: Vec::new(),
                field_indices: BTreeMap::new(),
                has_init: false,
                init_params: Vec::new(),
                methods: BTreeMap::new(),
                name_span: name.span,
            },
        );
    }

    #[allow(clippy::too_many_lines)]
    fn collect_class_schema(&mut self, name: &Ident, fields: &[FieldDecl], methods: &[MethodDef]) {
        let Some(placeholder) = self.classes.get(&name.name) else {
            return;
        };
        if placeholder.name_span != name.span {
            return; // Duplicate class already reported in pass 1a.
        }

        let class_id = ClassId {
            module: self.current_module_id.clone(),
            name: name.name.clone(),
        };

        let mut resolved_fields = Vec::with_capacity(fields.len());
        let mut field_indices = BTreeMap::new();
        let mut seen_fields: BTreeMap<String, Span> = BTreeMap::new();

        for field in fields {
            if let Some(&prev) = seen_fields.get(&field.name.name) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2002_DUPLICATE_DEFINITION,
                        format!(
                            "campo duplicado `{}` en la clase `{}`",
                            field.name.name, name.name
                        ),
                    )
                    .with_label(field.name.span, "campo repetido")
                    .with_secondary_label(prev, "declarado previamente aquí"),
                );
                continue;
            }
            seen_fields.insert(field.name.name.clone(), field.name.span);

            let ty = self.resolve_type(&field.ty);
            if ty.is_error() {
                continue;
            }
            let index = resolved_fields.len();
            field_indices.insert(field.name.name.clone(), index);
            resolved_fields.push(ClassFieldInfo {
                name: field.name.name.clone(),
                ty,
                index,
                span: field.span,
            });
        }

        let mut method_sigs = BTreeMap::new();
        let mut has_init = false;
        let mut init_params = Vec::new();
        let mut seen_methods: BTreeMap<String, Span> = BTreeMap::new();
        let mut init_return_checked = false;

        for method in methods {
            let mname = &method.name.name;

            if let Some(&prev) = seen_methods.get(mname) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2002_DUPLICATE_DEFINITION,
                        format!("método duplicado `{mname}` en la clase `{}`", name.name),
                    )
                    .with_label(method.name.span, "método repetido")
                    .with_secondary_label(prev, "definido previamente aquí"),
                );
                continue;
            }
            seen_methods.insert(mname.clone(), method.name.span);

            if let Some(field_span) = seen_fields.get(mname) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2002_DUPLICATE_DEFINITION,
                        format!(
                            "el nombre `{mname}` se usa como campo y como método en la clase `{}`",
                            name.name
                        ),
                    )
                    .with_label(method.name.span, "método con el mismo nombre que un campo")
                    .with_secondary_label(*field_span, "campo declarado aquí"),
                );
            }

            // Every instance method requires `self` as its first parameter.
            if !method.has_self {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0319_INVALID_SELF,
                        format!("el método `{mname}` de la clase `{}` debe declarar `self` como primer parámetro", name.name),
                    )
                    .with_label(method.name.span, "falta el parámetro `self`")
                    .with_help("escribe `def metodo(self, ...) -> Tipo:`"),
                );
            } else if let Some(self_ty) = &method.self_ty {
                let resolved = self.resolve_type(self_ty);
                if !resolved.contains_error() && resolved != Type::Class(class_id.clone()) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0319_INVALID_SELF,
                            format!(
                                "la anotación de `self` debe ser `{}`, se recibió `{resolved}`",
                                name.name
                            ),
                        )
                        .with_label(self_ty.span, "tipo de `self` incorrecto"),
                    );
                }
            }

            let mut seen_params: BTreeMap<String, Span> = BTreeMap::new();
            if method.has_self {
                seen_params.insert(
                    "self".to_owned(),
                    method.self_span.unwrap_or(method.name.span),
                );
            }
            let mut resolved_params = Vec::with_capacity(method.params.len());
            for param in &method.params {
                if let Some(&prev) = seen_params.get(&param.name.name) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2002_DUPLICATE_DEFINITION,
                            format!(
                                "parámetro duplicado `{}` en el método `{mname}`",
                                param.name.name
                            ),
                        )
                        .with_label(param.name.span, "parámetro repetido")
                        .with_secondary_label(prev, "declarado previamente aquí"),
                    );
                    continue;
                }
                seen_params.insert(param.name.name.clone(), param.name.span);
                resolved_params.push((param.name.name.clone(), self.resolve_type(&param.ty)));
            }

            let ret_ty = self.resolve_type(&method.return_type);

            if mname == "__init__" {
                has_init = true;
                init_params.clone_from(&resolved_params);
                if ret_ty != Type::None && !ret_ty.contains_error() && !init_return_checked {
                    init_return_checked = true;
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0303_TYPE_MISMATCH_RETURN,
                            format!(
                                "`__init__` no puede devolver un valor: anota `-> None` (se recibió `{ret_ty}`)"
                            ),
                        )
                        .with_label(method.return_type.span, "tipo de retorno de `__init__`"),
                    );
                }
            }

            method_sigs.insert(
                mname.clone(),
                FuncSig {
                    name: mname.clone(),
                    params: resolved_params,
                    return_type: ret_ty,
                    name_span: method.name.span,
                },
            );
        }

        if !resolved_fields.is_empty() && !has_init {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2013_UNINITIALIZED_FIELD,
                    format!(
                        "la clase `{}` declara campos pero no define `__init__` para inicializarlos",
                        name.name
                    ),
                )
                .with_label(name.span, "añade `def __init__(self, ...) -> None:`")
                .with_help("los campos deben asignarse explícitamente dentro de `__init__`"),
            );
        }

        self.classes.insert(
            name.name.clone(),
            ClassInfo {
                id: class_id,
                fields: resolved_fields,
                field_indices,
                has_init,
                init_params,
                methods: method_sigs,
                name_span: name.span,
            },
        );
    }

    fn check_method_body(&mut self, info: &ClassInfo, method: &MethodDef) {
        let mname = &method.name.name;
        let Some(sig) = info.methods.get(mname).cloned() else {
            return;
        };
        let key = format!("{}.{mname}", info.id.name);

        let mut precollected_locals = BTreeSet::new();
        if method.has_self {
            precollected_locals.insert("self".to_owned());
        }
        for (p_name, _) in &sig.params {
            precollected_locals.insert(p_name.clone());
        }
        collect_assigned_names_in_block(&method.body, &mut precollected_locals);

        let mut locals = BTreeMap::new();
        let mut flow = FlowState::new();

        if let Some(self_span) = method.self_span {
            locals.insert(
                "self".to_owned(),
                VarSymbol {
                    ty: Type::Class(info.id.clone()),
                    decl_span: self_span,
                },
            );
            flow.assigned.insert("self".to_owned());
        }

        for param in &method.params {
            if locals.contains_key(&param.name.name) {
                continue;
            }
            let ty = sig
                .params
                .iter()
                .find(|(p_name, _)| p_name == &param.name.name)
                .map_or(Type::Error, |(_, ty)| ty.clone());
            locals.insert(
                param.name.name.clone(),
                VarSymbol {
                    ty,
                    decl_span: param.name.span,
                },
            );
            flow.assigned.insert(param.name.name.clone());
        }

        self.current_fn = Some(FunctionCtx {
            name: key.clone(),
            return_type: sig.return_type.clone(),
            locals,
            precollected_locals,
            direct_global_reads: BTreeSet::new(),
            direct_calls: BTreeSet::new(),
        });
        self.current_method = Some(MethodCtx {
            class_id: info.id.clone(),
            is_init: mname == "__init__",
        });

        let saved_loop_depth = self.loop_depth;
        self.loop_depth = 0;
        self.check_block(&method.body, &mut flow);
        self.loop_depth = saved_loop_depth;

        if sig.return_type != Type::None && !sig.return_type.contains_error() && flow.reachable {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2007_MISSING_RETURN,
                    format!(
                        "el método `{mname}` debe devolver un valor de tipo `{}` en todas las rutas",
                        sig.return_type
                    ),
                )
                .with_label(method.name.span, "existe al menos una ruta sin `return`"),
            );
        }

        if mname == "__init__" && flow.reachable {
            self.check_init_fields_complete(&info.fields, &flow.assigned, method.name.span);
        }

        if let Some(ctx) = self.current_fn.take() {
            self.func_global_reads
                .insert(ctx.name.clone(), ctx.direct_global_reads);
            self.func_calls.insert(ctx.name.clone(), ctx.direct_calls);
            self.method_locals.insert(key, ctx.locals);
        }
        self.current_method = None;
    }

    fn check_init_fields_complete(
        &mut self,
        fields: &[ClassFieldInfo],
        assigned: &BTreeSet<String>,
        span: Span,
    ) {
        for field in fields {
            if !assigned.contains(&format!("self.{}", field.name)) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2013_UNINITIALIZED_FIELD,
                        format!(
                            "el campo `{}` no está inicializado en todas las rutas de `__init__`",
                            field.name
                        ),
                    )
                    .with_label(span, "ruta con campos sin asignar")
                    .with_secondary_label(field.span, "campo declarado aquí"),
                );
            }
        }
    }

    fn class_info_for(&self, class_id: &ClassId) -> Option<ClassInfo> {
        if class_id.module == self.current_module_id
            && let Some(info) = self.classes.get(&class_id.name)
        {
            return Some(info.clone());
        }
        if let Some(info) = self
            .imported_classes
            .values()
            .find(|imp| &imp.info.id == class_id)
            .map(|imp| imp.info.clone())
        {
            return Some(info);
        }
        self.external_modules?
            .get(&class_id.module)?
            .classes
            .get(&class_id.name)
            .cloned()
    }

    fn check_construction(
        &mut self,
        info: &ClassInfo,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        self.resolved_constructions.insert(
            call_span,
            ResolvedConstruction {
                class_id: info.id.clone(),
                field_types: info.fields.iter().map(|f| f.ty.clone()).collect(),
                has_init: info.has_init,
            },
        );

        if info.has_init && info.id.module == self.current_module_id {
            let init_key = format!("{}.__init__", info.id.name);
            if let Some(ref mut fn_ctx) = self.current_fn {
                fn_ctx.direct_calls.insert(init_key);
            } else {
                self.top_level_calls.push(TopLevelCallSite {
                    callee: init_key,
                    span: call_span,
                    assigned_globals: flow.assigned.clone(),
                });
            }
        }

        if info.has_init {
            if args.len() != info.init_params.len() {
                for arg in args {
                    let _ = self.check_expr(arg, None, flow);
                }
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0309_WRONG_ARITY,
                        format!(
                            "la clase `{}` esperaba {} argumento(s) en `__init__`, pero recibió {}",
                            info.id.name,
                            info.init_params.len(),
                            args.len()
                        ),
                    )
                    .with_label(call_span, "número de argumentos incorrecto"),
                );
            } else {
                for (arg_expr, (_, param_ty)) in args.iter().zip(info.init_params.iter()) {
                    let actual_ty = self.check_expr(arg_expr, Some(param_ty), flow);
                    let _ = self.check_assignable(
                        param_ty,
                        &actual_ty,
                        arg_expr.span,
                        AssignContext::Argument,
                    );
                }
            }
        } else if !args.is_empty() {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0309_WRONG_ARITY,
                    format!(
                        "la clase `{}` no define `__init__` y no acepta argumentos",
                        info.id.name
                    ),
                )
                .with_label(call_span, "construcción con argumentos"),
            );
        }

        Type::Class(info.id.clone())
    }

    fn verify_top_level_global_reads(&mut self) {
        // Compute transitive global reads for each function via fixed-point iteration.
        let mut transitive = self.func_global_reads.clone();
        loop {
            let mut changed = false;
            let mut fn_names: Vec<String> = self.functions.keys().cloned().collect();
            fn_names.extend(self.func_global_reads.keys().cloned());
            fn_names.sort();
            fn_names.dedup();
            for caller in fn_names {
                let Some(callees) = self.func_calls.get(&caller) else {
                    continue;
                };
                let mut additions = Vec::new();
                for callee in callees {
                    if let Some(callee_globals) = transitive.get(callee) {
                        for g in callee_globals {
                            additions.push(g.clone());
                        }
                    }
                }
                let entry = transitive.entry(caller).or_default();
                for g in additions {
                    if entry.insert(g) {
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }

        for call in &self.top_level_calls {
            let Some(globals) = transitive.get(&call.callee) else {
                continue;
            };
            for global_name in globals {
                if self.unassigned_globals_reported.contains(global_name) {
                    continue;
                }
                if !call.assigned_globals.contains(global_name) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2003_UNBOUND_VARIABLE,
                            format!(
                                "la llamada a `{}` lee la variable global `{global_name}` antes de que esté asignada",
                                call.callee
                            ),
                        )
                        .with_label(
                            call.span,
                            format!("`{global_name}` aún no tiene un valor asignado en este punto"),
                        ),
                    );
                }
            }
        }
    }

    fn check_block(&mut self, block: &Block, flow: &mut FlowState) {
        let mut warned_unreachable = false;
        for stmt in &block.statements {
            if !flow.reachable && !warned_unreachable {
                self.emit_unreachable(stmt.span);
                warned_unreachable = true;
            }
            self.check_stmt(stmt, flow);
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, flow: &mut FlowState) {
        match &stmt.kind {
            StmtKind::VarDecl { name, ty, value } => {
                let resolved_ty = self.resolve_type(ty);
                let init_ty = value
                    .as_ref()
                    .map(|expr| self.check_expr(expr, Some(&resolved_ty), flow));

                if let Some(existing_span) = self.existing_binding_in_current_scope(&name.name) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2002_DUPLICATE_DEFINITION,
                            format!("el nombre `{}` ya está definido en este ámbito", name.name),
                        )
                        .with_label(name.span, "redeclaración no permitida")
                        .with_secondary_label(existing_span, "definido previamente aquí"),
                    );
                    return;
                }

                if let (Some(expr), Some(actual_ty)) = (value.as_ref(), init_ty.as_ref()) {
                    let _ = self.check_assignable(
                        &resolved_ty,
                        actual_ty,
                        expr.span,
                        AssignContext::AssignOrDecl,
                    );
                }

                self.insert_var_in_current_scope(
                    name.name.clone(),
                    VarSymbol {
                        ty: resolved_ty,
                        decl_span: name.span,
                    },
                );
                if value.is_some() {
                    flow.assigned.insert(name.name.clone());
                }
            }

            StmtKind::Assign { target, value } => match target {
                AssignTarget::Name(name) => {
                    if self.current_fn.is_none()
                        && let Some(prev_span) = self
                            .functions
                            .get(&name.name)
                            .map(|f| f.name_span)
                            .or_else(|| self.imported_funcs.get(&name.name).map(|f| f.import_span))
                            .or_else(|| self.imported_vars.get(&name.name).map(|v| v.import_span))
                            .or_else(|| {
                                self.imported_module_aliases
                                    .get(&name.name)
                                    .map(|(_, sp)| *sp)
                            })
                            .or_else(|| self.imported_package_roots.get(&name.name).copied())
                    {
                        let _ = self.check_expr(value, None, flow);
                        self.emit_duplicate_binding(&name.name, name.span, prev_span);
                        return;
                    }

                    let existing_ty = self.lookup_var_in_current_scope(&name.name).map(|v| v.ty);
                    let val_ty = self.check_expr(value, existing_ty.as_ref(), flow);

                    if let Some(expected_ty) = existing_ty {
                        let _ = self.check_assignable(
                            &expected_ty,
                            &val_ty,
                            value.span,
                            AssignContext::AssignOrDecl,
                        );
                    } else {
                        // Every new variable requires an explicit annotation:
                        // `nombre: Tipo = valor` (no implicit inference).
                        let suggested = if val_ty.contains_error() {
                            "Tipo".to_owned()
                        } else {
                            val_ty.display_name()
                        };
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0320_MISSING_TYPE_ANNOTATION,
                                format!(
                                    "la variable `{}` necesita una anotación de tipo explícita en su primera asignación",
                                    name.name
                                ),
                            )
                            .with_label(
                                name.span,
                                format!("escribe `{}: {suggested} = ...`", name.name),
                            )
                            .with_help(
                                "Pyzen exige el tipo en toda variable nueva; no hay inferencia implícita",
                            ),
                        );
                        self.insert_var_in_current_scope(
                            name.name.clone(),
                            VarSymbol {
                                ty: val_ty,
                                decl_span: name.span,
                            },
                        );
                    }
                    flow.assigned.insert(name.name.clone());
                }

                AssignTarget::Index {
                    object,
                    index,
                    span,
                } => {
                    let obj_ty = self.check_expr(object, None, flow);
                    let idx_ty = self.check_expr(index, None, flow);

                    match obj_ty {
                        Type::List(elem_ty) => {
                            if !idx_ty.contains_error() && idx_ty != Type::Int {
                                self.diagnostics.push(
                                    Diagnostic::error(
                                        codes::E0314_INVALID_INDEX,
                                        format!(
                                            "el índice de una lista debe ser `int`, se recibió `{idx_ty}`"
                                        ),
                                    )
                                    .with_label(index.span, "índice no entero"),
                                );
                            }
                            let val_ty = self.check_expr(value, Some(&elem_ty), flow);
                            let _ = self.check_assignable(
                                &elem_ty,
                                &val_ty,
                                value.span,
                                AssignContext::AssignOrDecl,
                            );
                        }
                        Type::None => {
                            let _ = self.check_expr(value, None, flow);
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0311_INVALID_NONE_USE,
                                    "no se puede indexar ni mutar `None`",
                                )
                                .with_label(*span, "operación no válida sobre `None`"),
                            );
                        }
                        Type::Error => {
                            let _ = self.check_expr(value, None, flow);
                        }
                        other => {
                            let _ = self.check_expr(value, None, flow);
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0304_INVALID_OPERATION,
                                    format!(
                                        "el tipo `{other}` no admite asignación por índice en Pyzen 0.1"
                                    ),
                                )
                                .with_label(*span, "solo `list[T]` admite mutación por índice"),
                            );
                        }
                    }
                }

                AssignTarget::Attr { object, attr, span } => {
                    if let Some(target_mod) = self.resolve_module_receiver(object) {
                        let _ = self.check_expr(value, None, flow);
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0304_INVALID_OPERATION,
                                format!(
                                    "no se puede asignar a `{target_mod}.{}`: los símbolos de módulo son de solo lectura",
                                    attr.name
                                ),
                            )
                            .with_label(*span, "asignación no válida sobre un módulo importado"),
                        );
                        return;
                    }

                    let obj_ty = self.check_expr(object, None, flow);
                    match obj_ty {
                        Type::Class(class_id) => {
                            let Some(info) = self.class_info_for(&class_id) else {
                                let _ = self.check_expr(value, None, flow);
                                return;
                            };
                            let Some(field) =
                                info.fields.iter().find(|f| f.name == attr.name).cloned()
                            else {
                                let _ = self.check_expr(value, None, flow);
                                self.diagnostics.push(
                                    Diagnostic::error(
                                        codes::E0318_UNKNOWN_MEMBER,
                                        format!(
                                            "la clase `{}` no declara ningún campo `{}`",
                                            class_id.name, attr.name
                                        ),
                                    )
                                    .with_label(attr.span, "campo desconocido"),
                                );
                                return;
                            };
                            if field.name.starts_with('_') && !self.is_inside_own_class(&class_id) {
                                let _ = self.check_expr(value, None, flow);
                                self.diagnostics.push(
                                    Diagnostic::error(
                                        codes::E2011_PRIVATE_SYMBOL,
                                        format!(
                                            "el campo `{}` de la clase `{}` es privado",
                                            field.name, class_id.name
                                        ),
                                    )
                                    .with_label(attr.span, "no accesible fuera de la clase"),
                                );
                                return;
                            }
                            let val_ty = self.check_expr(value, Some(&field.ty), flow);
                            let _ = self.check_assignable(
                                &field.ty,
                                &val_ty,
                                value.span,
                                AssignContext::AssignOrDecl,
                            );
                            self.resolved_field_sets.insert(
                                *span,
                                ResolvedFieldAccess {
                                    class_id: class_id.clone(),
                                    field_index: field.index,
                                    field_ty: field.ty.clone(),
                                },
                            );
                            if is_self_expr(object) {
                                flow.assigned.insert(format!("self.{}", attr.name));
                            }
                        }
                        Type::Error => {
                            let _ = self.check_expr(value, None, flow);
                        }
                        other => {
                            let _ = self.check_expr(value, None, flow);
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0304_INVALID_OPERATION,
                                    format!("el tipo `{other}` no tiene campos mutables"),
                                )
                                .with_label(
                                    *span,
                                    "solo los objetos de una clase admiten `obj.campo = valor`",
                                ),
                            );
                        }
                    }
                }
            },

            StmtKind::Expr(expr) => {
                let _ = self.check_expr(expr, None, flow);
            }

            StmtKind::Return(value) => {
                let Some(expected_ret) = self.current_fn.as_ref().map(|f| f.return_type.clone())
                else {
                    if let Some(expr) = value {
                        let _ = self.check_expr(expr, None, flow);
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2006_RETURN_OUTSIDE_FUNCTION,
                            "`return` solo puede usarse dentro de una función",
                        )
                        .with_label(stmt.span, "`return` en el nivel superior"),
                    );
                    flow.reachable = false;
                    return;
                };

                match (expected_ret, value) {
                    (Type::None, None) => {}
                    (Type::None, Some(expr)) => {
                        let actual = self.check_expr(expr, None, flow);
                        if !actual.contains_error() {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0303_TYPE_MISMATCH_RETURN,
                                    "una función con retorno `None` no debe devolver una expresión",
                                )
                                .with_label(expr.span, "usa `return` sin valor"),
                            );
                        }
                    }
                    (ret_ty, None) => {
                        if !ret_ty.contains_error() {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0303_TYPE_MISMATCH_RETURN,
                                    format!(
                                        "se esperaba devolver un valor de tipo `{ret_ty}`, pero `return` está vacío"
                                    ),
                                )
                                .with_label(stmt.span, format!("falta expresión de tipo `{ret_ty}`")),
                            );
                        }
                    }
                    (ret_ty, Some(expr)) => {
                        let actual = self.check_expr(expr, Some(&ret_ty), flow);
                        let _ = self.check_assignable(
                            &ret_ty,
                            &actual,
                            expr.span,
                            AssignContext::Return,
                        );
                    }
                }

                if let Some(mctx) = self.current_method.clone()
                    && mctx.is_init
                    && flow.reachable
                    && let Some(info) = self.class_info_for(&mctx.class_id)
                {
                    self.check_init_fields_complete(&info.fields, &flow.assigned, stmt.span);
                }

                flow.reachable = false;
            }

            StmtKind::Pass => {}

            StmtKind::Break => {
                if self.loop_depth == 0 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2004_BREAK_OUTSIDE_LOOP,
                            "`break` fuera de un bucle `while` o `for`",
                        )
                        .with_label(stmt.span, "`break` no permitido aquí"),
                    );
                }
                flow.reachable = false;
            }

            StmtKind::Continue => {
                if self.loop_depth == 0 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2005_CONTINUE_OUTSIDE_LOOP,
                            "`continue` fuera de un bucle `while` o `for`",
                        )
                        .with_label(stmt.span, "`continue` no permitido aquí"),
                    );
                }
                flow.reachable = false;
            }

            StmtKind::If {
                branches,
                else_body,
            } => {
                let entry_assigned = flow.assigned.clone();
                let entry_reachable = flow.reachable;
                let mut exit_flows = Vec::with_capacity(branches.len() + 1);

                for branch in branches {
                    let mut cond_flow = FlowState {
                        assigned: entry_assigned.clone(),
                        reachable: entry_reachable,
                    };
                    let cond_ty = self.check_expr(&branch.condition, None, &mut cond_flow);
                    self.require_bool_condition(&cond_ty, branch.condition.span, "`if`/`elif`");

                    let mut branch_flow = FlowState {
                        assigned: entry_assigned.clone(),
                        reachable: entry_reachable,
                    };
                    self.check_block(&branch.body, &mut branch_flow);
                    exit_flows.push(branch_flow);
                }

                if let Some(else_block) = else_body {
                    let mut else_flow = FlowState {
                        assigned: entry_assigned,
                        reachable: entry_reachable,
                    };
                    self.check_block(else_block, &mut else_flow);
                    exit_flows.push(else_flow);
                } else {
                    exit_flows.push(FlowState {
                        assigned: entry_assigned,
                        reachable: entry_reachable,
                    });
                }

                let continuing: Vec<&FlowState> =
                    exit_flows.iter().filter(|f| f.reachable).collect();
                if continuing.is_empty() {
                    flow.reachable = false;
                } else {
                    flow.reachable = true;
                    let mut intersection = continuing[0].assigned.clone();
                    for other in &continuing[1..] {
                        intersection.retain(|name| other.assigned.contains(name));
                    }
                    flow.assigned = intersection;
                }
            }

            StmtKind::While { condition, body } => {
                let cond_ty = self.check_expr(condition, None, flow);
                self.require_bool_condition(&cond_ty, condition.span, "`while`");

                let entry_assigned = flow.assigned.clone();
                let mut body_flow = FlowState {
                    assigned: entry_assigned.clone(),
                    reachable: flow.reachable,
                };
                self.loop_depth += 1;
                self.check_block(body, &mut body_flow);
                self.loop_depth -= 1;

                // Conservative flow rule: loop body might execute 0 times.
                flow.assigned = entry_assigned;
            }

            StmtKind::For { target, iter, body } => {
                let iter_ty = self.check_expr(iter, None, flow);
                let elem_ty = self.resolve_iterable_element(&iter_ty, iter.span);

                if self.current_fn.is_none()
                    && let Some(prev_span) = self
                        .functions
                        .get(&target.name)
                        .map(|f| f.name_span)
                        .or_else(|| self.imported_funcs.get(&target.name).map(|f| f.import_span))
                        .or_else(|| self.imported_vars.get(&target.name).map(|v| v.import_span))
                        .or_else(|| {
                            self.imported_module_aliases
                                .get(&target.name)
                                .map(|(_, sp)| *sp)
                        })
                        .or_else(|| self.imported_package_roots.get(&target.name).copied())
                {
                    self.emit_duplicate_binding(&target.name, target.span, prev_span);
                } else if let Some(existing) = self.lookup_var_in_current_scope(&target.name) {
                    let _ = self.check_assignable(
                        &existing.ty,
                        &elem_ty,
                        target.span,
                        AssignContext::AssignOrDecl,
                    );
                } else {
                    self.insert_var_in_current_scope(
                        target.name.clone(),
                        VarSymbol {
                            ty: elem_ty,
                            decl_span: target.span,
                        },
                    );
                }

                let entry_assigned = flow.assigned.clone();
                let mut body_flow = FlowState {
                    assigned: entry_assigned.clone(),
                    reachable: flow.reachable,
                };
                body_flow.assigned.insert(target.name.clone());

                self.loop_depth += 1;
                self.check_block(body, &mut body_flow);
                self.loop_depth -= 1;

                // Loop body may run 0 times; induction variable is not newly assigned after loop.
                flow.assigned = entry_assigned;
            }

            StmtKind::FuncDef { .. }
            | StmtKind::ClassDef { .. }
            | StmtKind::Import { .. }
            | StmtKind::FromImport { .. } => {}
        }
    }

    fn check_expr(&mut self, expr: &Expr, expected: Option<&Type>, flow: &mut FlowState) -> Type {
        match &expr.kind {
            ExprKind::Int(_) => Type::Int,
            ExprKind::Float(_) => Type::Float,
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Str(_) => Type::Str,
            ExprKind::None => Type::None,
            ExprKind::Error => Type::Error,

            ExprKind::Paren(inner) => self.check_expr(inner, expected, flow),

            ExprKind::Name(ident) => self.check_name_read(ident, expr.span, flow),

            ExprKind::Attr { object, attr } => self.check_attr_read(object, attr, expr.span, flow),

            ExprKind::MethodCall {
                object,
                method,
                args,
            } => self.check_method_call(object, method, args, expr.span, flow),

            ExprKind::Unary { op, operand } => {
                let operand_ty = self.check_expr(operand, None, flow);
                if operand_ty.contains_error() {
                    return Type::Error;
                }
                match (op, &operand_ty) {
                    (UnaryOp::Pos | UnaryOp::Neg, Type::Int) => Type::Int,
                    (UnaryOp::Pos | UnaryOp::Neg, Type::Float) => Type::Float,
                    (UnaryOp::Pos | UnaryOp::Neg, Type::None) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0311_INVALID_NONE_USE,
                                format!(
                                    "no se puede aplicar el operador unario `{}` a `None`",
                                    op.as_str()
                                ),
                            )
                            .with_label(expr.span, "operación no admitida sobre `None`"),
                        );
                        Type::Error
                    }
                    (UnaryOp::Not, Type::Bool) => Type::Bool,
                    _ => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0304_INVALID_OPERATION,
                                format!(
                                    "el operador unario `{}` no se admite para `{operand_ty}`",
                                    op.as_str()
                                ),
                            )
                            .with_label(expr.span, "tipo incompatible para operador unario"),
                        );
                        Type::Error
                    }
                }
            }

            ExprKind::Binary { left, op, right } => {
                let left_ty = self.check_expr(left, None, flow);
                let right_ty = self.check_expr(right, None, flow);
                if left_ty.contains_error() || right_ty.contains_error() {
                    return Type::Error;
                }
                if left_ty == Type::None || right_ty == Type::None {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0311_INVALID_NONE_USE,
                            format!("no se puede usar `None` con el operador `{}`", op.as_str()),
                        )
                        .with_label(expr.span, "uso no válido de `None`"),
                    );
                    return Type::Error;
                }

                match (op, &left_ty, &right_ty) {
                    (
                        BinaryOp::Add
                        | BinaryOp::Sub
                        | BinaryOp::Mul
                        | BinaryOp::FloorDiv
                        | BinaryOp::Mod,
                        Type::Int,
                        Type::Int,
                    ) => Type::Int,
                    (
                        BinaryOp::Add
                        | BinaryOp::Sub
                        | BinaryOp::Mul
                        | BinaryOp::Div
                        | BinaryOp::FloorDiv
                        | BinaryOp::Mod,
                        Type::Float,
                        Type::Float,
                    ) => Type::Float,
                    (BinaryOp::Div, Type::Int, Type::Int) => Type::Float,
                    (BinaryOp::Add, Type::Str, Type::Str) => Type::Str,
                    _ => {
                        let mut diag = Diagnostic::error(
                            codes::E0304_INVALID_OPERATION,
                            format!(
                                "operación `{}` no admitida entre `{left_ty}` y `{right_ty}`",
                                op.as_str()
                            ),
                        )
                        .with_label(expr.span, "tipos incompatibles para esta operación");

                        if matches!(
                            (&left_ty, &right_ty),
                            (Type::Int, Type::Float) | (Type::Float, Type::Int)
                        ) {
                            diag = diag.with_help(
                                "Pyzen no realiza conversiones implícitas; usa `float(...)` explícitamente",
                            );
                        }
                        self.diagnostics.push(diag);
                        Type::Error
                    }
                }
            }

            ExprKind::BoolOp { left, op, right } => {
                let left_ty = self.check_expr(left, None, flow);
                let right_ty = self.check_expr(right, None, flow);
                if left_ty.contains_error() || right_ty.contains_error() {
                    return Type::Bool;
                }
                if left_ty != Type::Bool || right_ty != Type::Bool {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0304_INVALID_OPERATION,
                            format!(
                                "el operador `{}` requiere operandos `bool`, se recibió `{left_ty}` y `{right_ty}`",
                                op.as_str()
                            ),
                        )
                        .with_label(expr.span, "se esperaban valores `bool`"),
                    );
                    return Type::Error;
                }
                Type::Bool
            }

            ExprKind::Compare { left, op, right } => {
                let left_ty = self.check_expr(left, None, flow);
                let right_ty = self.check_expr(right, None, flow);
                if left_ty.contains_error() || right_ty.contains_error() {
                    return Type::Bool;
                }

                if left_ty == Type::None || right_ty == Type::None {
                    if matches!(op, CmpOp::Eq | CmpOp::NotEq)
                        && left_ty == Type::None
                        && right_ty == Type::None
                    {
                        return Type::Bool;
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0311_INVALID_NONE_USE,
                            format!(
                                "comparación `{}` no válida con `None` (`{left_ty}` y `{right_ty}`)",
                                op.as_str()
                            ),
                        )
                        .with_label(expr.span, "`None` solo admite `==` y `!=` frente a `None`"),
                    );
                    return Type::Error;
                }

                if left_ty != right_ty {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0304_INVALID_OPERATION,
                            format!(
                                "no se pueden comparar valores de tipos distintos: `{left_ty}` y `{right_ty}`"
                            ),
                        )
                        .with_label(expr.span, "ambos operandos deben tener el mismo tipo"),
                    );
                    return Type::Error;
                }

                match (op, &left_ty) {
                    (
                        CmpOp::Eq | CmpOp::NotEq,
                        Type::Int | Type::Float | Type::Bool | Type::Str,
                    ) => Type::Bool,
                    (
                        CmpOp::Lt | CmpOp::LtEq | CmpOp::Gt | CmpOp::GtEq,
                        Type::Int | Type::Float | Type::Str,
                    ) => Type::Bool,
                    (_, Type::List(_) | Type::Tuple(_) | Type::Range | Type::Class(_)) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0317_INVALID_COMPARISON,
                                format!(
                                    "la comparación `{}` no está admitida para `{left_ty}` en Pyzen 0.1",
                                    op.as_str()
                                ),
                            )
                            .with_label(expr.span, "comparación estructural no admitida"),
                        );
                        Type::Error
                    }
                    (CmpOp::Lt | CmpOp::LtEq | CmpOp::Gt | CmpOp::GtEq, Type::Bool) => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0304_INVALID_OPERATION,
                                format!(
                                    "el operador `{}` no está admitido para `bool`",
                                    op.as_str()
                                ),
                            )
                            .with_label(expr.span, "ordenación de booleanos no permitida"),
                        );
                        Type::Error
                    }
                    _ => Type::Error,
                }
            }

            ExprKind::Call { callee, args } => self.check_call(callee, args, expr.span, flow),

            ExprKind::Index { object, index } => {
                let obj_ty = self.check_expr(object, None, flow);
                let idx_ty = self.check_expr(index, None, flow);
                if obj_ty.contains_error() {
                    return Type::Error;
                }

                match obj_ty {
                    Type::List(elem_ty) => {
                        if !idx_ty.contains_error() && idx_ty != Type::Int {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0314_INVALID_INDEX,
                                    format!(
                                        "el índice de una lista debe ser `int`, se recibió `{idx_ty}`"
                                    ),
                                )
                                .with_label(index.span, "se esperaba un índice `int`"),
                            );
                        }
                        *elem_ty
                    }
                    Type::Tuple(elems) => {
                        if !idx_ty.contains_error() && idx_ty != Type::Int {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0314_INVALID_INDEX,
                                    format!(
                                        "el índice de una tupla debe ser un literal entero, se recibió `{idx_ty}`"
                                    ),
                                )
                                .with_label(index.span, "índice de tupla no válido"),
                            );
                            return Type::Error;
                        }

                        match index.kind {
                            ExprKind::Int(k) if k >= 0 => {
                                let Ok(pos) = usize::try_from(k) else {
                                    self.diagnostics.push(
                                        Diagnostic::error(
                                            codes::E0314_INVALID_INDEX,
                                            "índice de tupla fuera de rango",
                                        )
                                        .with_label(index.span, "índice fuera de rango"),
                                    );
                                    return Type::Error;
                                };
                                if let Some(elem_ty) = elems.get(pos) {
                                    elem_ty.clone()
                                } else {
                                    self.diagnostics.push(
                                        Diagnostic::error(
                                            codes::E0314_INVALID_INDEX,
                                            format!(
                                                "índice de tupla `{pos}` fuera de rango para longitud {}",
                                                elems.len()
                                            ),
                                        )
                                        .with_label(index.span, "índice fuera de rango"),
                                    );
                                    Type::Error
                                }
                            }
                            _ => {
                                self.diagnostics.push(
                                    Diagnostic::error(
                                        codes::E0314_INVALID_INDEX,
                                        "las tuplas solo pueden indexarse con un literal entero no negativo",
                                    )
                                    .with_label(
                                        index.span,
                                        "se requiere una constante literal como `0`, `1`, ...",
                                    ),
                                );
                                Type::Error
                            }
                        }
                    }
                    Type::None => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0311_INVALID_NONE_USE,
                                "no se puede indexar un valor de tipo `None`",
                            )
                            .with_label(expr.span, "indexación sobre `None`"),
                        );
                        Type::Error
                    }
                    other => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0304_INVALID_OPERATION,
                                format!("el tipo `{other}` no admite indexación en Pyzen 0.1"),
                            )
                            .with_label(expr.span, "tipo no indexable"),
                        );
                        Type::Error
                    }
                }
            }

            ExprKind::List(items) => {
                let expected_elem = match expected {
                    Some(Type::List(inner)) => Some(inner.as_ref()),
                    _ => None,
                };

                if items.is_empty() {
                    if let Some(elem_ty) = expected_elem {
                        return Type::List(Box::new(elem_ty.clone()));
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0315_EMPTY_LIST_TYPE,
                            "no se puede inferir el tipo de una lista vacía `[]`",
                        )
                        .with_label(
                            expr.span,
                            "añade una anotación de tipo explícita como `xs: list[int] = []`",
                        ),
                    );
                    return Type::Error;
                }

                let mut first_ty: Option<Type> = None;
                let mut mismatch = false;

                for item in items {
                    let item_ty = self.check_expr(item, expected_elem, flow);
                    if item_ty.contains_error() {
                        mismatch = true;
                        continue;
                    }
                    if let Some(ref base_ty) = first_ty {
                        if &item_ty != base_ty {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0312_LIST_ELEMENT_MISMATCH,
                                    format!(
                                        "todos los elementos de una lista deben tener el mismo tipo: se esperaba `{base_ty}`, se encontró `{item_ty}`"
                                    ),
                                )
                                .with_label(item.span, format!("elemento de tipo `{item_ty}`")),
                            );
                            mismatch = true;
                        }
                    } else {
                        first_ty = Some(item_ty);
                    }
                }

                if mismatch {
                    Type::Error
                } else {
                    Type::List(Box::new(first_ty.unwrap_or(Type::Error)))
                }
            }

            ExprKind::Tuple(items) => {
                let expected_elems = match expected {
                    Some(Type::Tuple(ts)) if ts.len() == items.len() => Some(ts.as_slice()),
                    _ => None,
                };

                let mut elem_types = Vec::with_capacity(items.len());
                for (idx, item) in items.iter().enumerate() {
                    let item_expected = expected_elems.and_then(|ts| ts.get(idx));
                    let ty = self.check_expr(item, item_expected, flow);
                    elem_types.push(ty);
                }

                if elem_types.iter().any(Type::contains_error) {
                    Type::Error
                } else {
                    Type::Tuple(elem_types)
                }
            }
        }
    }

    fn check_name_read(&mut self, ident: &Ident, expr_span: Span, flow: &FlowState) -> Type {
        if let Some(ref mut fn_ctx) = self.current_fn {
            if let Some(sym) = fn_ctx.locals.get(&ident.name) {
                let ty = sym.ty.clone();
                if !flow.assigned.contains(&ident.name) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2003_UNBOUND_VARIABLE,
                            format!(
                                "la variable local `{}` se usa antes de tener un valor asignado",
                                ident.name
                            ),
                        )
                        .with_label(ident.span, "variable no inicializada en todos los caminos"),
                    );
                    return Type::Error;
                }
                return ty;
            }

            if fn_ctx.precollected_locals.contains(&ident.name) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2003_UNBOUND_VARIABLE,
                        format!(
                            "la variable local `{}` se lee antes de su asignación en esta función",
                            ident.name
                        ),
                    )
                    .with_label(
                        ident.span,
                        "asignada más adelante en el ámbito de la función",
                    ),
                );
                return Type::Error;
            }

            if let Some(mod_sym) = self.module_vars.get(&ident.name) {
                let ty = mod_sym.ty.clone();
                fn_ctx.direct_global_reads.insert(ident.name.clone());
                if !self.module_end_assigned.contains(&ident.name) {
                    self.unassigned_globals_reported.insert(ident.name.clone());
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2003_UNBOUND_VARIABLE,
                            format!(
                                "la variable global `{}` no está definidamente asignada en el módulo",
                                ident.name
                            ),
                        )
                        .with_label(ident.span, "lectura de variable global sin valor garantizado"),
                    );
                    return Type::Error;
                }
                return ty;
            }
        } else if let Some(mod_sym) = self.module_vars.get(&ident.name) {
            let ty = mod_sym.ty.clone();
            if !flow.assigned.contains(&ident.name) {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E2003_UNBOUND_VARIABLE,
                        format!(
                            "la variable `{}` se usa antes de tener un valor asignado",
                            ident.name
                        ),
                    )
                    .with_label(ident.span, "variable no inicializada en todos los caminos"),
                );
                return Type::Error;
            }
            return ty;
        }

        if let Some(imp_var) = self.imported_vars.get(&ident.name) {
            self.resolved_attrs.insert(
                expr_span,
                QualifiedSymbol {
                    module: imp_var.module.clone(),
                    name: imp_var.original_name.clone(),
                },
            );
            return imp_var.ty.clone();
        }

        if self.classes.contains_key(&ident.name) || self.imported_classes.contains_key(&ident.name)
        {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2008_INVALID_SCOPE,
                    format!(
                        "`{}` es una clase y las clases no pueden usarse como valores en Pyzen 0.1",
                        ident.name
                    ),
                )
                .with_label(ident.span, "construye un objeto con `Nombre(...)`"),
            );
            return Type::Error;
        }

        if self.functions.contains_key(&ident.name)
            || self.imported_funcs.contains_key(&ident.name)
            || Builtin::from_name(&ident.name).is_some()
        {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2008_INVALID_SCOPE,
                    format!(
                        "`{}` es una función y las funciones no pueden usarse como valores en Pyzen 0.1",
                        ident.name
                    ),
                )
                .with_label(ident.span, "llama a la función con `(...)`"),
            );
            return Type::Error;
        }

        if self.imported_module_aliases.contains_key(&ident.name)
            || self.imported_package_roots.contains_key(&ident.name)
        {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2008_INVALID_SCOPE,
                    format!(
                        "`{}` es un módulo importado y no puede usarse como valor",
                        ident.name
                    ),
                )
                .with_label(ident.span, "accede a un símbolo del módulo con `.nombre`"),
            );
            return Type::Error;
        }

        self.diagnostics.push(
            Diagnostic::error(
                codes::E2001_UNDEFINED_NAME,
                format!("nombre `{}` no definido", ident.name),
            )
            .with_label(ident.span, "variable desconocida en este ámbito"),
        );
        Type::Error
    }

    fn resolve_module_receiver(&self, object: &Expr) -> Option<String> {
        let dotted = extract_dotted_expr_path(object)?;
        // Avoid resolving `m.x` as a module if `m` is shadowed by a local variable!
        if let Some(first_seg) = dotted.split('.').next()
            && let Some(ref fn_ctx) = self.current_fn
            && (fn_ctx.locals.contains_key(first_seg)
                || fn_ctx.precollected_locals.contains(first_seg))
        {
            return None;
        }
        self.imported_module_aliases
            .get(&dotted)
            .map(|(target, _)| target.clone())
    }

    fn check_attr_read(
        &mut self,
        object: &Expr,
        attr: &Ident,
        expr_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        let Some(target_mod) = self.resolve_module_receiver(object) else {
            let obj_ty = self.check_expr(object, None, flow);
            return self.check_instance_attr_read(object, attr, &obj_ty, expr_span, flow);
        };

        let Some(target_model) = self
            .external_modules
            .and_then(|ext| ext.get(&target_mod))
            .cloned()
        else {
            return Type::Error;
        };

        let member = &attr.name;
        let exists = target_model.module_vars.contains_key(member)
            || target_model.functions.contains_key(member)
            || target_model.classes.contains_key(member);

        if member.starts_with('_') && exists {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2011_PRIVATE_SYMBOL,
                    format!("el símbolo `{member}` del módulo `{target_mod}` es privado"),
                )
                .with_label(
                    attr.span,
                    "los símbolos con prefijo `_` no son visibles fuera de su módulo",
                ),
            );
            return Type::Error;
        }

        if let Some(var) = target_model.module_vars.get(member) {
            self.resolved_attrs.insert(
                expr_span,
                QualifiedSymbol {
                    module: target_mod,
                    name: member.clone(),
                },
            );
            return var.ty.clone();
        }

        if target_model.functions.contains_key(member) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2008_INVALID_SCOPE,
                    format!(
                        "`{target_mod}.{member}` es una función y las funciones no pueden usarse como valores"
                    ),
                )
                .with_label(attr.span, "llama a la función con `(...)`"),
            );
            return Type::Error;
        }

        if target_model.classes.contains_key(member) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2008_INVALID_SCOPE,
                    format!(
                        "`{target_mod}.{member}` es una clase y las clases no pueden usarse como valores"
                    ),
                )
                .with_label(attr.span, "construye un objeto con `Nombre(...)`"),
            );
            return Type::Error;
        }

        self.diagnostics.push(
            Diagnostic::error(
                codes::E2001_UNDEFINED_NAME,
                format!("el módulo `{target_mod}` no contiene ningún símbolo llamado `{member}`"),
            )
            .with_label(attr.span, "símbolo no definido en el módulo"),
        );
        Type::Error
    }

    fn check_instance_attr_read(
        &mut self,
        object: &Expr,
        attr: &Ident,
        obj_ty: &Type,
        expr_span: Span,
        flow: &FlowState,
    ) -> Type {
        match obj_ty {
            Type::Class(class_id) => {
                let Some(info) = self.class_info_for(class_id) else {
                    return Type::Error;
                };
                let Some(field) = info.fields.iter().find(|f| f.name == attr.name).cloned() else {
                    if info.methods.contains_key(&attr.name) {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E2008_INVALID_SCOPE,
                                format!(
                                    "`{}.{}` es un método y los métodos no pueden usarse como valores",
                                    class_id.name, attr.name
                                ),
                            )
                            .with_label(attr.span, "llama al método con `(...)`"),
                        );
                    } else {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0318_UNKNOWN_MEMBER,
                                format!(
                                    "la clase `{}` no declara ningún campo `{}`",
                                    class_id.name, attr.name
                                ),
                            )
                            .with_label(attr.span, "miembro desconocido"),
                        );
                    }
                    return Type::Error;
                };
                if field.name.starts_with('_') && !self.is_inside_own_class(class_id) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2011_PRIVATE_SYMBOL,
                            format!(
                                "el campo `{}` de la clase `{}` es privado",
                                field.name, class_id.name
                            ),
                        )
                        .with_label(attr.span, "no accesible fuera de la clase"),
                    );
                    return Type::Error;
                }
                if let Some(mctx) = self.current_method.clone()
                    && mctx.is_init
                    && is_self_expr(object)
                    && !flow.assigned.contains(&format!("self.{}", attr.name))
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2013_UNINITIALIZED_FIELD,
                            format!(
                                "el campo `{}` se lee antes de asignarse en `__init__`",
                                attr.name
                            ),
                        )
                        .with_label(attr.span, "campo no inicializado en todos los caminos"),
                    );
                    return Type::Error;
                }
                self.resolved_field_gets.insert(
                    expr_span,
                    ResolvedFieldAccess {
                        class_id: class_id.clone(),
                        field_index: field.index,
                        field_ty: field.ty.clone(),
                    },
                );
                field.ty
            }
            Type::Error => Type::Error,
            other => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0318_UNKNOWN_MEMBER,
                        format!("el tipo `{other}` no tiene miembros accesibles con `.`"),
                    )
                    .with_label(expr_span, "solo los objetos de una clase tienen campos"),
                );
                Type::Error
            }
        }
    }

    fn is_inside_own_class(&self, class_id: &ClassId) -> bool {
        self.current_method
            .as_ref()
            .is_some_and(|mctx| &mctx.class_id == class_id)
    }

    fn check_method_call(
        &mut self,
        object: &Expr,
        method: &Ident,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        let Some(target_mod) = self.resolve_module_receiver(object) else {
            let obj_ty = self.check_expr(object, None, flow);
            return self.check_instance_method_call(&obj_ty, method, args, call_span, flow);
        };

        let Some(target_model) = self
            .external_modules
            .and_then(|ext| ext.get(&target_mod))
            .cloned()
        else {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            return Type::Error;
        };

        let fn_name = &method.name;
        let exists = target_model.functions.contains_key(fn_name)
            || target_model.module_vars.contains_key(fn_name)
            || target_model.classes.contains_key(fn_name);

        if fn_name.starts_with('_') && exists {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2011_PRIVATE_SYMBOL,
                    format!("la función `{fn_name}` del módulo `{target_mod}` es privada"),
                )
                .with_label(
                    method.span,
                    "los símbolos con prefijo `_` no son visibles fuera de su módulo",
                ),
            );
            return Type::Error;
        }

        if let Some(class) = target_model.classes.get(fn_name) {
            return self.check_construction(class, args, call_span, flow);
        }

        if let Some(sig) = target_model.functions.get(fn_name) {
            self.resolved_calls.insert(
                call_span,
                QualifiedSymbol {
                    module: target_mod,
                    name: fn_name.clone(),
                },
            );
            return self.check_signature_args(sig, args, call_span, flow);
        }

        for arg in args {
            let _ = self.check_expr(arg, None, flow);
        }
        if target_model.module_vars.contains_key(fn_name) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0308_NOT_CALLABLE,
                    format!("`{target_mod}.{fn_name}` es una variable, no una función invocable"),
                )
                .with_label(method.span, "este símbolo no se puede llamar"),
            );
        } else {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E2001_UNDEFINED_NAME,
                    format!("el módulo `{target_mod}` no exporta ninguna función `{fn_name}`"),
                )
                .with_label(method.span, "función no definida en el módulo"),
            );
        }
        Type::Error
    }

    fn check_instance_method_call(
        &mut self,
        obj_ty: &Type,
        method: &Ident,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        match obj_ty {
            Type::Class(class_id) => {
                let Some(info) = self.class_info_for(class_id) else {
                    for arg in args {
                        let _ = self.check_expr(arg, None, flow);
                    }
                    return Type::Error;
                };
                let Some(sig) = info.methods.get(&method.name).cloned() else {
                    for arg in args {
                        let _ = self.check_expr(arg, None, flow);
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0318_UNKNOWN_MEMBER,
                            format!(
                                "la clase `{}` no declara ningún método `{}`",
                                class_id.name, method.name
                            ),
                        )
                        .with_label(method.span, "método desconocido"),
                    );
                    return Type::Error;
                };
                if method.name.starts_with('_') && !self.is_inside_own_class(class_id) {
                    for arg in args {
                        let _ = self.check_expr(arg, None, flow);
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E2011_PRIVATE_SYMBOL,
                            format!(
                                "el método `{}` de la clase `{}` es privado",
                                method.name, class_id.name
                            ),
                        )
                        .with_label(method.span, "no accesible fuera de la clase"),
                    );
                    return Type::Error;
                }
                let callee_key = format!("{}.{}", class_id.name, method.name);
                if let Some(ref mut fn_ctx) = self.current_fn {
                    fn_ctx.direct_calls.insert(callee_key);
                } else {
                    self.top_level_calls.push(TopLevelCallSite {
                        callee: callee_key,
                        span: call_span,
                        assigned_globals: flow.assigned.clone(),
                    });
                }
                self.resolved_method_calls.insert(
                    call_span,
                    ResolvedMethodCall {
                        class_id: class_id.clone(),
                        method_name: method.name.clone(),
                    },
                );
                self.check_signature_args(&sig, args, call_span, flow)
            }
            Type::Error => {
                for arg in args {
                    let _ = self.check_expr(arg, None, flow);
                }
                Type::Error
            }
            other => {
                for arg in args {
                    let _ = self.check_expr(arg, None, flow);
                }
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0318_UNKNOWN_MEMBER,
                        format!("el tipo `{other}` no tiene métodos invocables"),
                    )
                    .with_label(call_span, "solo los objetos de una clase tienen métodos"),
                );
                Type::Error
            }
        }
    }

    fn check_call(
        &mut self,
        callee: &Ident,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        // 1. Check if shadowed by a local, module, or imported variable/module (`E0308_NOT_CALLABLE`).
        let shadowed_var = if let Some(ref fn_ctx) = self.current_fn {
            fn_ctx.locals.contains_key(&callee.name)
                || fn_ctx.precollected_locals.contains(&callee.name)
                || self.module_vars.contains_key(&callee.name)
                || self.imported_vars.contains_key(&callee.name)
                || self.imported_module_aliases.contains_key(&callee.name)
                || self.imported_package_roots.contains_key(&callee.name)
        } else {
            self.module_vars.contains_key(&callee.name)
                || self.imported_vars.contains_key(&callee.name)
                || self.imported_module_aliases.contains_key(&callee.name)
                || self.imported_package_roots.contains_key(&callee.name)
        };

        if shadowed_var {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0308_NOT_CALLABLE,
                    format!("`{}` no es una función invocable", callee.name),
                )
                .with_label(callee.span, "este nombre no se puede llamar"),
            );
            return Type::Error;
        }

        // 1b. Construction of a locally declared or directly imported class.
        if let Some(info) = self.classes.get(&callee.name).cloned() {
            return self.check_construction(&info, args, call_span, flow);
        }
        if let Some(imp) = self.imported_classes.get(&callee.name).cloned() {
            return self.check_construction(&imp.info, args, call_span, flow);
        }

        // 2. Check module-defined user functions.
        if let Some(sig) = self.functions.get(&callee.name).cloned() {
            if let Some(ref mut fn_ctx) = self.current_fn {
                fn_ctx.direct_calls.insert(sig.name.clone());
            } else {
                self.top_level_calls.push(TopLevelCallSite {
                    callee: sig.name.clone(),
                    span: call_span,
                    assigned_globals: flow.assigned.clone(),
                });
            }
            return self.check_signature_args(&sig, args, call_span, flow);
        }

        // 2b. Check directly imported functions (`from mod import fn [as alias]`).
        if let Some(imp_fn) = self.imported_funcs.get(&callee.name).cloned() {
            self.resolved_calls.insert(
                call_span,
                QualifiedSymbol {
                    module: imp_fn.module,
                    name: imp_fn.original_name,
                },
            );
            return self.check_signature_args(&imp_fn.sig, args, call_span, flow);
        }

        // 3. Check builtin functions.
        if let Some(builtin) = Builtin::from_name(&callee.name) {
            return self.check_builtin_call(builtin, args, call_span, flow);
        }

        // 4. Unknown function name.
        for arg in args {
            let _ = self.check_expr(arg, None, flow);
        }
        self.diagnostics.push(
            Diagnostic::error(
                codes::E2001_UNDEFINED_NAME,
                format!("función `{}` no definida", callee.name),
            )
            .with_label(callee.span, "no existe ninguna función con este nombre"),
        );
        Type::Error
    }

    fn check_signature_args(
        &mut self,
        sig: &FuncSig,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        if args.len() != sig.params.len() {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0309_WRONG_ARITY,
                    format!(
                        "la función `{}` esperaba {} argumento(s), pero recibió {}",
                        sig.name,
                        sig.params.len(),
                        args.len()
                    ),
                )
                .with_label(call_span, "número de argumentos incorrecto"),
            );
            return sig.return_type.clone();
        }

        for (arg_expr, (_, param_ty)) in args.iter().zip(sig.params.iter()) {
            let actual_ty = self.check_expr(arg_expr, Some(param_ty), flow);
            let _ =
                self.check_assignable(param_ty, &actual_ty, arg_expr.span, AssignContext::Argument);
        }
        sig.return_type.clone()
    }

    fn check_builtin_call(
        &mut self,
        builtin: Builtin,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        // Fixed-signature Phase 11 standard-library functions (supports bidirectional `[]` typing).
        match builtin {
            Builtin::ParseInt
            | Builtin::Ord
            | Builtin::StrTrim
            | Builtin::StrUpper
            | Builtin::StrLower
            | Builtin::ReadFile
            | Builtin::FileExists
            | Builtin::Panic
            | Builtin::ParseFloat => {
                let ret = match builtin {
                    Builtin::ParseInt | Builtin::Ord => Type::Int,
                    Builtin::ParseFloat => Type::Float,
                    Builtin::FileExists => Type::Bool,
                    Builtin::Panic => Type::None,
                    _ => Type::Str,
                };
                return self.check_fixed_builtin(
                    builtin.as_str(),
                    args,
                    call_span,
                    &[Type::Str],
                    ret,
                    flow,
                );
            }
            Builtin::Chr => {
                return self.check_fixed_builtin(
                    "chr",
                    args,
                    call_span,
                    &[Type::Int],
                    Type::Str,
                    flow,
                );
            }
            Builtin::StrStartsWith
            | Builtin::StrEndsWith
            | Builtin::StrContains
            | Builtin::StrFind
            | Builtin::StrSplit
            | Builtin::WriteFile
            | Builtin::AppendFile => {
                let ret = match builtin {
                    Builtin::StrFind => Type::Int,
                    Builtin::StrSplit => Type::List(Box::new(Type::Str)),
                    Builtin::WriteFile | Builtin::AppendFile => Type::None,
                    _ => Type::Bool,
                };
                return self.check_fixed_builtin(
                    builtin.as_str(),
                    args,
                    call_span,
                    &[Type::Str, Type::Str],
                    ret,
                    flow,
                );
            }
            Builtin::StrReplace => {
                return self.check_fixed_builtin(
                    "str_replace",
                    args,
                    call_span,
                    &[Type::Str, Type::Str, Type::Str],
                    Type::Str,
                    flow,
                );
            }
            Builtin::StrSlice => {
                return self.check_fixed_builtin(
                    "str_slice",
                    args,
                    call_span,
                    &[Type::Str, Type::Int, Type::Int],
                    Type::Str,
                    flow,
                );
            }
            Builtin::StrJoin => {
                return self.check_fixed_builtin(
                    "str_join",
                    args,
                    call_span,
                    &[Type::List(Box::new(Type::Str)), Type::Str],
                    Type::Str,
                    flow,
                );
            }
            Builtin::PowInt => {
                return self.check_fixed_builtin(
                    "pow_int",
                    args,
                    call_span,
                    &[Type::Int, Type::Int],
                    Type::Int,
                    flow,
                );
            }
            Builtin::PowFloat => {
                return self.check_fixed_builtin(
                    "pow_float",
                    args,
                    call_span,
                    &[Type::Float, Type::Float],
                    Type::Float,
                    flow,
                );
            }
            Builtin::Sqrt | Builtin::Floor | Builtin::Ceil | Builtin::Round => {
                let ret = if builtin == Builtin::Sqrt {
                    Type::Float
                } else {
                    Type::Int
                };
                return self.check_fixed_builtin(
                    builtin.as_str(),
                    args,
                    call_span,
                    &[Type::Float],
                    ret,
                    flow,
                );
            }
            Builtin::ClampInt => {
                return self.check_fixed_builtin(
                    "clamp_int",
                    args,
                    call_span,
                    &[Type::Int, Type::Int, Type::Int],
                    Type::Int,
                    flow,
                );
            }
            Builtin::ClampFloat => {
                return self.check_fixed_builtin(
                    "clamp_float",
                    args,
                    call_span,
                    &[Type::Float, Type::Float, Type::Float],
                    Type::Float,
                    flow,
                );
            }
            Builtin::AssertTrue => {
                return self.check_fixed_builtin(
                    "assert_true",
                    args,
                    call_span,
                    &[Type::Bool, Type::Str],
                    Type::None,
                    flow,
                );
            }
            Builtin::ListConcat => {
                return self.check_list_concat_call(args, call_span, flow);
            }
            Builtin::ListPush => {
                return self.check_list_push_call(args, call_span, flow);
            }
            _ => {}
        }

        let arg_types: Vec<Type> = args
            .iter()
            .map(|arg| self.check_expr(arg, None, flow))
            .collect();

        match builtin {
            Builtin::Bool => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0307_INVALID_CONVERSION,
                        "la conversión `bool(...)` no está admitida en Pyzen 0.1",
                    )
                    .with_label(call_span, "usa una comparación explícita como `x != 0`"),
                );
                Type::Error
            }

            Builtin::Input => {
                if !args.is_empty() {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            "`input()` no acepta argumentos en Pyzen 0.1",
                        )
                        .with_label(call_span, "llama a `input()` sin argumentos"),
                    );
                }
                Type::Str
            }

            Builtin::Print | Builtin::Eprint => {
                let fn_name = builtin.as_str();
                if args.len() != 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`{fn_name}` espera exactamente 1 argumento en Pyzen 0.1, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(call_span, "número de argumentos incorrecto"),
                    );
                    return Type::None;
                }
                let ty = &arg_types[0];
                if !ty.contains_error()
                    && !matches!(ty, Type::Int | Type::Float | Type::Bool | Type::Str)
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!("`{fn_name}` no admite argumentos de tipo `{ty}` en Pyzen 0.1"),
                        )
                        .with_label(
                            args[0].span,
                            "solo se admite `int`, `float`, `bool` o `str`",
                        ),
                    );
                }
                Type::None
            }

            Builtin::Len => {
                if args.len() != 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`len` espera exactamente 1 argumento, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(call_span, "número de argumentos incorrecto"),
                    );
                    return Type::Int;
                }
                let ty = &arg_types[0];
                if !ty.contains_error() && !matches!(ty, Type::Str | Type::List(_) | Type::Tuple(_))
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!("`len` no admite valores de tipo `{ty}`"),
                        )
                        .with_label(args[0].span, "se esperaba `str`, `list[T]` o `tuple[...]`"),
                    );
                }
                Type::Int
            }

            Builtin::Range => {
                if args.is_empty() || args.len() > 3 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`range` acepta de 1 a 3 argumentos enteros, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(
                            call_span,
                            "usa `range(stop)`, `range(start, stop)` o `range(start, stop, step)`",
                        ),
                    );
                    return Type::Range;
                }
                for (arg_expr, ty) in args.iter().zip(arg_types.iter()) {
                    if !ty.contains_error() && *ty != Type::Int {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!(
                                    "los argumentos de `range` deben ser `int`, se recibió `{ty}`"
                                ),
                            )
                            .with_label(arg_expr.span, "se esperaba `int`"),
                        );
                    }
                }
                Type::Range
            }

            Builtin::Int => {
                if args.len() != 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`int` espera exactamente 1 argumento, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(call_span, "número de argumentos incorrecto"),
                    );
                    return Type::Int;
                }
                let ty = &arg_types[0];
                if !ty.contains_error() && !matches!(ty, Type::Int | Type::Float) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0307_INVALID_CONVERSION,
                            format!("no se admite convertir `{ty}` a `int` en Pyzen 0.1"),
                        )
                        .with_label(args[0].span, "conversión no admitida"),
                    );
                }
                Type::Int
            }

            Builtin::Float => {
                if args.len() != 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`float` espera exactamente 1 argumento, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(call_span, "número de argumentos incorrecto"),
                    );
                    return Type::Float;
                }
                let ty = &arg_types[0];
                if !ty.contains_error() && !matches!(ty, Type::Int | Type::Float) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0307_INVALID_CONVERSION,
                            format!("no se admite convertir `{ty}` a `float` en Pyzen 0.1"),
                        )
                        .with_label(args[0].span, "conversión no admitida"),
                    );
                }
                Type::Float
            }

            Builtin::Str => {
                if args.len() != 1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0309_WRONG_ARITY,
                            format!(
                                "`str` espera exactamente 1 argumento, recibió {}",
                                args.len()
                            ),
                        )
                        .with_label(call_span, "número de argumentos incorrecto"),
                    );
                    return Type::Str;
                }
                let ty = &arg_types[0];
                if !ty.contains_error()
                    && !matches!(ty, Type::Int | Type::Float | Type::Bool | Type::Str)
                {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0307_INVALID_CONVERSION,
                            format!("no se admite convertir `{ty}` a `str` en Pyzen 0.1"),
                        )
                        .with_label(args[0].span, "conversión no admitida"),
                    );
                }
                Type::Str
            }

            Builtin::ListPop => {
                if args.len() != 1 {
                    self.emit_arity_error("list_pop", 1, args.len(), call_span);
                    return Type::Error;
                }
                match &arg_types[0] {
                    Type::List(inner) => (**inner).clone(),
                    ty if ty.contains_error() => Type::Error,
                    ty => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!("`list_pop` requiere `list[T]`, se recibió `{ty}`"),
                            )
                            .with_label(args[0].span, "se esperaba una lista"),
                        );
                        Type::Error
                    }
                }
            }

            Builtin::ListSlice => {
                if args.len() != 3 {
                    self.emit_arity_error("list_slice", 3, args.len(), call_span);
                    return Type::Error;
                }
                let res_ty = match &arg_types[0] {
                    Type::List(inner) => Type::List(inner.clone()),
                    ty if ty.contains_error() => Type::Error,
                    ty => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!("`list_slice` requiere `list[T]`, se recibió `{ty}`"),
                            )
                            .with_label(args[0].span, "se esperaba una lista"),
                        );
                        Type::Error
                    }
                };
                for idx in [1usize, 2usize] {
                    let ity = &arg_types[idx];
                    if !ity.contains_error() && *ity != Type::Int {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!(
                                    "los índices de `list_slice` deben ser `int`, se recibió `{ity}`"
                                ),
                            )
                            .with_label(args[idx].span, "se esperaba `int`"),
                        );
                    }
                }
                res_ty
            }

            Builtin::TupleToList => {
                if args.len() != 1 {
                    self.emit_arity_error("tuple_to_list", 1, args.len(), call_span);
                    return Type::Error;
                }
                match &arg_types[0] {
                    Type::Tuple(elems) => {
                        let Some(first) = elems.first() else {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0313_TUPLE_MISMATCH,
                                    "no se puede convertir una tupla vacía `tuple[]` con `tuple_to_list`",
                                )
                                .with_label(args[0].span, "la tupla vacía no tiene tipo de elemento"),
                            );
                            return Type::Error;
                        };
                        if elems.iter().all(|t| t == first) {
                            Type::List(Box::new(first.clone()))
                        } else {
                            self.diagnostics.push(
                                Diagnostic::error(
                                    codes::E0313_TUPLE_MISMATCH,
                                    format!(
                                        "`tuple_to_list` requiere una tupla homogénea, se recibió `{}`",
                                        arg_types[0]
                                    ),
                                )
                                .with_label(
                                    args[0].span,
                                    "todos los elementos deben tener el mismo tipo",
                                ),
                            );
                            Type::Error
                        }
                    }
                    ty if ty.contains_error() => Type::Error,
                    ty => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!(
                                    "`tuple_to_list` requiere `tuple[T, ...]`, se recibió `{ty}`"
                                ),
                            )
                            .with_label(args[0].span, "se esperaba una tupla homogénea"),
                        );
                        Type::Error
                    }
                }
            }

            Builtin::Abs => {
                if args.len() != 1 {
                    self.emit_arity_error("abs", 1, args.len(), call_span);
                    return Type::Error;
                }
                match &arg_types[0] {
                    Type::Int => Type::Int,
                    Type::Float => Type::Float,
                    ty if ty.contains_error() => Type::Error,
                    ty => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!("`abs` solo admite `int` o `float`, se recibió `{ty}`"),
                            )
                            .with_label(args[0].span, "se esperaba `int` o `float`"),
                        );
                        Type::Error
                    }
                }
            }

            Builtin::Min | Builtin::Max => {
                let fn_name = builtin.as_str();
                if args.len() != 2 {
                    self.emit_arity_error(fn_name, 2, args.len(), call_span);
                    return Type::Error;
                }
                let t0 = &arg_types[0];
                let t1 = &arg_types[1];
                if t0.contains_error() || t1.contains_error() {
                    return Type::Error;
                }
                if !matches!(t0, Type::Int | Type::Float) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!("`{fn_name}` solo admite `int` o `float`, se recibió `{t0}`"),
                        )
                        .with_label(args[0].span, "se esperaba `int` o `float`"),
                    );
                    return Type::Error;
                }
                if t0 != t1 {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!(
                                "ambos argumentos de `{fn_name}` deben tener el mismo tipo (`{t0}` frente a `{t1}`)"
                            ),
                        )
                        .with_label(args[1].span, format!("se esperaba `{t0}`")),
                    );
                    return Type::Error;
                }
                t0.clone()
            }

            Builtin::Sum => {
                if args.len() != 1 {
                    self.emit_arity_error("sum", 1, args.len(), call_span);
                    return Type::Error;
                }
                match &arg_types[0] {
                    Type::List(inner) if **inner == Type::Int => Type::Int,
                    Type::List(inner) if **inner == Type::Float => Type::Float,
                    ty if ty.contains_error() => Type::Error,
                    ty => {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0302_TYPE_MISMATCH_ARGUMENT,
                                format!(
                                    "`sum` requiere `list[int]` o `list[float]`, se recibió `{ty}`"
                                ),
                            )
                            .with_label(args[0].span, "se esperaba `list[int]` o `list[float]`"),
                        );
                        Type::Error
                    }
                }
            }

            _ => Type::Error,
        }
    }

    fn emit_arity_error(&mut self, fn_name: &str, expected: usize, actual: usize, span: Span) {
        let noun = if expected == 1 {
            "argumento"
        } else {
            "argumentos"
        };
        self.diagnostics.push(
            Diagnostic::error(
                codes::E0309_WRONG_ARITY,
                format!("`{fn_name}` espera exactamente {expected} {noun}, recibió {actual}"),
            )
            .with_label(span, "número de argumentos incorrecto"),
        );
    }

    fn check_fixed_builtin(
        &mut self,
        fn_name: &str,
        args: &[Expr],
        call_span: Span,
        param_tys: &[Type],
        ret_ty: Type,
        flow: &mut FlowState,
    ) -> Type {
        if args.len() != param_tys.len() {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.emit_arity_error(fn_name, param_tys.len(), args.len(), call_span);
            return ret_ty;
        }

        for (arg_expr, expected_ty) in args.iter().zip(param_tys.iter()) {
            let actual = self.check_expr(arg_expr, Some(expected_ty), flow);
            if !actual.contains_error() && actual != *expected_ty {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0302_TYPE_MISMATCH_ARGUMENT,
                        format!(
                            "argumento incompatible en `{fn_name}`: se esperaba `{expected_ty}`, se recibió `{actual}`"
                        ),
                    )
                    .with_label(arg_expr.span, format!("se esperaba `{expected_ty}`")),
                );
            }
        }
        ret_ty
    }

    fn check_list_push_call(
        &mut self,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        if args.len() != 2 {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.emit_arity_error("list_push", 2, args.len(), call_span);
            return Type::None;
        }
        let list_ty = self.check_expr(&args[0], None, flow);
        match list_ty {
            Type::List(elem_ty) => {
                let val_ty = self.check_expr(&args[1], Some(&elem_ty), flow);
                if !val_ty.contains_error() && !elem_ty.contains_error() && val_ty != *elem_ty {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!(
                                "`list_push` esperaba elemento de tipo `{elem_ty}`, se recibió `{val_ty}`"
                            ),
                        )
                        .with_label(args[1].span, format!("se esperaba `{elem_ty}`")),
                    );
                }
            }
            ty if ty.contains_error() => {
                let _ = self.check_expr(&args[1], None, flow);
            }
            ty => {
                let _ = self.check_expr(&args[1], None, flow);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0302_TYPE_MISMATCH_ARGUMENT,
                        format!("`list_push` requiere `list[T]` como primer argumento, se recibió `{ty}`"),
                    )
                    .with_label(args[0].span, "se esperaba una lista"),
                );
            }
        }
        Type::None
    }

    fn check_list_concat_call(
        &mut self,
        args: &[Expr],
        call_span: Span,
        flow: &mut FlowState,
    ) -> Type {
        if args.len() != 2 {
            for arg in args {
                let _ = self.check_expr(arg, None, flow);
            }
            self.emit_arity_error("list_concat", 2, args.len(), call_span);
            return Type::Error;
        }
        let a_ty = self.check_expr(&args[0], None, flow);
        match &a_ty {
            Type::List(_) => {
                let b_ty = self.check_expr(&args[1], Some(&a_ty), flow);
                if !b_ty.contains_error() && !a_ty.contains_error() && b_ty != a_ty {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0302_TYPE_MISMATCH_ARGUMENT,
                            format!(
                                "`list_concat` requiere dos listas del mismo tipo (`{a_ty}` frente a `{b_ty}`)"
                            ),
                        )
                        .with_label(args[1].span, format!("se esperaba `{a_ty}`")),
                    );
                    return Type::Error;
                }
                a_ty
            }
            ty if ty.contains_error() => {
                let _ = self.check_expr(&args[1], None, flow);
                Type::Error
            }
            ty => {
                let _ = self.check_expr(&args[1], None, flow);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0302_TYPE_MISMATCH_ARGUMENT,
                        format!("`list_concat` requiere `list[T]`, se recibió `{ty}`"),
                    )
                    .with_label(args[0].span, "se esperaba una lista"),
                );
                Type::Error
            }
        }
    }

    fn resolve_iterable_element(&mut self, iter_ty: &Type, span: Span) -> Type {
        if iter_ty.contains_error() {
            return Type::Error;
        }
        match iter_ty {
            Type::Range => Type::Int,
            Type::List(elem) => (**elem).clone(),
            Type::Tuple(elems) => {
                let Some(first) = elems.first() else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0313_TUPLE_MISMATCH,
                            "no se puede iterar sobre una tupla vacía `tuple[]`",
                        )
                        .with_label(span, "la tupla vacía no tiene tipo de elemento"),
                    );
                    return Type::Error;
                };
                if elems.iter().all(|t| t == first) {
                    first.clone()
                } else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0313_TUPLE_MISMATCH,
                            format!(
                                "no se puede iterar sobre una tupla heterogénea `{iter_ty}` en Pyzen 0.1"
                            ),
                        )
                        .with_label(
                            span,
                            "todos los elementos de una tupla iterada deben tener el mismo tipo",
                        ),
                    );
                    Type::Error
                }
            }
            other => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0316_NOT_ITERABLE,
                        format!("el tipo `{other}` no es iterable en un bucle `for`"),
                    )
                    .with_label(
                        span,
                        "solo se puede iterar sobre `range`, `list[T]` o tuplas homogéneas",
                    ),
                );
                Type::Error
            }
        }
    }

    fn require_bool_condition(&mut self, cond_ty: &Type, span: Span, construct: &str) {
        if !cond_ty.contains_error() && *cond_ty != Type::Bool {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0305_NON_BOOL_CONDITION,
                    format!("la condición de {construct} debe ser `bool`, se recibió `{cond_ty}`"),
                )
                .with_label(
                    span,
                    "Pyzen no convierte valores a `bool` de forma implícita",
                ),
            );
        }
    }

    fn check_assignable(
        &mut self,
        expected: &Type,
        actual: &Type,
        span: Span,
        context: AssignContext,
    ) -> bool {
        if expected.contains_error() || actual.contains_error() {
            return true;
        }
        if expected == actual {
            return true;
        }

        match context {
            AssignContext::AssignOrDecl => {
                if matches!((expected, actual), (Type::Tuple(_), Type::Tuple(_))) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0313_TUPLE_MISMATCH,
                            format!(
                                "tupla incompatible: se esperaba `{expected}`, se recibió `{actual}`"
                            ),
                        )
                        .with_label(span, format!("se esperaba `{expected}`")),
                    );
                } else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0301_TYPE_MISMATCH_ASSIGNMENT,
                            format!(
                                "tipo incompatible en la asignación: se esperaba `{expected}`, se recibió `{actual}`"
                            ),
                        )
                        .with_label(
                            span,
                            format!("se esperaba `{expected}`, se recibió `{actual}`"),
                        ),
                    );
                }
            }
            AssignContext::Argument => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0302_TYPE_MISMATCH_ARGUMENT,
                        format!(
                            "tipo de argumento incompatible: se esperaba `{expected}`, se recibió `{actual}`"
                        ),
                    )
                    .with_label(
                        span,
                        format!("se esperaba `{expected}`, se recibió `{actual}`"),
                    ),
                );
            }
            AssignContext::Return => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0303_TYPE_MISMATCH_RETURN,
                        format!(
                            "tipo de retorno incompatible: se esperaba `{expected}`, se recibió `{actual}`"
                        ),
                    )
                    .with_label(
                        span,
                        format!("se esperaba `{expected}`, se recibió `{actual}`"),
                    ),
                );
            }
        }
        false
    }

    fn resolve_type(&mut self, ty_expr: &TypeExpr) -> Type {
        match &ty_expr.kind {
            TypeExprKind::None => Type::None,
            TypeExprKind::Error => Type::Error,
            TypeExprKind::List(inner) => {
                let elem = self.resolve_type(inner);
                if elem.is_error() {
                    Type::Error
                } else {
                    Type::List(Box::new(elem))
                }
            }
            TypeExprKind::Tuple(items) => {
                let resolved: Vec<Type> = items.iter().map(|t| self.resolve_type(t)).collect();
                if resolved.iter().any(Type::is_error) {
                    Type::Error
                } else {
                    Type::Tuple(resolved)
                }
            }
            TypeExprKind::Named(ident) => match ident.name.as_str() {
                "int" => Type::Int,
                "float" => Type::Float,
                "bool" => Type::Bool,
                "str" => Type::Str,
                "range" => Type::Range,
                other => {
                    if let Some(class) = self.classes.get(other) {
                        return Type::Class(class.id.clone());
                    }
                    if let Some(imp) = self.imported_classes.get(other) {
                        return Type::Class(imp.info.id.clone());
                    }
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0306_UNKNOWN_TYPE,
                            format!("tipo desconocido `{other}`"),
                        )
                        .with_label(
                            ident.span,
                            "los tipos admitidos son `int`, `float`, `bool`, `str`, `None`, `range`, `list[T]`, `tuple[...]` o una clase declarada",
                        ),
                    );
                    Type::Error
                }
            },
            TypeExprKind::Qualified(segments) => {
                let span = ty_expr.span;
                let Some((class_name, module_segments)) = segments.split_last() else {
                    return Type::Error;
                };
                let raw_mod = module_segments
                    .iter()
                    .map(|id| id.name.as_str())
                    .collect::<Vec<_>>()
                    .join(".");
                let canonical = self
                    .imported_module_aliases
                    .get(&raw_mod)
                    .map(|(target, _)| target.clone())
                    .unwrap_or_else(|| self.canonical_import_id(&raw_mod));
                let found = self
                    .external_modules
                    .and_then(|ext| ext.get(&canonical))
                    .and_then(|model| model.classes.get(&class_name.name))
                    .cloned();
                if let Some(class) = found {
                    Type::Class(class.id)
                } else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0306_UNKNOWN_TYPE,
                            format!("tipo desconocido `{}.{}`", raw_mod, class_name.name),
                        )
                        .with_label(span, "el módulo no declara esa clase"),
                    );
                    Type::Error
                }
            }
        }
    }

    fn existing_binding_in_current_scope(&self, name: &str) -> Option<Span> {
        if let Some(ref fn_ctx) = self.current_fn {
            fn_ctx.locals.get(name).map(|v| v.decl_span)
        } else {
            self.existing_top_level_binding(name)
        }
    }

    fn lookup_var_in_current_scope(&self, name: &str) -> Option<VarSymbol> {
        if let Some(ref fn_ctx) = self.current_fn {
            fn_ctx.locals.get(name).cloned()
        } else {
            self.module_vars.get(name).cloned()
        }
    }

    fn insert_var_in_current_scope(&mut self, name: String, symbol: VarSymbol) {
        if let Some(ref mut fn_ctx) = self.current_fn {
            fn_ctx.locals.insert(name, symbol);
        } else {
            self.module_vars.insert(name, symbol);
        }
    }

    fn emit_unreachable(&mut self, span: Span) {
        self.diagnostics.push(
            Diagnostic::warning(codes::W2001_UNREACHABLE_CODE, "código inalcanzable").with_label(
                span,
                "esta instrucción nunca se ejecutará tras `return`, `break` o `continue`",
            ),
        );
    }
}

fn collect_assigned_names_in_block(block: &Block, names: &mut BTreeSet<String>) {
    for stmt in &block.statements {
        match &stmt.kind {
            StmtKind::VarDecl { name, .. } => {
                names.insert(name.name.clone());
            }
            StmtKind::Assign {
                target: AssignTarget::Name(name),
                ..
            } => {
                names.insert(name.name.clone());
            }
            StmtKind::If {
                branches,
                else_body,
            } => {
                for branch in branches {
                    collect_assigned_names_in_block(&branch.body, names);
                }
                if let Some(else_block) = else_body {
                    collect_assigned_names_in_block(else_block, names);
                }
            }
            StmtKind::While { body, .. } => {
                collect_assigned_names_in_block(body, names);
            }
            StmtKind::For { target, body, .. } => {
                names.insert(target.name.clone());
                collect_assigned_names_in_block(body, names);
            }
            _ => {}
        }
    }
}

fn is_self_expr(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Name(ident) if ident.name == "self")
}

fn join_module_idents(segments: &[Ident]) -> String {
    segments
        .iter()
        .map(|id| id.name.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn extract_dotted_expr_path(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Name(id) => Some(id.name.clone()),
        ExprKind::Attr { object, attr } => {
            let mut prefix = extract_dotted_expr_path(object)?;
            prefix.push('.');
            prefix.push_str(&attr.name);
            Some(prefix)
        }
        _ => None,
    }
}
