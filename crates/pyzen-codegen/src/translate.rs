//! Translation from verified `pyzen-ir` modules to Cranelift CLIF and native object bytes.

use std::collections::BTreeMap;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::{
    AbiParam, Block as ClifBlock, FuncRef, InstBuilder, MemFlags, Signature, TrapCode,
    Type as ClifType, Value, types,
};
use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_module::{DataDescription, DataId, FuncId as ClifFuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_ir::{
    BasicBlock, BlockId, ConstValue, FuncId, GlobalId, InstKind, IrBinOp, IrBuiltin, IrCmpDomain,
    IrCmpOp, IrFunction, IrModule, IrType, IrUnaryOp, LocalId, OptLevel, TempId, Terminator,
};
use pyzen_source::{SourceFile, Span};
use target_lexicon::Triple;

use crate::abi::{
    MODULE_INIT_SYMBOL, RuntimeSymbol, clif_type, function_signature, mangle_global_slot,
    mangle_user_function, storage_size_bytes,
};

const fn clif_opt_level_str(opt_level: OptLevel) -> &'static str {
    match opt_level {
        OptLevel::None => "none",
        OptLevel::Speed => "speed",
    }
}

pub(crate) fn build_host_isa(opt_level: OptLevel) -> Result<OwnedTargetIsa, Diagnostic> {
    let mut flag_builder = settings::builder();
    let _ = flag_builder.set("opt_level", clif_opt_level_str(opt_level));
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

pub(crate) fn build_target_isa(
    triple: Triple,
    opt_level: OptLevel,
) -> Result<OwnedTargetIsa, Diagnostic> {
    let mut flag_builder = settings::builder();
    let _ = flag_builder.set("opt_level", clif_opt_level_str(opt_level));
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
    emit_c_main: bool,
) -> Result<Vec<u8>, Vec<Diagnostic>> {
    let call_conv = isa.default_call_conv();
    let ptr_ty = isa.pointer_type();
    crate::abi::check_backend_restrictions(ir_module, ptr_ty)?;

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
    let mut data_desc = DataDescription::new();

    // 1. Declare and zero-initialize all module-level global variable slots in `.bss`.
    let mut global_data_ids: BTreeMap<GlobalId, (DataId, IrType)> = BTreeMap::new();
    for global in &ir_module.globals {
        let size = storage_size_bytes(&global.ty);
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

    // 2. Pre-intern all non-empty string literals in `.rodata`.
    let mut string_rodata: BTreeMap<String, (DataId, usize)> = BTreeMap::new();
    for func in &ir_module.functions {
        for block in &func.blocks {
            for inst in &block.instructions {
                if let InstKind::Const {
                    value: ConstValue::Str(s),
                    ..
                } = &inst.kind
                    && !s.is_empty()
                    && !string_rodata.contains_key(s)
                {
                    let idx = string_rodata.len();
                    let sym_name = format!("pyzen_str_lit_{idx}");
                    let data_id = define_readonly_bytes(
                        &mut obj_module,
                        &mut data_desc,
                        &sym_name,
                        s.as_bytes(),
                    )?;
                    string_rodata.insert(s.clone(), (data_id, s.len()));
                }
            }
        }
    }

    // 3. Declare all IR functions upfront.
    let mut clif_func_ids: BTreeMap<FuncId, ClifFuncId> = BTreeMap::new();
    for func in &ir_module.functions {
        let is_entry = func.id == ir_module.entry_func;
        let sym_name = if is_entry {
            MODULE_INIT_SYMBOL.to_owned()
        } else {
            mangle_user_function(&func.name)
        };
        let sig = function_signature(func, is_entry, call_conv);
        let fid = obj_module
            .declare_function(&sym_name, Linkage::Export, &sig)
            .map_err(|err| {
                vec![codegen_err(format!(
                    "error declarando función `{sym_name}`: {err}"
                ))]
            })?;
        clif_func_ids.insert(func.id, fid);
    }

    // 4. Declare external runtime functions (`Linkage::Import`).
    let mut rt_func_ids: BTreeMap<RuntimeSymbol, ClifFuncId> = BTreeMap::new();
    for &rt in RuntimeSymbol::ALL {
        let sig = rt.signature(call_conv, ptr_ty);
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

    // 5. Translate and compile each IR function into native machine code.
    let mut ctx = obj_module.make_context();
    let mut fn_builder_ctx = FunctionBuilderContext::new();

    for func in &ir_module.functions {
        let is_entry = func.id == ir_module.entry_func;
        let clif_fid = clif_func_ids[&func.id];
        let sig = function_signature(func, is_entry, call_conv);

        obj_module.clear_context(&mut ctx);
        ctx.func.signature = sig;

        translate_function(
            func,
            is_entry,
            ptr_ty,
            &mut obj_module,
            &mut ctx.func,
            &mut fn_builder_ctx,
            &global_data_ids,
            &string_rodata,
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

    // 6. Optionally emit C `main(argc, argv) -> i32` invoking `pyzen_rt_run_main`
    //    with embedded `.rodata` source filename and text for standalone executables.
    if emit_c_main {
        emit_executable_main_wrapper(
            &mut obj_module,
            &mut data_desc,
            &mut ctx,
            &mut fn_builder_ctx,
            call_conv,
            ptr_ty,
            source,
            module_name,
            clif_func_ids[&ir_module.entry_func],
            rt_func_ids[&RuntimeSymbol::RunMain],
        )?;
    }

    // 7. Emit the final ELF / COFF / Mach-O object file bytes.
    let product = obj_module.finish();
    product.emit().map_err(|err| {
        vec![Diagnostic::error(
            codes::E5002_CODEGEN_FAILURE,
            format!("fallo al serializar el archivo objeto nativo: {err}"),
        )]
    })
}

fn define_readonly_bytes(
    obj_module: &mut ObjectModule,
    data_desc: &mut DataDescription,
    sym_name: &str,
    bytes: &[u8],
) -> Result<DataId, Vec<Diagnostic>> {
    let data_id = obj_module
        .declare_data(sym_name, Linkage::Local, false, false)
        .map_err(|err| {
            vec![codegen_err(format!(
                "error declarando rodata `{sym_name}`: {err}"
            ))]
        })?;
    data_desc.clear();
    data_desc.define(bytes.to_vec().into_boxed_slice());
    obj_module.define_data(data_id, data_desc).map_err(|err| {
        vec![codegen_err(format!(
            "error definiendo rodata `{sym_name}`: {err}"
        ))]
    })?;
    Ok(data_id)
}

#[allow(clippy::too_many_arguments)]
fn emit_executable_main_wrapper(
    obj_module: &mut ObjectModule,
    data_desc: &mut DataDescription,
    ctx: &mut cranelift_codegen::Context,
    fn_builder_ctx: &mut FunctionBuilderContext,
    call_conv: cranelift_codegen::isa::CallConv,
    ptr_ty: ClifType,
    source: Option<&SourceFile>,
    module_name: &str,
    module_init_fid: ClifFuncId,
    run_main_fid: ClifFuncId,
) -> Result<(), Vec<Diagnostic>> {
    let file_bytes = source.map_or_else(|| module_name.as_bytes(), |s| s.name().as_bytes());
    let src_bytes = source.map_or(&[][..], |s| s.text().as_bytes());

    let file_data = if file_bytes.is_empty() {
        None
    } else {
        Some(define_readonly_bytes(
            obj_module,
            data_desc,
            "pyzen_meta_filename",
            file_bytes,
        )?)
    };
    let src_data = if src_bytes.is_empty() {
        None
    } else {
        Some(define_readonly_bytes(
            obj_module,
            data_desc,
            "pyzen_meta_source",
            src_bytes,
        )?)
    };

    let mut main_sig = Signature::new(call_conv);
    main_sig.params.push(AbiParam::new(types::I32));
    main_sig.params.push(AbiParam::new(ptr_ty));
    main_sig.returns.push(AbiParam::new(types::I32));

    let main_fid = obj_module
        .declare_function("main", Linkage::Export, &main_sig)
        .map_err(|err| vec![codegen_err(format!("error declarando `main`: {err}"))])?;

    obj_module.clear_context(ctx);
    ctx.func.signature = main_sig;

    let file_gv = file_data.map(|d| obj_module.declare_data_in_func(d, &mut ctx.func));
    let src_gv = src_data.map(|d| obj_module.declare_data_in_func(d, &mut ctx.func));
    let init_fref = obj_module.declare_func_in_func(module_init_fid, &mut ctx.func);
    let run_main_fref = obj_module.declare_func_in_func(run_main_fid, &mut ctx.func);

    let mut builder = FunctionBuilder::new(&mut ctx.func, fn_builder_ctx);
    let entry_bb = builder.create_block();
    builder.append_block_params_for_function_params(entry_bb);
    builder.switch_to_block(entry_bb);

    let file_ptr = match file_gv {
        Some(gv) => builder.ins().global_value(ptr_ty, gv),
        None => builder.ins().iconst(ptr_ty, 0),
    };
    let file_len = builder
        .ins()
        .iconst(ptr_ty, i64::try_from(file_bytes.len()).unwrap_or(0));

    let src_ptr = match src_gv {
        Some(gv) => builder.ins().global_value(ptr_ty, gv),
        None => builder.ins().iconst(ptr_ty, 0),
    };
    let src_len = builder
        .ins()
        .iconst(ptr_ty, i64::try_from(src_bytes.len()).unwrap_or(0));

    let init_addr = builder.ins().func_addr(ptr_ty, init_fref);
    let call = builder.ins().call(
        run_main_fref,
        &[file_ptr, file_len, src_ptr, src_len, init_addr],
    );
    let exit_code = builder.inst_results(call)[0];
    builder.ins().return_(&[exit_code]);

    builder.seal_all_blocks();
    builder.finalize();

    obj_module
        .define_function(main_fid, ctx)
        .map_err(|err| vec![codegen_err(format!("error compilando `main`: {err}"))])?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn translate_function(
    func: &IrFunction,
    is_entry: bool,
    ptr_ty: ClifType,
    obj_module: &mut ObjectModule,
    clif_func: &mut cranelift_codegen::ir::Function,
    fn_builder_ctx: &mut FunctionBuilderContext,
    global_data_ids: &BTreeMap<GlobalId, (DataId, IrType)>,
    string_rodata: &BTreeMap<String, (DataId, usize)>,
    clif_func_ids: &BTreeMap<FuncId, ClifFuncId>,
    rt_func_ids: &BTreeMap<RuntimeSymbol, ClifFuncId>,
) -> Result<(), Vec<Diagnostic>> {
    let mut global_gv_map = BTreeMap::new();
    for (&gid, &(data_id, ref gty)) in global_data_ids {
        let gv = obj_module.declare_data_in_func(data_id, clif_func);
        global_gv_map.insert(gid, (gv, gty.clone()));
    }

    let mut str_gv_map = BTreeMap::new();
    for (text, &(data_id, len)) in string_rodata {
        let gv = obj_module.declare_data_in_func(data_id, clif_func);
        str_gv_map.insert(text.clone(), (gv, len));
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

    let mut clif_blocks: BTreeMap<BlockId, ClifBlock> = BTreeMap::new();
    for block in &func.blocks {
        clif_blocks.insert(block.id, builder.create_block());
    }

    let entry_clif = clif_blocks[&func.entry];
    builder.append_block_params_for_function_params(entry_clif);
    builder.switch_to_block(entry_clif);

    let mut local_vars: BTreeMap<LocalId, (Variable, ClifType)> = BTreeMap::new();
    for (idx, slot) in func.locals.iter().enumerate() {
        let vty = clif_type(&slot.ty);
        let var = Variable::from_u32(u32::try_from(idx).unwrap_or(u32::MAX));
        builder.declare_var(var, vty);
        let zero_val = zero_value(&mut builder, vty);
        builder.def_var(var, zero_val);
        local_vars.insert(slot.id, (var, vty));
    }

    let entry_params: Vec<Value> = builder.block_params(entry_clif).to_vec();
    for ((local_id, _), param_val) in func.params.iter().zip(entry_params) {
        if let Some(&(var, _)) = local_vars.get(local_id) {
            builder.def_var(var, param_val);
        }
    }

    let mut translator = BlockTranslator {
        func,
        is_entry,
        ptr_ty,
        builder,
        clif_blocks,
        local_vars,
        global_gv_map,
        str_gv_map,
        func_ref_map,
        rt_ref_map,
    };

    for block in &func.blocks {
        translator.translate_block(block);
    }

    translator.builder.seal_all_blocks();
    translator.builder.finalize();
    Ok(())
}

struct BlockTranslator<'a, 'b> {
    func: &'a IrFunction,
    is_entry: bool,
    ptr_ty: ClifType,
    builder: FunctionBuilder<'b>,
    clif_blocks: BTreeMap<BlockId, ClifBlock>,
    local_vars: BTreeMap<LocalId, (Variable, ClifType)>,
    global_gv_map: BTreeMap<GlobalId, (cranelift_codegen::ir::GlobalValue, IrType)>,
    str_gv_map: BTreeMap<String, (cranelift_codegen::ir::GlobalValue, usize)>,
    func_ref_map: BTreeMap<FuncId, FuncRef>,
    rt_ref_map: BTreeMap<RuntimeSymbol, FuncRef>,
}

impl BlockTranslator<'_, '_> {
    fn translate_block(&mut self, block: &BasicBlock) {
        let clif_bb = self.clif_blocks[&block.id];
        if block.id != self.func.entry {
            self.builder.switch_to_block(clif_bb);
        }

        let mut temps: BTreeMap<TempId, Value> = BTreeMap::new();

        for inst in &block.instructions {
            self.translate_inst(&inst.kind, inst.span, &mut temps);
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
    }

    fn translate_inst(&mut self, kind: &InstKind, span: Span, temps: &mut BTreeMap<TempId, Value>) {
        let (s_start, s_end) = self.span_bounds_vals(span);

        match kind {
            InstKind::Const { dst, value } => {
                let val = match value {
                    ConstValue::Int(v) => self.builder.ins().iconst(types::I64, *v),
                    ConstValue::Float(v) => self.builder.ins().f64const(*v),
                    ConstValue::Bool(b) => self.builder.ins().iconst(types::I8, i64::from(*b)),
                    ConstValue::Unit => self.builder.ins().iconst(types::I8, 0),
                    ConstValue::Str(s) => {
                        if s.is_empty() {
                            self.builder.ins().iconst(types::I64, 0)
                        } else {
                            let (gv, len) = self.str_gv_map[s];
                            let ptr = self.builder.ins().global_value(self.ptr_ty, gv);
                            let len_val = self
                                .builder
                                .ins()
                                .iconst(self.ptr_ty, i64::try_from(len).unwrap_or(0));
                            let fref = self.rt_ref_map[&RuntimeSymbol::StrConst];
                            let call = self.builder.ins().call(fref, &[ptr, len_val]);
                            self.builder.inst_results(call)[0]
                        }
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
                let vty = clif_type(gty);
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
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrConcat];
                        let call = self.builder.ins().call(fref, &[a, b, s_start, s_end]);
                        self.builder.inst_results(call)[0]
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
                        let cc = int_cc(*op);
                        self.builder.ins().icmp(cc, a, b)
                    }
                    IrCmpDomain::Float => {
                        let cc = float_cc(*op);
                        self.builder.ins().fcmp(cc, a, b)
                    }
                    IrCmpDomain::Str => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrCmp];
                        let call = self.builder.ins().call(fref, &[a, b]);
                        let ord = self.builder.inst_results(call)[0];
                        let cc = int_cc(*op);
                        self.builder.ins().icmp_imm(cc, ord, 0)
                    }
                };
                temps.insert(*dst, val);
            }

            InstKind::MakeList {
                dst,
                elem_ty,
                elements,
            } => {
                let len_val = self
                    .builder
                    .ins()
                    .iconst(types::I64, i64::try_from(elements.len()).unwrap_or(0));
                let new_ref = self.rt_ref_map[&RuntimeSymbol::ListNew];
                let call = self.builder.ins().call(new_ref, &[len_val, s_start, s_end]);
                let list_handle = self.builder.inst_results(call)[0];

                let set_ref = self.rt_ref_map[&RuntimeSymbol::ListSet];
                for (idx, elem_tmp) in elements.iter().enumerate() {
                    let idx_val = self
                        .builder
                        .ins()
                        .iconst(types::I64, i64::try_from(idx).unwrap_or(0));
                    let bits = self.pack_to_u64_bits(temps[elem_tmp], elem_ty);
                    let (es, ee) = self.span_bounds_vals(span);
                    self.builder
                        .ins()
                        .call(set_ref, &[list_handle, idx_val, bits, es, ee]);
                }
                temps.insert(*dst, list_handle);
            }

            InstKind::MakeTuple {
                dst,
                elem_tys,
                elements,
            } => {
                let tup_handle = if elements.is_empty() {
                    self.builder.ins().iconst(types::I64, 0)
                } else {
                    let len_val = self
                        .builder
                        .ins()
                        .iconst(types::I64, i64::try_from(elements.len()).unwrap_or(0));
                    let new_ref = self.rt_ref_map[&RuntimeSymbol::TupleNew];
                    let call = self.builder.ins().call(new_ref, &[len_val, s_start, s_end]);
                    let handle = self.builder.inst_results(call)[0];

                    let init_ref = self.rt_ref_map[&RuntimeSymbol::TupleInitSet];
                    for (idx, (elem_tmp, ety)) in elements.iter().zip(elem_tys.iter()).enumerate() {
                        let idx_val = self
                            .builder
                            .ins()
                            .iconst(types::I64, i64::try_from(idx).unwrap_or(0));
                        let bits = self.pack_to_u64_bits(temps[elem_tmp], ety);
                        self.builder.ins().call(init_ref, &[handle, idx_val, bits]);
                    }
                    handle
                };
                temps.insert(*dst, tup_handle);
            }

            InstKind::MakeRange {
                dst,
                start,
                stop,
                step,
            } => {
                let fref = self.rt_ref_map[&RuntimeSymbol::RangeNew];
                let call = self.builder.ins().call(
                    fref,
                    &[temps[start], temps[stop], temps[step], s_start, s_end],
                );
                let handle = self.builder.inst_results(call)[0];
                temps.insert(*dst, handle);
            }

            InstKind::RangeLen { dst, range } => {
                let fref = self.rt_ref_map[&RuntimeSymbol::RangeLen];
                let call = self.builder.ins().call(fref, &[temps[range]]);
                temps.insert(*dst, self.builder.inst_results(call)[0]);
            }

            InstKind::RangeGet { dst, range, index } => {
                let fref = self.rt_ref_map[&RuntimeSymbol::RangeGet];
                let call = self.builder.ins().call(fref, &[temps[range], temps[index]]);
                temps.insert(*dst, self.builder.inst_results(call)[0]);
            }

            InstKind::ListGet { dst, list, index } => {
                let fref = self.rt_ref_map[&RuntimeSymbol::ListGet];
                let call = self
                    .builder
                    .ins()
                    .call(fref, &[temps[list], temps[index], s_start, s_end]);
                let bits = self.builder.inst_results(call)[0];
                let dst_ty = self.func.temps[dst.0 as usize].clone();
                let val = self.unpack_from_u64_bits(bits, &dst_ty);
                temps.insert(*dst, val);
            }

            InstKind::ListSet { list, index, value } => {
                let val_ty = self.func.temps[value.0 as usize].clone();
                let bits = self.pack_to_u64_bits(temps[value], &val_ty);
                let fref = self.rt_ref_map[&RuntimeSymbol::ListSet];
                self.builder
                    .ins()
                    .call(fref, &[temps[list], temps[index], bits, s_start, s_end]);
            }

            InstKind::TupleGet { dst, tuple, index } => {
                let idx_val = self
                    .builder
                    .ins()
                    .iconst(types::I64, i64::try_from(*index).unwrap_or(0));
                let fref = self.rt_ref_map[&RuntimeSymbol::TupleGet];
                let call = self.builder.ins().call(fref, &[temps[tuple], idx_val]);
                let bits = self.builder.inst_results(call)[0];
                let dst_ty = self.func.temps[dst.0 as usize].clone();
                let val = self.unpack_from_u64_bits(bits, &dst_ty);
                temps.insert(*dst, val);
            }

            InstKind::ObjectNew { dst, field_tys, .. } => {
                let len_val = self
                    .builder
                    .ins()
                    .iconst(types::I64, i64::try_from(field_tys.len()).unwrap_or(0));
                let fref = self.rt_ref_map[&RuntimeSymbol::ObjectNew];
                let call = self.builder.ins().call(fref, &[len_val, s_start, s_end]);
                let handle = self.builder.inst_results(call)[0];
                temps.insert(*dst, handle);
            }

            InstKind::ObjectGet {
                dst, object, field, ..
            } => {
                let idx_val = self
                    .builder
                    .ins()
                    .iconst(types::I64, i64::try_from(*field).unwrap_or(0));
                let fref = self.rt_ref_map[&RuntimeSymbol::ObjectGet];
                let call = self
                    .builder
                    .ins()
                    .call(fref, &[temps[object], idx_val, s_start, s_end]);
                let bits = self.builder.inst_results(call)[0];
                let dst_ty = self.func.temps[dst.0 as usize].clone();
                let val = self.unpack_from_u64_bits(bits, &dst_ty);
                temps.insert(*dst, val);
            }

            InstKind::ObjectSet {
                object,
                field,
                value,
                ..
            } => {
                let val_ty = self.func.temps[value.0 as usize].clone();
                let bits = self.pack_to_u64_bits(temps[value], &val_ty);
                let idx_val = self
                    .builder
                    .ins()
                    .iconst(types::I64, i64::try_from(*field).unwrap_or(0));
                let fref = self.rt_ref_map[&RuntimeSymbol::ObjectSet];
                self.builder
                    .ins()
                    .call(fref, &[temps[object], idx_val, bits, s_start, s_end]);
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

            InstKind::CallBuiltin { dst, builtin, args } => {
                let val = match builtin {
                    IrBuiltin::PrintInt => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::PrintInt];
                        self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.ins().iconst(types::I8, 0)
                    }
                    IrBuiltin::PrintFloat => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::PrintFloat];
                        self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.ins().iconst(types::I8, 0)
                    }
                    IrBuiltin::PrintBool => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::PrintBool];
                        self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.ins().iconst(types::I8, 0)
                    }
                    IrBuiltin::PrintStr => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::PrintStr];
                        self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.ins().iconst(types::I8, 0)
                    }
                    IrBuiltin::LenStr => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrLenChars];
                        let call = self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::LenList => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::ListLen];
                        let call = self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::LenTuple => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::TupleLen];
                        let call = self.builder.ins().call(fref, &[temps[&args[0]]]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::FloatFromInt => self
                        .builder
                        .ins()
                        .fcvt_from_sint(types::F64, temps[&args[0]]),
                    IrBuiltin::IntFromFloat => {
                        self.emit_checked_int_from_float(temps[&args[0]], span)
                    }
                    IrBuiltin::StrFromInt => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrFromInt];
                        let call = self
                            .builder
                            .ins()
                            .call(fref, &[temps[&args[0]], s_start, s_end]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::StrFromFloat => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrFromFloat];
                        let call = self
                            .builder
                            .ins()
                            .call(fref, &[temps[&args[0]], s_start, s_end]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::StrFromBool => {
                        let fref = self.rt_ref_map[&RuntimeSymbol::StrFromBool];
                        let call = self
                            .builder
                            .ins()
                            .call(fref, &[temps[&args[0]], s_start, s_end]);
                        self.builder.inst_results(call)[0]
                    }
                    IrBuiltin::Input => self.call_rt_ret(RuntimeSymbol::Input, &[s_start, s_end]),
                    IrBuiltin::EprintInt => {
                        self.call_rt_void(RuntimeSymbol::EprintInt, &[temps[&args[0]]])
                    }
                    IrBuiltin::EprintFloat => {
                        self.call_rt_void(RuntimeSymbol::EprintFloat, &[temps[&args[0]]])
                    }
                    IrBuiltin::EprintBool => {
                        self.call_rt_void(RuntimeSymbol::EprintBool, &[temps[&args[0]]])
                    }
                    IrBuiltin::EprintStr => {
                        self.call_rt_void(RuntimeSymbol::EprintStr, &[temps[&args[0]]])
                    }
                    IrBuiltin::ParseInt => self
                        .call_rt_ret(RuntimeSymbol::ParseInt, &[temps[&args[0]], s_start, s_end]),
                    IrBuiltin::ParseFloat => self.call_rt_ret(
                        RuntimeSymbol::ParseFloat,
                        &[temps[&args[0]], s_start, s_end],
                    ),
                    IrBuiltin::Ord => {
                        self.call_rt_ret(RuntimeSymbol::Ord, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::Chr => {
                        self.call_rt_ret(RuntimeSymbol::Chr, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::StrTrim => {
                        self.call_rt_ret(RuntimeSymbol::StrTrim, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::StrUpper => self
                        .call_rt_ret(RuntimeSymbol::StrUpper, &[temps[&args[0]], s_start, s_end]),
                    IrBuiltin::StrLower => self
                        .call_rt_ret(RuntimeSymbol::StrLower, &[temps[&args[0]], s_start, s_end]),
                    IrBuiltin::StrStartsWith => self.call_rt_ret(
                        RuntimeSymbol::StrStartsWith,
                        &[temps[&args[0]], temps[&args[1]]],
                    ),
                    IrBuiltin::StrEndsWith => self.call_rt_ret(
                        RuntimeSymbol::StrEndsWith,
                        &[temps[&args[0]], temps[&args[1]]],
                    ),
                    IrBuiltin::StrContains => self.call_rt_ret(
                        RuntimeSymbol::StrContains,
                        &[temps[&args[0]], temps[&args[1]]],
                    ),
                    IrBuiltin::StrFind => self
                        .call_rt_ret(RuntimeSymbol::StrFind, &[temps[&args[0]], temps[&args[1]]]),
                    IrBuiltin::StrReplace => self.call_rt_ret(
                        RuntimeSymbol::StrReplace,
                        &[
                            temps[&args[0]],
                            temps[&args[1]],
                            temps[&args[2]],
                            s_start,
                            s_end,
                        ],
                    ),
                    IrBuiltin::StrSlice => self.call_rt_ret(
                        RuntimeSymbol::StrSlice,
                        &[
                            temps[&args[0]],
                            temps[&args[1]],
                            temps[&args[2]],
                            s_start,
                            s_end,
                        ],
                    ),
                    IrBuiltin::StrSplit => self.call_rt_ret(
                        RuntimeSymbol::StrSplit,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::StrJoin => self.call_rt_ret(
                        RuntimeSymbol::StrJoin,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::ListPush => {
                        let val_ty = self.func.temps[args[1].0 as usize].clone();
                        let bits = self.pack_to_u64_bits(temps[&args[1]], &val_ty);
                        self.call_rt_void(
                            RuntimeSymbol::ListPush,
                            &[temps[&args[0]], bits, s_start, s_end],
                        )
                    }
                    IrBuiltin::ListPop => {
                        let bits = self.call_rt_ret(
                            RuntimeSymbol::ListPop,
                            &[temps[&args[0]], s_start, s_end],
                        );
                        let dst_ty = self.func.temps[dst.0 as usize].clone();
                        self.unpack_from_u64_bits(bits, &dst_ty)
                    }
                    IrBuiltin::ListConcat => self.call_rt_ret(
                        RuntimeSymbol::ListConcat,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::ListSlice => self.call_rt_ret(
                        RuntimeSymbol::ListSlice,
                        &[
                            temps[&args[0]],
                            temps[&args[1]],
                            temps[&args[2]],
                            s_start,
                            s_end,
                        ],
                    ),
                    IrBuiltin::TupleToList => self.call_rt_ret(
                        RuntimeSymbol::TupleToList,
                        &[temps[&args[0]], s_start, s_end],
                    ),
                    IrBuiltin::AbsInt => {
                        self.call_rt_ret(RuntimeSymbol::AbsInt, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::AbsFloat => self.builder.ins().fabs(temps[&args[0]]),
                    IrBuiltin::MinInt => {
                        let a = temps[&args[0]];
                        let b = temps[&args[1]];
                        let lt = self.builder.ins().icmp(IntCC::SignedLessThan, a, b);
                        self.builder.ins().select(lt, a, b)
                    }
                    IrBuiltin::MaxInt => {
                        let a = temps[&args[0]];
                        let b = temps[&args[1]];
                        let gt = self.builder.ins().icmp(IntCC::SignedGreaterThan, a, b);
                        self.builder.ins().select(gt, a, b)
                    }
                    IrBuiltin::MinFloat => self
                        .call_rt_ret(RuntimeSymbol::MinFloat, &[temps[&args[0]], temps[&args[1]]]),
                    IrBuiltin::MaxFloat => self
                        .call_rt_ret(RuntimeSymbol::MaxFloat, &[temps[&args[0]], temps[&args[1]]]),
                    IrBuiltin::SumInt => {
                        self.call_rt_ret(RuntimeSymbol::SumInt, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::SumFloat => {
                        self.call_rt_ret(RuntimeSymbol::SumFloat, &[temps[&args[0]]])
                    }
                    IrBuiltin::PowInt => self.call_rt_ret(
                        RuntimeSymbol::PowInt,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::PowFloat => self
                        .call_rt_ret(RuntimeSymbol::PowFloat, &[temps[&args[0]], temps[&args[1]]]),
                    IrBuiltin::Sqrt => {
                        self.call_rt_ret(RuntimeSymbol::Sqrt, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::Floor => {
                        self.call_rt_ret(RuntimeSymbol::Floor, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::Ceil => {
                        self.call_rt_ret(RuntimeSymbol::Ceil, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::Round => {
                        self.call_rt_ret(RuntimeSymbol::Round, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::ClampInt => self.call_rt_ret(
                        RuntimeSymbol::ClampInt,
                        &[
                            temps[&args[0]],
                            temps[&args[1]],
                            temps[&args[2]],
                            s_start,
                            s_end,
                        ],
                    ),
                    IrBuiltin::ClampFloat => self.call_rt_ret(
                        RuntimeSymbol::ClampFloat,
                        &[
                            temps[&args[0]],
                            temps[&args[1]],
                            temps[&args[2]],
                            s_start,
                            s_end,
                        ],
                    ),
                    IrBuiltin::AssertTrue => self.call_rt_void(
                        RuntimeSymbol::AssertTrue,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::Panic => {
                        self.call_rt_void(RuntimeSymbol::Panic, &[temps[&args[0]], s_start, s_end])
                    }
                    IrBuiltin::ReadFile => self
                        .call_rt_ret(RuntimeSymbol::ReadFile, &[temps[&args[0]], s_start, s_end]),
                    IrBuiltin::WriteFile => self.call_rt_void(
                        RuntimeSymbol::WriteFile,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::AppendFile => self.call_rt_void(
                        RuntimeSymbol::AppendFile,
                        &[temps[&args[0]], temps[&args[1]], s_start, s_end],
                    ),
                    IrBuiltin::FileExists => {
                        self.call_rt_ret(RuntimeSymbol::FileExists, &[temps[&args[0]]])
                    }
                };
                temps.insert(*dst, val);
            }
        }
    }

    fn call_rt_ret(&mut self, sym: RuntimeSymbol, call_args: &[Value]) -> Value {
        let fref = self.rt_ref_map[&sym];
        let call = self.builder.ins().call(fref, call_args);
        self.builder.inst_results(call)[0]
    }

    fn call_rt_void(&mut self, sym: RuntimeSymbol, call_args: &[Value]) -> Value {
        let fref = self.rt_ref_map[&sym];
        self.builder.ins().call(fref, call_args);
        self.builder.ins().iconst(types::I8, 0)
    }

    fn pack_to_u64_bits(&mut self, val: Value, ty: &IrType) -> Value {
        match ty {
            IrType::Int
            | IrType::Str
            | IrType::List(_)
            | IrType::Tuple(_)
            | IrType::Range
            | IrType::Class(_) => val,
            IrType::Float => self.builder.ins().bitcast(types::I64, MemFlags::new(), val),
            IrType::Bool | IrType::Unit => self.builder.ins().uextend(types::I64, val),
        }
    }

    fn unpack_from_u64_bits(&mut self, bits: Value, ty: &IrType) -> Value {
        match ty {
            IrType::Int
            | IrType::Str
            | IrType::List(_)
            | IrType::Tuple(_)
            | IrType::Range
            | IrType::Class(_) => bits,
            IrType::Float => self
                .builder
                .ins()
                .bitcast(types::F64, MemFlags::new(), bits),
            IrType::Bool | IrType::Unit => self.builder.ins().ireduce(types::I8, bits),
        }
    }

    fn emit_checked_add_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        let res = self.builder.ins().iadd(a, b);
        let ax = self.builder.ins().bxor(a, res);
        let bx = self.builder.ins().bxor(b, res);
        let both = self.builder.ins().band(ax, bx);
        let overflow = self.builder.ins().icmp_imm(IntCC::SignedLessThan, both, 0);
        self.emit_trap_if(overflow, RuntimeSymbol::TrapOverflow, span);
        res
    }

    fn emit_checked_sub_int(&mut self, a: Value, b: Value, span: Span) -> Value {
        let res = self.builder.ins().isub(a, b);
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
        let (s_start, s_end) = self.span_bounds_vals(span);
        let fref = self.rt_ref_map[&rt_trap];
        self.builder.ins().call(fref, &[s_start, s_end]);
        self.builder.ins().trap(TrapCode::unwrap_user(1));

        self.builder.switch_to_block(cont_bb);
    }

    fn span_bounds_vals(&mut self, span: Span) -> (Value, Value) {
        let start = i64::from(u32::try_from(span.start()).unwrap_or(0));
        let end = i64::from(u32::try_from(span.end()).unwrap_or(0));
        let s_val = self.builder.ins().iconst(types::I32, start);
        let e_val = self.builder.ins().iconst(types::I32, end);
        (s_val, e_val)
    }
}

const fn int_cc(op: IrCmpOp) -> IntCC {
    match op {
        IrCmpOp::Eq => IntCC::Equal,
        IrCmpOp::NotEq => IntCC::NotEqual,
        IrCmpOp::Lt => IntCC::SignedLessThan,
        IrCmpOp::LtEq => IntCC::SignedLessThanOrEqual,
        IrCmpOp::Gt => IntCC::SignedGreaterThan,
        IrCmpOp::GtEq => IntCC::SignedGreaterThanOrEqual,
    }
}

const fn float_cc(op: IrCmpOp) -> FloatCC {
    match op {
        IrCmpOp::Eq => FloatCC::Equal,
        IrCmpOp::NotEq => FloatCC::NotEqual,
        IrCmpOp::Lt => FloatCC::LessThan,
        IrCmpOp::LtEq => FloatCC::LessThanOrEqual,
        IrCmpOp::Gt => FloatCC::GreaterThan,
        IrCmpOp::GtEq => FloatCC::GreaterThanOrEqual,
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
