//! Conservative, semantics-preserving optimization passes for Pyzen IR (Phase 9).
//!
//! Implements the ordered Phase 9 pipeline when [`OptLevel::Speed`] is selected:
//! 1. Constant propagation (block-local temporaries, locals, and single-entry globals).
//! 2. Trap-aware constant evaluation (never folds expressions that trap at runtime with `E6001`/`E6002`).
//! 3. Algebraic expression simplification (exact integer, boolean, and string identities; preserves IEEE-754 `f64`).
//! 4. Local common subexpression elimination (CSE) within basic blocks.
//! 5. Constant branch folding, empty-trampoline jump threading, and unreachable basic-block elimination.
//! 6. Dead pure non-trapping instruction elimination (DCE), preserving all I/O, calls, stores, and traps.
//!
//! Every optimized [`IrModule`] is re-verified with [`crate::verify_module`] to
//! guarantee that optimization passes never break IR invariants.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use pyzen_diagnostics::Diagnostic;

use crate::ir::{
    BasicBlock, BlockId, ConstValue, GlobalId, Inst, InstKind, IrBinOp, IrBuiltin, IrCmpDomain,
    IrCmpOp, IrFunction, IrModule, IrType, IrUnaryOp, LocalId, TempId, Terminator,
};
use crate::verify::verify_module;

/// Configurable compiler optimization level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OptLevel {
    /// Unoptimized debug build (`-O0`): skips IR optimization passes and disables Cranelift speed opts.
    None,
    /// Conservative optimizing build (`-O1`, default for native builds): runs verified IR passes and Cranelift speed opts.
    #[default]
    Speed,
}

/// Statistics recorded during an [`optimize_module`] run (useful for compiler tests and `-- stats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OptStats {
    /// Number of instructions folded to immediate constants.
    pub constants_folded: usize,
    /// Number of instructions simplified to copies or reused via local CSE.
    pub expressions_simplified: usize,
    /// Number of conditional branches simplified to unconditional jumps.
    pub branches_simplified: usize,
    /// Number of unreachable basic blocks removed.
    pub unreachable_blocks_removed: usize,
    /// Number of dead pure non-trapping instructions eliminated.
    pub dead_instructions_removed: usize,
}

/// Optimizes `module` in place according to `level` and verifies the resulting IR.
///
/// When `level` is [`OptLevel::None`], `module` is only verified and returned untouched.
///
/// # Errors
///
/// Returns verification diagnostics (`E4001`–`E4003`) if incoming or optimized IR is invalid.
pub fn optimize_module(
    module: &mut IrModule,
    level: OptLevel,
) -> Result<OptStats, Vec<Diagnostic>> {
    verify_module(module)?;
    if level == OptLevel::None {
        return Ok(OptStats::default());
    }

    let mut total_stats = OptStats::default();
    for func in &mut module.functions {
        let is_entry = func.id == module.entry_func;
        optimize_function(func, is_entry, &mut total_stats);
    }

    verify_module(module)?;
    Ok(total_stats)
}

fn optimize_function(func: &mut IrFunction, is_module_entry: bool, stats: &mut OptStats) {
    // Run up to 6 fixed-point rounds so constant folding unlocks branch folding,
    // linear block merging unlocks cross-short-circuit propagation, and DCE cleans up.
    for _ in 0..6 {
        let before = *stats;
        let mut cfg_changed = false;

        let entry_has_preds = block_has_predecessors(func, func.entry);
        for b_idx in 0..func.blocks.len() {
            let allow_global_prop =
                is_module_entry && func.blocks[b_idx].id == func.entry && !entry_has_preds;
            optimize_block_expressions(
                &func.temps,
                &mut func.blocks[b_idx],
                allow_global_prop,
                stats,
            );
        }

        if thread_trampoline_jumps(func) {
            cfg_changed = true;
        }
        eliminate_unreachable_blocks(func, stats);
        if merge_linear_blocks(func) {
            cfg_changed = true;
        }

        for block in &mut func.blocks {
            eliminate_dead_pure_instructions(block, stats);
        }

        if *stats == before && !cfg_changed {
            break;
        }
    }
}

fn block_has_predecessors(func: &IrFunction, target: BlockId) -> bool {
    func.blocks.iter().any(|b| match b.terminator {
        Terminator::Jump(dst) => dst == target,
        Terminator::Branch {
            then_block,
            else_block,
            ..
        } => then_block == target || else_block == target,
        Terminator::Return(_) => false,
    })
}

/// Key identifying a deterministic, side-effect-free computation within a single basic block for CSE.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CseKey {
    Unary(IrUnaryOp, TempId),
    Binary(IrBinOp, TempId, TempId),
    Cmp(IrCmpOp, IrCmpDomain, TempId, TempId),
    TupleGet(TempId, usize),
    RangeLen(TempId),
    FloatFromInt(TempId),
    LenStr(TempId),
    LenTuple(TempId),
}

fn optimize_block_expressions(
    temp_types: &[IrType],
    block: &mut BasicBlock,
    allow_global_prop: bool,
    stats: &mut OptStats,
) {
    let mut temp_aliases: BTreeMap<TempId, TempId> = BTreeMap::new();
    let mut temp_consts: BTreeMap<TempId, ConstValue> = BTreeMap::new();
    let mut local_consts: BTreeMap<LocalId, ConstValue> = BTreeMap::new();
    let mut local_temps: BTreeMap<LocalId, TempId> = BTreeMap::new();
    let mut global_consts: BTreeMap<GlobalId, ConstValue> = BTreeMap::new();
    let mut unary_defs: BTreeMap<TempId, (IrUnaryOp, TempId)> = BTreeMap::new();
    let mut cse_table: BTreeMap<CseKey, TempId> = BTreeMap::new();

    let mut rewritten = Vec::with_capacity(block.instructions.len());

    for mut inst in block.instructions.drain(..) {
        // 1. Canonicalize all operand `TempId`s through copy aliases (`%b -> %a`).
        remap_inst_operands(&mut inst.kind, &temp_aliases);

        // 2. Propagate known local/global constants and fold/simplify instructions.
        match &inst.kind {
            InstKind::Const { dst, value } => {
                temp_consts.insert(*dst, value.clone());
                rewritten.push(inst);
                continue;
            }

            InstKind::StoreLocal { local, src } => {
                local_temps.insert(*local, *src);
                if let Some(c) = temp_consts.get(src).cloned() {
                    local_consts.insert(*local, c);
                } else {
                    local_consts.remove(local);
                }
                rewritten.push(inst);
                continue;
            }

            InstKind::LoadLocal { dst, local } => {
                if let Some(c) = local_consts.get(local).cloned() {
                    temp_consts.insert(*dst, c.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: c,
                        },
                        span: inst.span,
                    });
                    continue;
                }
                if let Some(&existing_tmp) = local_temps.get(local) {
                    temp_aliases.insert(*dst, existing_tmp);
                    stats.expressions_simplified += 1;
                    continue;
                }
                local_temps.insert(*local, *dst);
                rewritten.push(inst);
                continue;
            }

            InstKind::StoreGlobal { global, src } => {
                if allow_global_prop && let Some(c) = temp_consts.get(src).cloned() {
                    global_consts.insert(*global, c);
                } else {
                    global_consts.remove(global);
                }
                rewritten.push(inst);
                continue;
            }

            InstKind::LoadGlobal { dst, global } => {
                if allow_global_prop && let Some(c) = global_consts.get(global).cloned() {
                    temp_consts.insert(*dst, c.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: c,
                        },
                        span: inst.span,
                    });
                    continue;
                }
                rewritten.push(inst);
                continue;
            }

            InstKind::Unary { dst, op, src } => {
                if let Some(c_src) = temp_consts.get(src)
                    && let Some(folded) = eval_const_unary(*op, c_src)
                {
                    temp_consts.insert(*dst, folded.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: folded,
                        },
                        span: inst.span,
                    });
                    continue;
                }

                // Double boolean negation: `not (not x)` -> `x`
                if *op == IrUnaryOp::NotBool
                    && let Some(&(IrUnaryOp::NotBool, orig)) = unary_defs.get(src)
                {
                    temp_aliases.insert(*dst, orig);
                    stats.expressions_simplified += 1;
                    continue;
                }

                let key = CseKey::Unary(*op, *src);
                if let Some(&existing) = cse_table.get(&key) {
                    temp_aliases.insert(*dst, existing);
                    stats.expressions_simplified += 1;
                    continue;
                }
                cse_table.insert(key, *dst);
                unary_defs.insert(*dst, (*op, *src));
                rewritten.push(inst);
                continue;
            }

            InstKind::Binary { dst, op, lhs, rhs } => {
                if let (Some(cl), Some(cr)) = (temp_consts.get(lhs), temp_consts.get(rhs))
                    && let Some(folded) = eval_const_binary(*op, cl, cr)
                {
                    temp_consts.insert(*dst, folded.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: folded,
                        },
                        span: inst.span,
                    });
                    continue;
                }

                match simplify_binary(*op, *lhs, *rhs, &temp_consts) {
                    Some(SimplifiedExpr::Copy(alias_target)) => {
                        temp_aliases.insert(*dst, alias_target);
                        if let Some(c) = temp_consts.get(&alias_target).cloned() {
                            temp_consts.insert(*dst, c);
                        }
                        stats.expressions_simplified += 1;
                        continue;
                    }
                    Some(SimplifiedExpr::Const(c)) => {
                        temp_consts.insert(*dst, c.clone());
                        stats.expressions_simplified += 1;
                        rewritten.push(Inst {
                            kind: InstKind::Const {
                                dst: *dst,
                                value: c,
                            },
                            span: inst.span,
                        });
                        continue;
                    }
                    None => {}
                }

                // Normalize commutative integer/float ops for local CSE (`a + b` == `b + a`).
                let (norm_l, norm_r) = if is_commutative_binop(*op) && rhs.0 < lhs.0 {
                    (*rhs, *lhs)
                } else {
                    (*lhs, *rhs)
                };
                let key = CseKey::Binary(*op, norm_l, norm_r);
                if let Some(&existing) = cse_table.get(&key) {
                    temp_aliases.insert(*dst, existing);
                    stats.expressions_simplified += 1;
                    continue;
                }
                cse_table.insert(key, *dst);
                rewritten.push(inst);
                continue;
            }

            InstKind::Cmp {
                dst,
                op,
                domain,
                lhs,
                rhs,
            } => {
                if let (Some(cl), Some(cr)) = (temp_consts.get(lhs), temp_consts.get(rhs))
                    && let Some(res) = eval_const_cmp(*op, *domain, cl, cr)
                {
                    let cval = ConstValue::Bool(res);
                    temp_consts.insert(*dst, cval.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: cval,
                        },
                        span: inst.span,
                    });
                    continue;
                }

                // Reflexive comparison on non-float domains (`x == x` -> true, `x < x` -> false).
                if lhs == rhs && *domain != IrCmpDomain::Float {
                    let res = matches!(op, IrCmpOp::Eq | IrCmpOp::LtEq | IrCmpOp::GtEq);
                    let cval = ConstValue::Bool(res);
                    temp_consts.insert(*dst, cval.clone());
                    stats.expressions_simplified += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: cval,
                        },
                        span: inst.span,
                    });
                    continue;
                }

                let key = CseKey::Cmp(*op, *domain, *lhs, *rhs);
                if let Some(&existing) = cse_table.get(&key) {
                    temp_aliases.insert(*dst, existing);
                    stats.expressions_simplified += 1;
                    continue;
                }
                cse_table.insert(key, *dst);
                rewritten.push(inst);
                continue;
            }

            InstKind::TupleGet { dst, tuple, index } => {
                let key = CseKey::TupleGet(*tuple, *index);
                if let Some(&existing) = cse_table.get(&key) {
                    temp_aliases.insert(*dst, existing);
                    stats.expressions_simplified += 1;
                    continue;
                }
                cse_table.insert(key, *dst);
                rewritten.push(inst);
                continue;
            }

            InstKind::RangeLen { dst, range } => {
                let key = CseKey::RangeLen(*range);
                if let Some(&existing) = cse_table.get(&key) {
                    temp_aliases.insert(*dst, existing);
                    stats.expressions_simplified += 1;
                    continue;
                }
                cse_table.insert(key, *dst);
                rewritten.push(inst);
                continue;
            }

            InstKind::CallBuiltin { dst, builtin, args } => {
                let const_args: Option<Vec<&ConstValue>> =
                    args.iter().map(|a| temp_consts.get(a)).collect();
                if let Some(ref cargs) = const_args
                    && let Some(folded) = eval_const_builtin(*builtin, cargs)
                {
                    temp_consts.insert(*dst, folded.clone());
                    stats.constants_folded += 1;
                    rewritten.push(Inst {
                        kind: InstKind::Const {
                            dst: *dst,
                            value: folded,
                        },
                        span: inst.span,
                    });
                    continue;
                }

                // Note: `LenList` is intentionally excluded from CSE because `list_push` / `list_pop`
                // can mutate a list's length within the same basic block!
                let cse_key = match (builtin, args.first()) {
                    (IrBuiltin::FloatFromInt, Some(&a)) => Some(CseKey::FloatFromInt(a)),
                    (IrBuiltin::LenStr, Some(&a)) => Some(CseKey::LenStr(a)),
                    (IrBuiltin::LenTuple, Some(&a)) => Some(CseKey::LenTuple(a)),
                    _ => None,
                };
                if let Some(key) = cse_key {
                    if let Some(&existing) = cse_table.get(&key) {
                        temp_aliases.insert(*dst, existing);
                        stats.expressions_simplified += 1;
                        continue;
                    }
                    cse_table.insert(key, *dst);
                }

                rewritten.push(inst);
                continue;
            }

            _ => {
                let _ = temp_types;
                rewritten.push(inst);
            }
        }
    }

    // Remap terminator operands and fold constant conditional branches!
    remap_terminator_operands(&mut block.terminator, &temp_aliases);
    if let Terminator::Branch {
        cond,
        then_block,
        else_block,
    } = block.terminator
        && let Some(ConstValue::Bool(flag)) = temp_consts.get(&cond)
    {
        block.terminator = Terminator::Jump(if *flag { then_block } else { else_block });
        stats.branches_simplified += 1;
    }

    block.instructions = rewritten;
}

enum SimplifiedExpr {
    Copy(TempId),
    Const(ConstValue),
}

const fn is_commutative_binop(op: IrBinOp) -> bool {
    matches!(
        op,
        IrBinOp::AddInt | IrBinOp::MulInt | IrBinOp::AddFloat | IrBinOp::MulFloat
    )
}

fn eval_const_unary(op: IrUnaryOp, src: &ConstValue) -> Option<ConstValue> {
    match (op, src) {
        // Trap-aware: `i64::MIN.checked_neg()` is `None` -> preserved for runtime `E6002`!
        (IrUnaryOp::NegInt, ConstValue::Int(v)) => v.checked_neg().map(ConstValue::Int),
        (IrUnaryOp::NegFloat, ConstValue::Float(v)) => Some(ConstValue::Float(-v)),
        (IrUnaryOp::NotBool, ConstValue::Bool(b)) => Some(ConstValue::Bool(!b)),
        _ => None,
    }
}

fn eval_const_binary(op: IrBinOp, lhs: &ConstValue, rhs: &ConstValue) -> Option<ConstValue> {
    match (op, lhs, rhs) {
        (IrBinOp::AddInt, ConstValue::Int(a), ConstValue::Int(b)) => {
            a.checked_add(*b).map(ConstValue::Int)
        }
        (IrBinOp::SubInt, ConstValue::Int(a), ConstValue::Int(b)) => {
            a.checked_sub(*b).map(ConstValue::Int)
        }
        (IrBinOp::MulInt, ConstValue::Int(a), ConstValue::Int(b)) => {
            a.checked_mul(*b).map(ConstValue::Int)
        }
        (IrBinOp::DivIntToFloat, ConstValue::Int(a), ConstValue::Int(b)) => {
            if *b == 0 {
                None
            } else {
                Some(ConstValue::Float((*a as f64) / (*b as f64)))
            }
        }
        (IrBinOp::FloorDivInt, ConstValue::Int(a), ConstValue::Int(b)) => {
            python_floordiv_int(*a, *b).map(ConstValue::Int)
        }
        (IrBinOp::ModInt, ConstValue::Int(a), ConstValue::Int(b)) => {
            python_mod_int(*a, *b).map(ConstValue::Int)
        }
        (IrBinOp::AddFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            Some(ConstValue::Float(a + b))
        }
        (IrBinOp::SubFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            Some(ConstValue::Float(a - b))
        }
        (IrBinOp::MulFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            Some(ConstValue::Float(a * b))
        }
        (IrBinOp::DivFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            if *b == 0.0 {
                None
            } else {
                Some(ConstValue::Float(a / b))
            }
        }
        (IrBinOp::FloorDivFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            if *b == 0.0 {
                None
            } else {
                Some(ConstValue::Float((a / b).floor()))
            }
        }
        (IrBinOp::ModFloat, ConstValue::Float(a), ConstValue::Float(b)) => {
            if *b == 0.0 {
                None
            } else {
                let q = (a / b).floor();
                Some(ConstValue::Float(a - q * b))
            }
        }
        (IrBinOp::ConcatStr, ConstValue::Str(a), ConstValue::Str(b)) => {
            let mut s = String::with_capacity(a.len() + b.len());
            s.push_str(a);
            s.push_str(b);
            Some(ConstValue::Str(s))
        }
        _ => None,
    }
}

fn python_floordiv_int(a: i64, b: i64) -> Option<i64> {
    if b == 0 || (a == i64::MIN && b == -1) {
        return None;
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r ^ b) < 0) {
        Some(q - 1)
    } else {
        Some(q)
    }
}

fn python_mod_int(a: i64, b: i64) -> Option<i64> {
    if b == 0 || (a == i64::MIN && b == -1) {
        return None;
    }
    let r = a % b;
    if r != 0 && ((r ^ b) < 0) {
        Some(r + b)
    } else {
        Some(r)
    }
}

fn eval_const_cmp(
    op: IrCmpOp,
    domain: IrCmpDomain,
    lhs: &ConstValue,
    rhs: &ConstValue,
) -> Option<bool> {
    match (domain, lhs, rhs) {
        (IrCmpDomain::Int, ConstValue::Int(a), ConstValue::Int(b)) => Some(match op {
            IrCmpOp::Eq => a == b,
            IrCmpOp::NotEq => a != b,
            IrCmpOp::Lt => a < b,
            IrCmpOp::LtEq => a <= b,
            IrCmpOp::Gt => a > b,
            IrCmpOp::GtEq => a >= b,
        }),
        (IrCmpDomain::Float, ConstValue::Float(a), ConstValue::Float(b)) => Some(match op {
            IrCmpOp::Eq => a == b,
            IrCmpOp::NotEq => a != b,
            IrCmpOp::Lt => a < b,
            IrCmpOp::LtEq => a <= b,
            IrCmpOp::Gt => a > b,
            IrCmpOp::GtEq => a >= b,
        }),
        (IrCmpDomain::Bool, ConstValue::Bool(a), ConstValue::Bool(b)) => match op {
            IrCmpOp::Eq => Some(a == b),
            IrCmpOp::NotEq => Some(a != b),
            _ => None,
        },
        (IrCmpDomain::Str, ConstValue::Str(a), ConstValue::Str(b)) => Some(match op {
            IrCmpOp::Eq => a == b,
            IrCmpOp::NotEq => a != b,
            IrCmpOp::Lt => a < b,
            IrCmpOp::LtEq => a <= b,
            IrCmpOp::Gt => a > b,
            IrCmpOp::GtEq => a >= b,
        }),
        (IrCmpDomain::Unit, ConstValue::Unit, ConstValue::Unit) => match op {
            IrCmpOp::Eq => Some(true),
            IrCmpOp::NotEq => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn eval_const_builtin(builtin: IrBuiltin, args: &[&ConstValue]) -> Option<ConstValue> {
    match (builtin, args) {
        (IrBuiltin::FloatFromInt, [ConstValue::Int(v)]) => Some(ConstValue::Float(*v as f64)),
        (IrBuiltin::IntFromFloat, [ConstValue::Float(v)]) => {
            if *v >= -9_223_372_036_854_775_808.0 && *v < 9_223_372_036_854_775_808.0 {
                #[allow(clippy::cast_possible_truncation)]
                Some(ConstValue::Int(*v as i64))
            } else {
                None
            }
        }
        (IrBuiltin::LenStr, [ConstValue::Str(s)]) => {
            i64::try_from(s.chars().count()).ok().map(ConstValue::Int)
        }
        (IrBuiltin::StrFromInt, [ConstValue::Int(v)]) => Some(ConstValue::Str(v.to_string())),
        (IrBuiltin::StrFromBool, [ConstValue::Bool(b)]) => Some(ConstValue::Str(
            if *b { "True" } else { "False" }.to_owned(),
        )),
        (IrBuiltin::AbsInt, [ConstValue::Int(v)]) => v.checked_abs().map(ConstValue::Int),
        (IrBuiltin::AbsFloat, [ConstValue::Float(v)]) => Some(ConstValue::Float(v.abs())),
        (IrBuiltin::MinInt, [ConstValue::Int(a), ConstValue::Int(b)]) => {
            Some(ConstValue::Int((*a).min(*b)))
        }
        (IrBuiltin::MaxInt, [ConstValue::Int(a), ConstValue::Int(b)]) => {
            Some(ConstValue::Int((*a).max(*b)))
        }
        (IrBuiltin::StrTrim, [ConstValue::Str(s)]) => Some(ConstValue::Str(s.trim().to_owned())),
        (IrBuiltin::StrUpper, [ConstValue::Str(s)]) => Some(ConstValue::Str(s.to_uppercase())),
        (IrBuiltin::StrLower, [ConstValue::Str(s)]) => Some(ConstValue::Str(s.to_lowercase())),
        (IrBuiltin::StrStartsWith, [ConstValue::Str(s), ConstValue::Str(p)]) => {
            Some(ConstValue::Bool(s.starts_with(p.as_str())))
        }
        (IrBuiltin::StrEndsWith, [ConstValue::Str(s), ConstValue::Str(p)]) => {
            Some(ConstValue::Bool(s.ends_with(p.as_str())))
        }
        (IrBuiltin::StrContains, [ConstValue::Str(s), ConstValue::Str(p)]) => {
            Some(ConstValue::Bool(s.contains(p.as_str())))
        }
        _ => None,
    }
}

fn simplify_binary(
    op: IrBinOp,
    lhs: TempId,
    rhs: TempId,
    consts: &BTreeMap<TempId, ConstValue>,
) -> Option<SimplifiedExpr> {
    let cl = consts.get(&lhs);
    let cr = consts.get(&rhs);

    match op {
        IrBinOp::AddInt => {
            if matches!(cr, Some(ConstValue::Int(0))) {
                return Some(SimplifiedExpr::Copy(lhs));
            }
            if matches!(cl, Some(ConstValue::Int(0))) {
                return Some(SimplifiedExpr::Copy(rhs));
            }
        }
        IrBinOp::SubInt => {
            if matches!(cr, Some(ConstValue::Int(0))) {
                return Some(SimplifiedExpr::Copy(lhs));
            }
            if lhs == rhs {
                return Some(SimplifiedExpr::Const(ConstValue::Int(0)));
            }
        }
        IrBinOp::MulInt => {
            if matches!(cr, Some(ConstValue::Int(1))) {
                return Some(SimplifiedExpr::Copy(lhs));
            }
            if matches!(cl, Some(ConstValue::Int(1))) {
                return Some(SimplifiedExpr::Copy(rhs));
            }
            if matches!(cr, Some(ConstValue::Int(0))) || matches!(cl, Some(ConstValue::Int(0))) {
                return Some(SimplifiedExpr::Const(ConstValue::Int(0)));
            }
        }
        IrBinOp::FloorDivInt => {
            if matches!(cr, Some(ConstValue::Int(1))) {
                return Some(SimplifiedExpr::Copy(lhs));
            }
        }
        IrBinOp::ModInt => {
            // Note: `x % 1 == 0` for all `i64` (never overflows, unlike `i64::MIN % -1`).
            if matches!(cr, Some(ConstValue::Int(1))) {
                return Some(SimplifiedExpr::Const(ConstValue::Int(0)));
            }
        }
        IrBinOp::ConcatStr => {
            if matches!(cr, Some(ConstValue::Str(s)) if s.is_empty()) {
                return Some(SimplifiedExpr::Copy(lhs));
            }
            if matches!(cl, Some(ConstValue::Str(s)) if s.is_empty()) {
                return Some(SimplifiedExpr::Copy(rhs));
            }
        }
        _ => {}
    }
    None
}

fn resolve_alias(mut id: TempId, aliases: &BTreeMap<TempId, TempId>) -> TempId {
    while let Some(&target) = aliases.get(&id) {
        if target == id {
            break;
        }
        id = target;
    }
    id
}

fn remap_inst_operands(kind: &mut InstKind, aliases: &BTreeMap<TempId, TempId>) {
    if aliases.is_empty() {
        return;
    }
    match kind {
        InstKind::Const { .. } | InstKind::LoadLocal { .. } | InstKind::LoadGlobal { .. } => {}
        InstKind::StoreLocal { src, .. } | InstKind::StoreGlobal { src, .. } => {
            *src = resolve_alias(*src, aliases);
        }
        InstKind::Unary { src, .. } => {
            *src = resolve_alias(*src, aliases);
        }
        InstKind::Binary { lhs, rhs, .. } | InstKind::Cmp { lhs, rhs, .. } => {
            *lhs = resolve_alias(*lhs, aliases);
            *rhs = resolve_alias(*rhs, aliases);
        }
        InstKind::MakeList { elements, .. } | InstKind::MakeTuple { elements, .. } => {
            for elem in elements {
                *elem = resolve_alias(*elem, aliases);
            }
        }
        InstKind::MakeRange {
            start, stop, step, ..
        } => {
            *start = resolve_alias(*start, aliases);
            *stop = resolve_alias(*stop, aliases);
            *step = resolve_alias(*step, aliases);
        }
        InstKind::RangeLen { range, .. } => {
            *range = resolve_alias(*range, aliases);
        }
        InstKind::RangeGet { range, index, .. } => {
            *range = resolve_alias(*range, aliases);
            *index = resolve_alias(*index, aliases);
        }
        InstKind::ListGet { list, index, .. } => {
            *list = resolve_alias(*list, aliases);
            *index = resolve_alias(*index, aliases);
        }
        InstKind::ObjectNew { .. } => {}
        InstKind::ObjectGet { object, .. } => {
            *object = resolve_alias(*object, aliases);
        }
        InstKind::ObjectSet { object, value, .. } => {
            *object = resolve_alias(*object, aliases);
            *value = resolve_alias(*value, aliases);
        }
        InstKind::ListSet {
            list, index, value, ..
        } => {
            *list = resolve_alias(*list, aliases);
            *index = resolve_alias(*index, aliases);
            *value = resolve_alias(*value, aliases);
        }
        InstKind::TupleGet { tuple, .. } => {
            *tuple = resolve_alias(*tuple, aliases);
        }
        InstKind::Call { args, .. } | InstKind::CallBuiltin { args, .. } => {
            for arg in args {
                *arg = resolve_alias(*arg, aliases);
            }
        }
    }
}

fn remap_terminator_operands(term: &mut Terminator, aliases: &BTreeMap<TempId, TempId>) {
    if aliases.is_empty() {
        return;
    }
    match term {
        Terminator::Jump(_) => {}
        Terminator::Branch { cond, .. } => {
            *cond = resolve_alias(*cond, aliases);
        }
        Terminator::Return(val) => {
            *val = resolve_alias(*val, aliases);
        }
    }
}

/// Redirects jumps targeting empty single-jump trampoline blocks (`bb_tramp: jmp bb_next`).
fn thread_trampoline_jumps(func: &mut IrFunction) -> bool {
    let mut trampolines: BTreeMap<BlockId, BlockId> = BTreeMap::new();
    for block in &func.blocks {
        if block.id != func.entry
            && block.instructions.is_empty()
            && let Terminator::Jump(next) = block.terminator
            && next != block.id
        {
            trampolines.insert(block.id, next);
        }
    }
    if trampolines.is_empty() {
        return false;
    }

    let resolve_block = |mut bid: BlockId| -> BlockId {
        let mut steps = 0usize;
        while let Some(&next) = trampolines.get(&bid) {
            if next == bid || steps >= trampolines.len() {
                break;
            }
            bid = next;
            steps += 1;
        }
        bid
    };

    let mut changed = false;
    for block in &mut func.blocks {
        match &mut block.terminator {
            Terminator::Jump(target) => {
                let resolved = resolve_block(*target);
                if resolved != *target {
                    *target = resolved;
                    changed = true;
                }
            }
            Terminator::Branch {
                then_block,
                else_block,
                ..
            } => {
                let rt = resolve_block(*then_block);
                let re = resolve_block(*else_block);
                if rt != *then_block || re != *else_block {
                    *then_block = rt;
                    *else_block = re;
                    changed = true;
                }
            }
            Terminator::Return(_) => {}
        }
    }
    changed
}

/// Merges single-predecessor `Jump` chains (`bb_a: ... jmp bb_b` where `bb_b` has no other
/// incoming edges and is not `func.entry`), then re-indexes remaining `BlockId`s densely.
fn merge_linear_blocks(func: &mut IrFunction) -> bool {
    let mut any_merged = false;

    loop {
        let mut pred_counts: Vec<usize> = vec![0; func.blocks.len()];
        if let Some(slot) = pred_counts.get_mut(func.entry.0 as usize) {
            *slot += 1;
        }
        for block in &func.blocks {
            match block.terminator {
                Terminator::Jump(t) => {
                    if let Some(slot) = pred_counts.get_mut(t.0 as usize) {
                        *slot += 1;
                    }
                }
                Terminator::Branch {
                    then_block,
                    else_block,
                    ..
                } => {
                    if let Some(slot) = pred_counts.get_mut(then_block.0 as usize) {
                        *slot += 1;
                    }
                    if let Some(slot) = pred_counts.get_mut(else_block.0 as usize) {
                        *slot += 1;
                    }
                }
                Terminator::Return(_) => {}
            }
        }

        let mut merge_pair: Option<(usize, usize)> = None;
        for (idx, block) in func.blocks.iter().enumerate() {
            if let Terminator::Jump(target) = block.terminator {
                let t_idx = target.0 as usize;
                if t_idx != idx && pred_counts.get(t_idx).copied() == Some(1) {
                    merge_pair = Some((idx, t_idx));
                    break;
                }
            }
        }

        let Some((src_idx, dst_idx)) = merge_pair else {
            break;
        };

        let dst_insts = std::mem::take(&mut func.blocks[dst_idx].instructions);
        let dst_term = func.blocks[dst_idx].terminator.clone();
        let dst_term_span = func.blocks[dst_idx].terminator_span;

        func.blocks[src_idx].instructions.extend(dst_insts);
        func.blocks[src_idx].terminator = dst_term;
        func.blocks[src_idx].terminator_span = dst_term_span;

        // Remove `dst_idx` and densely renumber `BlockId`s.
        func.blocks.remove(dst_idx);
        let mut remap: BTreeMap<BlockId, BlockId> = BTreeMap::new();
        for (new_i, b) in func.blocks.iter_mut().enumerate() {
            let new_id = BlockId(u32::try_from(new_i).unwrap_or(u32::MAX));
            remap.insert(b.id, new_id);
            b.id = new_id;
        }
        for b in &mut func.blocks {
            match &mut b.terminator {
                Terminator::Jump(t) => {
                    *t = remap[t];
                }
                Terminator::Branch {
                    then_block,
                    else_block,
                    ..
                } => {
                    *then_block = remap[then_block];
                    *else_block = remap[else_block];
                }
                Terminator::Return(_) => {}
            }
        }
        func.entry = remap[&func.entry];
        any_merged = true;
    }

    any_merged
}

/// Removes basic blocks unreachable from `func.entry` and re-indexes remaining `BlockId`s densely.
fn eliminate_unreachable_blocks(func: &mut IrFunction, stats: &mut OptStats) {
    let mut reachable = BTreeSet::new();
    let mut queue = VecDeque::new();
    reachable.insert(func.entry);
    queue.push_back(func.entry);

    while let Some(bid) = queue.pop_front() {
        let Some(block) = func.blocks.get(bid.0 as usize) else {
            continue;
        };
        match block.terminator {
            Terminator::Jump(target) => {
                if reachable.insert(target) {
                    queue.push_back(target);
                }
            }
            Terminator::Branch {
                then_block,
                else_block,
                ..
            } => {
                if reachable.insert(then_block) {
                    queue.push_back(then_block);
                }
                if reachable.insert(else_block) {
                    queue.push_back(else_block);
                }
            }
            Terminator::Return(_) => {}
        }
    }

    if reachable.len() == func.blocks.len() {
        return;
    }

    let removed = func.blocks.len() - reachable.len();
    stats.unreachable_blocks_removed += removed;

    let mut block_remap: BTreeMap<BlockId, BlockId> = BTreeMap::new();
    let mut new_blocks = Vec::with_capacity(reachable.len());

    for block in func.blocks.drain(..) {
        if reachable.contains(&block.id) {
            let new_id = BlockId(u32::try_from(new_blocks.len()).unwrap_or(u32::MAX));
            block_remap.insert(block.id, new_id);
            new_blocks.push(block);
        }
    }

    for block in &mut new_blocks {
        block.id = block_remap[&block.id];
        match &mut block.terminator {
            Terminator::Jump(target) => {
                *target = block_remap[target];
            }
            Terminator::Branch {
                then_block,
                else_block,
                ..
            } => {
                *then_block = block_remap[then_block];
                *else_block = block_remap[else_block];
            }
            Terminator::Return(_) => {}
        }
    }

    func.entry = block_remap[&func.entry];
    func.blocks = new_blocks;
}

/// Backward liveness sweep inside a basic block deleting unused instructions that
/// are strictly pure and guaranteed never to trap at runtime.
fn eliminate_dead_pure_instructions(block: &mut BasicBlock, stats: &mut OptStats) {
    let mut live_temps = BTreeSet::new();
    match block.terminator {
        Terminator::Jump(_) => {}
        Terminator::Branch { cond, .. } => {
            live_temps.insert(cond);
        }
        Terminator::Return(val) => {
            live_temps.insert(val);
        }
    }

    let mut kept_rev = Vec::with_capacity(block.instructions.len());
    for inst in block.instructions.drain(..).rev() {
        if let Some(dst) = pure_non_trapping_dst(&inst.kind)
            && !live_temps.contains(&dst)
        {
            stats.dead_instructions_removed += 1;
            continue;
        }
        record_used_temps(&inst.kind, &mut live_temps);
        kept_rev.push(inst);
    }
    kept_rev.reverse();
    block.instructions = kept_rev;
}

/// Returns `Some(dst)` ONLY if the instruction has zero observable side effects
/// AND cannot trigger any runtime trap (`E6001`–`E6005`).
const fn pure_non_trapping_dst(kind: &InstKind) -> Option<TempId> {
    match kind {
        InstKind::Const { dst, .. }
        | InstKind::LoadLocal { dst, .. }
        | InstKind::LoadGlobal { dst, .. }
        | InstKind::Cmp { dst, .. }
        | InstKind::RangeLen { dst, .. }
        | InstKind::RangeGet { dst, .. }
        | InstKind::TupleGet { dst, .. } => Some(*dst),

        // `NegInt` is intentionally excluded because `-i64::MIN` traps with `E6002`.
        InstKind::Unary {
            dst,
            op: IrUnaryOp::NegFloat | IrUnaryOp::NotBool,
            ..
        } => Some(*dst),

        // Checked `i64` ops, divisions/modulos (`E6001`), and arena allocations are excluded.
        InstKind::Binary {
            dst,
            op: IrBinOp::AddFloat | IrBinOp::SubFloat | IrBinOp::MulFloat,
            ..
        } => Some(*dst),

        InstKind::CallBuiltin {
            dst,
            builtin:
                IrBuiltin::FloatFromInt
                | IrBuiltin::LenStr
                | IrBuiltin::LenList
                | IrBuiltin::LenTuple
                | IrBuiltin::AbsFloat
                | IrBuiltin::MinInt
                | IrBuiltin::MinFloat
                | IrBuiltin::MaxInt
                | IrBuiltin::MaxFloat
                | IrBuiltin::PowFloat
                | IrBuiltin::StrStartsWith
                | IrBuiltin::StrEndsWith
                | IrBuiltin::StrContains
                | IrBuiltin::StrFind,
            ..
        } => Some(*dst),

        _ => None,
    }
}

fn record_used_temps(kind: &InstKind, live: &mut BTreeSet<TempId>) {
    match kind {
        InstKind::Const { .. } | InstKind::LoadLocal { .. } | InstKind::LoadGlobal { .. } => {}
        InstKind::StoreLocal { src, .. }
        | InstKind::StoreGlobal { src, .. }
        | InstKind::Unary { src, .. } => {
            live.insert(*src);
        }
        InstKind::Binary { lhs, rhs, .. } | InstKind::Cmp { lhs, rhs, .. } => {
            live.insert(*lhs);
            live.insert(*rhs);
        }
        InstKind::MakeList { elements, .. } | InstKind::MakeTuple { elements, .. } => {
            for &e in elements {
                live.insert(e);
            }
        }
        InstKind::MakeRange {
            start, stop, step, ..
        } => {
            live.insert(*start);
            live.insert(*stop);
            live.insert(*step);
        }
        InstKind::RangeLen { range, .. } => {
            live.insert(*range);
        }
        InstKind::RangeGet { range, index, .. } => {
            live.insert(*range);
            live.insert(*index);
        }
        InstKind::ListGet { list, index, .. } => {
            live.insert(*list);
            live.insert(*index);
        }
        InstKind::ListSet {
            list, index, value, ..
        } => {
            live.insert(*list);
            live.insert(*index);
            live.insert(*value);
        }
        InstKind::TupleGet { tuple, .. } => {
            live.insert(*tuple);
        }
        InstKind::ObjectNew { .. } => {}
        InstKind::ObjectGet { object, .. } => {
            live.insert(*object);
        }
        InstKind::ObjectSet { object, value, .. } => {
            live.insert(*object);
            live.insert(*value);
        }
        InstKind::Call { args, .. } | InstKind::CallBuiltin { args, .. } => {
            for &a in args {
                live.insert(a);
            }
        }
    }
}
