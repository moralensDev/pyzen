//! Translation from verified `pyzen-ir` modules to Cranelift CLIF and native object bytes.

use std::collections::BTreeMap;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    Block as ClifBlock, FuncRef, InstBuilder, MemFlags, TrapCode, Type as ClifType, Value, types,
};
use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, FuncId as ClifFuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{
    BasicBlock, BlockId, ConstValue, FuncId, GlobalId, InstKind, IrBinOp, IrBuiltin, IrCmpDomain,
    IrCmpOp, IrFunction, IrModule, IrType, IrUnaryOp, LocalId, TempId, Terminator,
};
use pyzen_source::{SourceFile, Span};
use target_lexicon::Triple;

use crate::abi::{
    MODULE_INIT_SYMBOL, RuntimeSymbol, clif_type, function_signature, mangle_global_slot,
    mangle_user_function, storage_size_bytes,
};

pub(crate) fn build_host_isa() -> Result<OwnedTargetIsa, Diagnostic> {
    let mut flag_builder = settings::builder();
    let _ = flag_builder.set("opt_level", "speed");
    let _ = flag_builder.set("is_pic", "true");
    let flags = settings::Flags::new(flag_builder);

    let isa_builder = cranelift_native::builder().map_err(|msg| {
        Diagnostic::error(
            codes::E5002_CODEGEN_FAILURE,
            format!("arquitectura anfitriona no soportada por Cranelift: {msg}"),
        )
    })?;

    isa_builder.finish(flags).map_err(|err| {
        Diagnostic::error(
            codes::E5002_CODEGEN_FAILURE,
            format!("fallo al inicializar TargetIsa nativo: {err}"),
        )
    })
}

pub(crate) fn build_target_isa(triple: Triple) -> Result<OwnedTargetIsa, Diagnostic> {
    let mut flag_builder = settings::builder();
    let _ = flag_builder.set("opt_level", "speed");
    let _ = flag_builder.set("is_pic", "true");
    let flags = settings::Flags::new(flag_builder);

    cranelift_codegen::isa::lookup(triple)
        .map_err(|err| {
            Diagnostic::error(
                codes::E5002_CODEGEN_FAILURE,
                format!("triple de destino no soportado por Cranelift: {err}"),
            )
        })?
        .finish(flags)
        .map_err(|err| {
            Diagnostic::error(
                codes::E5002_CODEGEN_FAILURE,
                format!("fallo al configurar TargetIsa: {err}"),
            )
        })
}

pub(crate) fn emit_object(
    ir_module: &IrModule,
    source: Option<&SourceFile>,
    module_name: &str,
    isa: OwnedTargetIsa,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let call_conv = isa.default_call_conv();
    let ptr_ty = isa.pointer_type();

    let obj_builder = ObjectBuilder::new(
        isa,
        module_name.as_bytes().to_vec(),
        cranelift_module::default_libcall_names(),
    )
    .map_err(|err| {
        vec![Diagnostic::error(
            codes::E5002_CODEGEN_FAILURE,
            format!("fallo al inicializar ObjectBuilder: {err}"),
        )]
    })?;

    let mut obj_module = ObjectModule::new(obj_builder);

    // 1. Declare and zero-initialize all module-level global variable slots in `.bss`.
    let mut global_data_ids: BTreeMap<GlobalId, (DataId, IrType)> = BTreeMap::new();
    let mut data_desc = DataDescription::new();

    for global in &ir_module.globals {
        let Some(size) = storage_size_bytes(&global.ty) else {
            return Err(vec![Diagnostic::error(
                codes::E5001_UNSUPPORTED_TYPE,
                format!("tipo global `{}` no soportado en Fase 7", global.ty),
            )]);
        };
        let sym_name = mangle_global_slot(global.id.0, &global.name);
        let data_id = obj_module
            .declare_data(&sym_name, Linkage::Local, true, false)
            .map_err(|err| {
                vec![codegen_err(format!(
                    "error declarando global `{sym_name}`: {err}"
                ))]
            })?;

        data_desc.clear();
        data_desc.define_zeroinit(size);
        if size >= 8 {
            data_desc.set_align(8);
        }
        obj_module.define_data(data_id, &data_desc).map_err(|err| {
            vec![codegen_err(format!(
                "error definiendo global `{sym_name}`: {err}"
            ))]
        })?;

        global_data_ids.insert(global.id, (data_id, global.ty.clone()));
    }

    // 2. Declare all IR functions upfront (enables recursion and forward calls).
    let mut clif_func_ids: BTreeMap<FuncId, ClifFuncId> = BTreeMap::new();
    for func in &ir_module.functions {
        let is_entry = func.id == ir_module.entry_func;
        let sym_name = if is_entry {
            MODULE_INIT_SYMBOL.to_owned()
        } else {
            mangle_user_function(&func.name)
        };
        let Some(sig) = function_signature(func, is_entry, call_conv) else {
            return Err(vec![Diagnostic::error(
                codes::E5001_UNSUPPORTED_TYPE,
                format!("firma no soportada en `{}`", func.name),
            )]);
        };
        let fid = obj_module
            .declare_function(&sym_name, Linkage::Export, &sig)
            .map_err(|err| {
                vec![codegen_err(format!(
                    "error declarando función `{sym_name}`: {err}"
                ))]
            })?;
        clif_func_ids.insert(func.id, fid);
    }

    // 3. Declare external runtime functions (`Linkage::Import`).
    let mut rt_func_ids: BTreeMap<RuntimeSymbol, ClifFuncId> = BTreeMap::new();
    for rt in [
        RuntimeSymbol::PrintInt,
        RuntimeSymbol::PrintFloat,
        RuntimeSymbol::PrintBool,
        RuntimeSymbol::TrapDivZero,
        RuntimeSymbol::TrapOverflow,
    ] {
        let sig = rt.signature(call_conv);
        let fid = obj_module
            .declare_function(rt.symbol_name(), Linkage::Import, &sig)
            .map_err(|err| {
                vec![codegen_err(format!(
                    "error declarando símbolo de runtime `{}`: {err}",
                    rt.symbol_name()
                ))]
            })?;
        rt_func_ids.insert(rt, fid);
    }

    // 4. Translate and compile each IR function into native machine code.
    let mut ctx = obj_module.make_context();
    let mut fn_builder_ctx = FunctionBuilderContext::new();

    for func in &ir_module.functions {
        let is_entry = func.id == ir_module.entry_func;
        let clif_fid = clif_func_ids[&func.id];
        let Some(sig) = function_signature(func, is_entry, call_conv) else {
            return Err(vec![codegen_err("firma inválida en traducción")]);
        };

        obj_module.clear_context(&mut ctx);
        ctx.func.signature = sig;

        translate_function(
            func,
            is_entry,
            ptr_ty,
            source,
            &mut obj_module,
            &mut ctx.func,
            &mut fn_builder_ctx,
            &global_data_ids,
            &clif_func_ids,
            &rt_func_ids,
        )?;

        obj_module
            .define_function(clif_fid, &mut ctx)
            .map_err(|err| {
                vec![
                    Diagnostic::error(
                        codes::E5002_CODEGEN_FAILURE,
                        format!("Cranelift falló al compilar `{}`: {err}", func.name),
                    )
                    .with_label(func.span, "error interno de generación de código máquina"),
                ]
            })?;
    }

    // 5. Emit the final ELF / COFF / Mach-O object file bytes.
    let product = obj_module.finish();
    product.emit().map_err(|err| {
        vec![Diagnostic::error(
            codes::E5002_CODEGEN_FAILURE,
            format!("fallo al serializar el archivo objeto nativo: {err}"),
        )]
    })
}

#[allow(clippy::too_many_arguments)]
fn translate_function(
    func: &IrFunction,
    is_entry: bool,
    ptr_ty: ClifType,
    source: Option<&SourceFile>,
    obj_module: &mut ObjectModule,
    clif_func: &mut cranelift_codegen::ir::Function,
    fn_builder_ctx: &mut FunctionBuilderContext,
    global_data_ids: &BTreeMap<GlobalId, (DataId, IrType)>,
    clif_func_ids: &BTreeMap<FuncId, ClifFuncId>,
    rt_func_ids: &BTreeMap<RuntimeSymbol, ClifFuncId>,
) -> Result<(), Vec<Diagnostic>> {
    // Pre-import module-level references inside `clif_func` before borrowing it in FunctionBuilder.
    let mut global_gv_map = BTreeMap::new();
    for (&gid, &(data_id, ref gty)) in global_data_ids {
        let gv = obj_module.declare_data_in_func(data_id, clif_func);
        global_gv_map.insert(gid, (gv, gty.clone()));
    }

    let mut func_ref_map: BTreeMap<FuncId, FuncRef> = BTreeMap::new();
    for (&ir_fid, &clif_fid) in clif_func_ids {
        let fref = obj_module.declare_func_in_func(clif_fid, clif_func);
        func_ref_map.insert(ir_fid, fref);
    }

    let mut rt_ref_map: BTreeMap<RuntimeSymbol, FuncRef> = BTreeMap::new();
    for (&rt_sym, &clif_fid) in rt_func_ids {
        let fref = obj_module.declare_func_in_func(clif_fid, clif_func);
        rt_ref_map.insert(rt_sym, fref);
    }

    let mut builder = FunctionBuilder::new(clif_func, fn_builder_ctx);

    // 1. Create Cranelift basic blocks matching `func.blocks`.
    let mut clif_blocks: BTreeMap<BlockId, ClifBlock> = BTreeMap::new();
    for block in &func.blocks {
        clif_blocks.insert(block.id, builder.create_block());
    }

    let entry_clif = clif_blocks[&func.entry];
    builder.append_block_params_for_function_params(entry_clif);
    builder.switch_to_block(entry_clif);

    // 2. Declare all local variable slots via `cranelift-frontend` (automatic SSA construction!).
    let mut local_vars: BTreeMap<LocalId, (Variable, ClifType)> = BTreeMap::new();
    for (idx, slot) in func.locals.iter().enumerate() {
        let Some(vty) = clif_type(&slot.ty) else {
            return Err(vec![codegen_err("tipo local no soportado en traducción")]);
        };
        let var = Variable::from_u32(u32::try_from(idx).unwrap_or(u32::MAX));
        builder.declare_var(var, vty);
        // Zero-initialize every local slot on entry so Cranelift SSA never sees undef on dead paths.
        let zero_val = zero_value(&mut builder, vty);
        builder.def_var(var, zero_val);
        local_vars.insert(slot.id, (var, vty));
    }

    // Bind incoming function parameters into their corresponding `LocalId` slots.
    let entry_params: Vec<Value> = builder.block_params(entry_clif).to_vec();
    for ((local_id, _), param_val) in func.params.iter().zip(entry_params) {
        if let Some(&(var, _)) = local_vars.get(local_id) {
            builder.def_var(var, param_val);
        }
    }

    // 3. Translate every basic block in order.
    let mut translator = BlockTranslator {
        func,
        is_entry,
        ptr_ty,
        source,
        builder,
        clif_blocks,
        local_vars,
        global_gv_map,
        func_ref_map,
        rt_ref_map,
    };

    for block in &func.blocks {
        translator.translate_block(block)?;
    }

    translator.builder.seal_all_blocks();
    translator.builder.finalize();
    Ok(())
}

struct BlockTranslator<'a, 'b> {
    func: &'a IrFunction,
    is_entry: bool,
    ptr_ty: ClifType,
    source: Option<&'a SourceFile>,
    builder: FunctionBuilder<'b>,
    clif_blocks: BTreeMap<BlockId, ClifBlock>,
    local_vars: BTreeMap<LocalId, (Variable, ClifType)>,
    global_gv_map: BTreeMap<GlobalId, (cranelift_codegen::ir::GlobalValue, IrType)>,
    func_ref_map: BTreeMap<FuncId, FuncRef>,
    rt_ref_map: BTreeMap<RuntimeSymbol, FuncRef>,
}

impl BlockTranslator<'_, '_> {
    fn translate_block(&mut self, block: &BasicBlock) -> Result<(), Vec<Diagnostic>> {
        let clif_bb = self.clif_blocks[&block.id];
        if block.id != self.func.entry {
            self.builder.switch_to_block(clif_bb);
        }

        let mut temps: BTreeMap<TempId, Value> = BTreeMap::new();

        for inst in &block.instructions {
            self.translate_inst(&inst.kind, inst.span, &mut temps)?;
        }

        match &block.terminator {
            Terminator::Jump(target) => {
                let dst_bb = self.clif_blocks[target];
                self.builder.ins().jump(dst_bb, &[]);
            }
            Terminator::Branch {
                cond,
                then_block,
                else_block,
            } => {
                let cond_val = temps[cond];
                let then_bb = self.clif_blocks[then_block];
                let else_bb = self.clif_blocks[else_block];
                self.builder
                    .ins()
                    .brif(cond_val, then_bb, &[], else_bb, &[]);
            }
            Terminator::Return(val) => {
                if self.is_entry {
                    self.builder.ins().return_(&[]);
                } else {
                    let ret_val = temps[val];
                    self.builder.ins().return_(&[ret_val]);
                }
            }
        }

        Ok(())
    }

    fn translate_inst(
        &mut self,
        kind: &InstKind,
        span: Span,
        temps: &mut BTreeMap<TempId, Value>,
    ) -> Result<(), Vec<Diagnostic>> {
        match kind {
            InstKind::Const { dst, value } => {
                let val = match value {
                    ConstValue::Int(v) => self.builder.ins().iconst(types::I64, *v),
                    ConstValue::Float(v) => self.builder.ins().f64const(*v),
                    ConstValue::Bool(b) => self.builder.ins().iconst(types::I8, i64::from(*b)),
                    ConstValue::Unit => self.builder.ins().iconst(types::I8, 0),
                    ConstValue::Str(_) => {
                        return Err(vec![codegen_err(
                            "constante `str` inesperada tras filtro de Fase 7",
                        )]);
                    }
                };
                temps.insert(*dst, val);
            }

            InstKind::LoadLocal { dst, local } => {
                let (var, _) = self.local_vars[local];
                let val = self.builder.use_var(var);
                temps.insert(*dst, val);
            }

            InstKind::StoreLocal { local, src } => {
                let (var, _) = self.local_vars[local];
                let val = temps[src];
                self.builder.def_var(var, val);
            }

            InstKind::LoadGlobal { dst, global } => {
                let (gv, ref gty) = self.global_gv_map[global];
                let vty = clif_type(gty).unwrap_or(types::I64);
                let addr = self.builder.ins().global_value(self.ptr_ty, gv);
                let val = self.builder.ins().load(vty, MemFlags::trusted(), addr, 0);
                temps.insert(*dst, val);
            }

            InstKind::StoreGlobal { global, src } => {
                let (gv, _) = self.global_gv_map[global];
                let addr = self.builder.ins().global_value(self.ptr_ty, gv);
                let val = temps[src];
                self.builder.ins().store(MemFlags::trusted(), val, addr, 0);
            }

            InstKind::Unary { dst, op, src } => {
                let operand = temps[src];
                let val = match op {
                    IrUnaryOp::NegInt => {
                        let zero = self.builder.ins().iconst(types::I64, 0);
                        self.emit_checked_sub_int(zero, operand, span)
                    }
                    IrUnaryOp::NegFloat => self.builder.ins().fneg(operand),
                    IrUnaryOp::NotBool => {
                        let one = self.builder.ins().iconst(types::I8, 1);
                        self.builder.ins().bxor(operand, one)
                    }
                };
                temps.insert(*dst, val);
            }

            InstKind::Binary { dst, op, lhs, rhs } => {
                let a = temps[lhs];
                let b = temps[rhs];
                let val = match op {
                    IrBinOp::AddInt => self.emit_checked_add_int(a, b, span),
                    IrBinOp::SubInt => self.emit_checked_sub_int(a, b, span),
                    IrBinOp::MulInt => self.emit_checked_mul_int(a, b, span),
                    IrBinOp::DivIntToFloat => {
                        self.emit_check_int_nonzero(b, span);
                        let fa = self.builder.ins().fcvt_from_sint(types::F64, a);
                        let fb = self.builder.ins().fcvt_from_sint(types::F64, b);
                        self.builder.ins().fdiv(fa, fb)
                    }
                    IrBinOp::FloorDivInt => self.emit_python_floordiv_int(a, b, span),
                    IrBinOp::ModInt => self.emit_python_mod_int(a, b, span),
                    IrBinOp::AddFloat => self.builder.ins().fadd(a, b),
                    IrBinOp::SubFloat => self.builder.ins().fsub(a, b),
                    IrBinOp::MulFloat => self.builder.ins().fmul(a, b),
                    IrBinOp::DivFloat => {
                        self.emit_check_float_nonzero(b, span);
                        self.builder.ins().fdiv(a, b)
                    }
                    IrBinOp::FloorDivFloat => {
                        self.emit_check_float_nonzero(b, span);
                        let q = self.builder.ins().fdiv(a, b);
                        self.builder.ins().floor(q)
                    }
                    IrBinOp::ModFloat => {
                        self.emit_check_float_nonzero(b, span);
                        let q = self.builder.ins().fdiv(a, b);
                        let q_floor = self.builder.ins().floor(q);
                        let prod = self.builder.ins().fmul(q_floor, b);
                        self.builder.ins().fsub(a, prod)
                    }
                    IrBinOp::ConcatStr => {
                        return Err(vec![codegen_err("concat.str inesperado en Fase 7")]);
                    }
                };
                temps.insert(*dst, val);
            }

            InstKind::Cmp {
                dst,
                op,
                domain,
                lhs,
                rhs,
            } => {
                let a = temps[lhs];
                let b = temps[rhs];
                let val = match domain {
                    IrCmpDomain::Int | IrCmpDomain::Bool | IrCmpDomain::Unit => {
                        let cc = match op {
                            IrCmpOp::Eq => IntCC::Equal,
                            IrCmpOp::NotEq => IntCC::NotEqual,
                            IrCmpOp::Lt => IntCC::SignedLessThan,
                            IrCmpOp::LtEq => IntCC::SignedLessThanOrEqual,
                            IrCmpOp::Gt => IntCC::SignedGreaterThan,
                            IrCmpOp::GtEq => IntCC::SignedGreaterThanOrEqual,
                        };
                        self.builder.ins().icmp(cc, a, b)
                    }
                    IrCmpDomain::Float => {
                        let cc = match op {
                            IrCmpOp::Eq => FloatCC::Equal,
                            IrCmpOp::NotEq => FloatCC::NotEqual,
                            IrCmpOp::Lt => FloatCC::LessThan,
                            IrCmpOp::LtEq => FloatCC::LessThanOrEqual,
                            IrCmpOp::Gt => FloatCC::GreaterThan,
                            IrCmpOp::GtEq => FloatCC::GreaterThanOrEqual,
                        };
                        self.builder.ins().fcmp(cc, a, b)
                    }
                    IrCmpDomain::Str => {
                        return Err(vec![codegen_err("cmp.str inesperado en Fase 7")]);
                    }
                };
                temps.insert(*dst, val);
            }

            InstKind::Call {
                dst,
                func: callee_id,
                args,
            } => {
                let fref = self.func_ref_map[callee_id];
                let arg_vals: Vec<Value> = args.iter().map(|t| temps[t]).collect();
                let call_inst = self.builder.ins().call(fref, &arg_vals);
                let results = self.builder.inst_results(call_inst);
                let ret_val = if let Some(&v) = results.first() {
                    v
                } else {
                    self.builder.ins().iconst(types::I8, 0)
                };
                temps.insert(*dst, ret_val);
            }

            InstKind::CallBuiltin { dst, builtin, args } => match builtin {
                IrBuiltin::PrintInt => {
                    let fref = self.rt_ref_map[&RuntimeSymbol::PrintInt];
                    self.builder.ins().call(fref, &[temps[&args[0]]]);
                    let unit = self.builder.ins().iconst(types::I8, 0);
                    temps.insert(*dst, unit);
                }
                IrBuiltin::PrintFloat => {
                    let fref = self.rt_ref_map[&RuntimeSymbol::PrintFloat];
                    self.builder.ins().call(fref, &[temps[&args[0]]]);
                    let unit = self.builder.ins().iconst(types::I8, 0);
                    temps.insert(*dst, unit);
                }
                IrBuiltin::PrintBool => {
                    let fref = self.rt_ref_map[&RuntimeSymbol::PrintBool];
                    self.builder.ins().call(fref, &[temps[&args[0]]]);
                    let unit = self.builder.ins().iconst(types::I8, 0);
                    temps.insert(*dst, unit);
                }
                IrBuiltin::FloatFromInt => {
                    let fval = self
                        .builder
                        .ins()
                        .fcvt_from_sint(types::F64, temps[&args[0]]);
                    temps.insert(*dst, fval);
                }
                IrBuiltin::IntFromFloat => {
                    let ival = self.emit_checked_int_from_float(temps[&args[0]], span);
                    temps.insert(*dst, ival);
                }
                _ => {
                    return Err(vec![codegen_err(
                        "builtin no primitivo inesperado en Fase 7",
                    )]);
                }
            },

            _ => {
                return Err(vec![codegen_err(
                    "instrucción de colección inesperada en Fase 7",
                )]);
            }
        }

        Ok(())
    }

    fn emit_checked_add_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        let res = self.builder.ins().iadd(a, b);
        // Signed addition overflows iff `((a ^ res) & (b ^ res)) < 0`.
        let ax = self.builder.ins().bxor(a, res);
        let bx = self.builder.ins().bxor(b, res);
        let both = self.builder.ins().band(ax, bx);
        let overflow = self.builder.ins().icmp_imm(IntCC::SignedLessThan, both, 0);
        self.emit_trap_if(overflow, RuntimeSymbol::TrapOverflow, span);
        res
    }

    fn emit_checked_sub_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        let res = self.builder.ins().isub(a, b);
        // Signed subtraction overflows iff `((a ^ b) & (a ^ res)) < 0`.
        let ab = self.builder.ins().bxor(a, b);
        let ar = self.builder.ins().bxor(a, res);
        let mask = self.builder.ins().band(ab, ar);
        let overflow = self.builder.ins().icmp_imm(IntCC::SignedLessThan, mask, 0);
        self.emit_trap_if(overflow, RuntimeSymbol::TrapOverflow, span);
        res
    }

    fn emit_checked_mul_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        let lo = self.builder.ins().imul(a, b);
        let hi = self.builder.ins().smulhi(a, b);
        let sign_ext = self.builder.ins().sshr_imm(lo, 63);
        let overflow = self.builder.ins().icmp(IntCC::NotEqual, hi, sign_ext);
        self.emit_trap_if(overflow, RuntimeSymbol::TrapOverflow, span);
        lo
    }

    fn emit_check_int_nonzero(&mut self, divisor: Value, span: Span) {
        let is_zero = self.builder.ins().icmp_imm(IntCC::Equal, divisor, 0);
        self.emit_trap_if(is_zero, RuntimeSymbol::TrapDivZero, span);
    }

    fn emit_check_float_nonzero(&mut self, divisor: Value, span: Span) {
        let zero = self.builder.ins().f64const(0.0);
        let is_zero = self.builder.ins().fcmp(FloatCC::Equal, divisor, zero);
        self.emit_trap_if(is_zero, RuntimeSymbol::TrapDivZero, span);
    }

    fn emit_check_int_div_min_neg1(&mut self, a: Value, b: Value, span: Span) {
        let min_val = self.builder.ins().iconst(types::I64, i64::MIN);
        let is_min = self.builder.ins().icmp(IntCC::Equal, a, min_val);
        let is_neg1 = self.builder.ins().icmp_imm(IntCC::Equal, b, -1);
        let overflow = self.builder.ins().band(is_min, is_neg1);
        self.emit_trap_if(overflow, RuntimeSymbol::TrapOverflow, span);
    }

    fn emit_python_floordiv_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        self.emit_check_int_nonzero(b, span);
        self.emit_check_int_div_min_neg1(a, b, span);

        let q_trunc = self.builder.ins().sdiv(a, b);
        let r_trunc = self.builder.ins().srem(a, b);
        let r_nonzero = self.builder.ins().icmp_imm(IntCC::NotEqual, r_trunc, 0);
        let opp_sign_bits = self.builder.ins().bxor(r_trunc, b);
        let opp_sign = self
            .builder
            .ins()
            .icmp_imm(IntCC::SignedLessThan, opp_sign_bits, 0);
        let needs_adj = self.builder.ins().band(r_nonzero, opp_sign);
        let one = self.builder.ins().iconst(types::I64, 1);
        let q_minus_1 = self.builder.ins().isub(q_trunc, one);
        self.builder.ins().select(needs_adj, q_minus_1, q_trunc)
    }

    fn emit_python_mod_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        self.emit_check_int_nonzero(b, span);
        self.emit_check_int_div_min_neg1(a, b, span);

        let r_trunc = self.builder.ins().srem(a, b);
        let r_nonzero = self.builder.ins().icmp_imm(IntCC::NotEqual, r_trunc, 0);
        let opp_sign_bits = self.builder.ins().bxor(r_trunc, b);
        let opp_sign = self
            .builder
            .ins()
            .icmp_imm(IntCC::SignedLessThan, opp_sign_bits, 0);
        let needs_adj = self.builder.ins().band(r_nonzero, opp_sign);
        let r_plus_b = self.builder.ins().iadd(r_trunc, b);
        self.builder.ins().select(needs_adj, r_plus_b, r_trunc)
    }

    fn emit_checked_int_from_float(&mut self, x: Value, span: Span) -> Value {
        // Exact IEEE-754 bounds for finite values whose truncation fits in `i64`:
        // `-2^63 <= x < 2^63` (rejects NaN, +/-inf, and out-of-range magnitudes).
        let min_bound = self.builder.ins().f64const(-9_223_372_036_854_775_808.0);
        let max_bound = self.builder.ins().f64const(9_223_372_036_854_775_808.0);
        let ge_min = self
            .builder
            .ins()
            .fcmp(FloatCC::GreaterThanOrEqual, x, min_bound);
        let lt_max = self.builder.ins().fcmp(FloatCC::LessThan, x, max_bound);
        let in_range = self.builder.ins().band(ge_min, lt_max);

        let one = self.builder.ins().iconst(types::I8, 1);
        let out_of_range = self.builder.ins().bxor(in_range, one);
        self.emit_trap_if(out_of_range, RuntimeSymbol::TrapOverflow, span);

        self.builder.ins().fcvt_to_sint_sat(types::I64, x)
    }

    fn emit_trap_if(&mut self, cond: Value, rt_trap: RuntimeSymbol, span: Span) {
        let trap_bb = self.builder.create_block();
        let cont_bb = self.builder.create_block();
        self.builder.set_cold_block(trap_bb);

        self.builder.ins().brif(cond, trap_bb, &[], cont_bb, &[]);

        self.builder.switch_to_block(trap_bb);
        let (line, col) = self.span_line_col(span);
        let line_val = self.builder.ins().iconst(types::I32, i64::from(line));
        let col_val = self.builder.ins().iconst(types::I32, i64::from(col));
        let fref = self.rt_ref_map[&rt_trap];
        self.builder.ins().call(fref, &[line_val, col_val]);
        self.builder.ins().trap(TrapCode::unwrap_user(1));

        self.builder.switch_to_block(cont_bb);
    }

    fn span_line_col(&self, span: Span) -> (u32, u32) {
        if let Some(src) = self.source
            && let Some(pos) = src.line_col(span.start())
        {
            let l = u32::try_from(pos.display_line()).unwrap_or(0);
            let c = u32::try_from(pos.display_column()).unwrap_or(0);
            return (l, c);
        }
        (0, 0)
    }
}

fn zero_value(builder: &mut FunctionBuilder<'_>, ty: ClifType) -> Value {
    if ty == types::F64 {
        builder.ins().f64const(0.0)
    } else {
        builder.ins().iconst(ty, 0)
    }
}

fn codegen_err(message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(codes::E5002_CODEGEN_FAILURE, message)
}
