//! Deterministic textual representation of Pyzen IR for debugging and testing.

use std::fmt::{self, Write as _};

use crate::ir::{
    ConstValue, FuncId, GlobalId, InstKind, IrBinOp, IrBuiltin, IrCmpDomain, IrCmpOp, IrFunction,
    IrModule, IrUnaryOp, LocalId, TempId, Terminator,
};

/// Formats an [`IrModule`] into human-readable textual IR.
#[must_use]
pub fn format_module(module: &IrModule) -> String {
    module.to_string()
}

impl fmt::Display for IrModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "; Pyzen IR Module (entry = fn{})", self.entry_func.0)?;
        for global in &self.globals {
            writeln!(
                f,
                "global @g{} ({}): {}",
                global.id.0, global.name, global.ty
            )?;
        }
        if !self.globals.is_empty() {
            writeln!(f)?;
        }

        for (idx, func) in self.functions.iter().enumerate() {
            if idx > 0 {
                writeln!(f)?;
            }
            write!(f, "{func}")?;
        }
        Ok(())
    }
}

impl fmt::Display for IrFunction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "func fn{} @{}(", self.id.0, self.name)?;
        for (i, (local_id, ty)) in self.params.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            let name = self
                .locals
                .get(local_id.0 as usize)
                .map_or("?", |slot| slot.name.as_str());
            write!(f, "$l{}({name}): {ty}", local_id.0)?;
        }
        writeln!(f, ") -> {} {{", self.return_type)?;

        for local in &self.locals {
            let is_param = self.params.iter().any(|(pid, _)| *pid == local.id);
            if !is_param {
                writeln!(f, "  local $l{} ({}): {}", local.id.0, local.name, local.ty)?;
            }
        }

        for block in &self.blocks {
            writeln!(f, "  bb{}:", block.id.0)?;
            for inst in &block.instructions {
                write!(f, "    ")?;
                fmt_inst(f, &inst.kind, self)?;
                writeln!(f)?;
            }
            write!(f, "    ")?;
            fmt_terminator(f, &block.terminator)?;
            writeln!(f)?;
        }

        writeln!(f, "}}")
    }
}

fn fmt_temp_def(f: &mut fmt::Formatter<'_>, dst: TempId, func: &IrFunction) -> fmt::Result {
    if let Some(ty) = func.temps.get(dst.0 as usize) {
        write!(f, "%{}: {ty} = ", dst.0)
    } else {
        write!(f, "%{}: <invalid> = ", dst.0)
    }
}

fn fmt_temp_list(temps: &[TempId]) -> String {
    let mut out = String::new();
    for (i, t) in temps.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "%{}", t.0);
    }
    out
}

fn fmt_inst(f: &mut fmt::Formatter<'_>, kind: &InstKind, func: &IrFunction) -> fmt::Result {
    match kind {
        InstKind::Const { dst, value } => {
            fmt_temp_def(f, *dst, func)?;
            match value {
                ConstValue::Int(v) => write!(f, "const.int {v}"),
                ConstValue::Float(v) => write!(f, "const.float {v:?}"),
                ConstValue::Bool(v) => write!(f, "const.bool {v}"),
                ConstValue::Str(s) => write!(f, "const.str {s:?}"),
                ConstValue::Unit => f.write_str("const.unit"),
            }
        }
        InstKind::LoadLocal { dst, local } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "load_local $l{}", local.0)
        }
        InstKind::StoreLocal { local, src } => {
            write!(f, "store_local $l{}, %{}", local.0, src.0)
        }
        InstKind::LoadGlobal {
            dst,
            global: GlobalId(gid),
        } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "load_global @g{gid}")
        }
        InstKind::StoreGlobal {
            global: GlobalId(gid),
            src,
        } => {
            write!(f, "store_global @g{gid}, %{}", src.0)
        }
        InstKind::Unary { dst, op, src } => {
            fmt_temp_def(f, *dst, func)?;
            let name = match op {
                IrUnaryOp::NegInt => "neg.int",
                IrUnaryOp::NegFloat => "neg.float",
                IrUnaryOp::NotBool => "not.bool",
            };
            write!(f, "{name} %{}", src.0)
        }
        InstKind::Binary { dst, op, lhs, rhs } => {
            fmt_temp_def(f, *dst, func)?;
            let name = match op {
                IrBinOp::AddInt => "add.int",
                IrBinOp::SubInt => "sub.int",
                IrBinOp::MulInt => "mul.int",
                IrBinOp::DivIntToFloat => "div.int_to_float",
                IrBinOp::FloorDivInt => "floordiv.int",
                IrBinOp::ModInt => "mod.int",
                IrBinOp::AddFloat => "add.float",
                IrBinOp::SubFloat => "sub.float",
                IrBinOp::MulFloat => "mul.float",
                IrBinOp::DivFloat => "div.float",
                IrBinOp::FloorDivFloat => "floordiv.float",
                IrBinOp::ModFloat => "mod.float",
                IrBinOp::ConcatStr => "concat.str",
            };
            write!(f, "{name} %{}, %{}", lhs.0, rhs.0)
        }
        InstKind::Cmp {
            dst,
            op,
            domain,
            lhs,
            rhs,
        } => {
            fmt_temp_def(f, *dst, func)?;
            let rel = match op {
                IrCmpOp::Eq => "eq",
                IrCmpOp::NotEq => "ne",
                IrCmpOp::Lt => "lt",
                IrCmpOp::LtEq => "le",
                IrCmpOp::Gt => "gt",
                IrCmpOp::GtEq => "ge",
            };
            let dom = match domain {
                IrCmpDomain::Int => "int",
                IrCmpDomain::Float => "float",
                IrCmpDomain::Bool => "bool",
                IrCmpDomain::Str => "str",
                IrCmpDomain::Unit => "unit",
            };
            write!(f, "cmp.{rel}.{dom} %{}, %{}", lhs.0, rhs.0)
        }
        InstKind::MakeList {
            dst,
            elem_ty,
            elements,
        } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "make_list[{elem_ty}]({})", fmt_temp_list(elements))
        }
        InstKind::MakeTuple { dst, elements, .. } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "make_tuple({})", fmt_temp_list(elements))
        }
        InstKind::MakeRange {
            dst,
            start,
            stop,
            step,
        } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "make_range(%{}, %{}, %{})", start.0, stop.0, step.0)
        }
        InstKind::RangeLen { dst, range } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "range_len %{}", range.0)
        }
        InstKind::RangeGet { dst, range, index } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "range_get %{}, %{}", range.0, index.0)
        }
        InstKind::ListGet { dst, list, index } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "list_get %{}, %{}", list.0, index.0)
        }
        InstKind::ListSet { list, index, value } => {
            write!(f, "list_set %{}, %{}, %{}", list.0, index.0, value.0)
        }
        InstKind::TupleGet { dst, tuple, index } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "tuple_get %{}.{index}", tuple.0)
        }
        InstKind::Call {
            dst,
            func: FuncId(fid),
            args,
        } => {
            fmt_temp_def(f, *dst, func)?;
            write!(f, "call fn{fid}({})", fmt_temp_list(args))
        }
        InstKind::CallBuiltin { dst, builtin, args } => {
            fmt_temp_def(f, *dst, func)?;
            let bname = match builtin {
                IrBuiltin::PrintInt => "print.int",
                IrBuiltin::PrintFloat => "print.float",
                IrBuiltin::PrintBool => "print.bool",
                IrBuiltin::PrintStr => "print.str",
                IrBuiltin::LenStr => "len.str",
                IrBuiltin::LenList => "len.list",
                IrBuiltin::LenTuple => "len.tuple",
                IrBuiltin::IntFromFloat => "int_from_float",
                IrBuiltin::FloatFromInt => "float_from_int",
                IrBuiltin::StrFromInt => "str_from_int",
                IrBuiltin::StrFromFloat => "str_from_float",
                IrBuiltin::StrFromBool => "str_from_bool",
                IrBuiltin::Input => "input",
            };
            write!(f, "call_builtin @{bname}({})", fmt_temp_list(args))
        }
    }
}

fn fmt_terminator(f: &mut fmt::Formatter<'_>, term: &Terminator) -> fmt::Result {
    match term {
        Terminator::Jump(target) => write!(f, "jmp bb{}", target.0),
        Terminator::Branch {
            cond,
            then_block,
            else_block,
        } => {
            write!(f, "br %{}, bb{}, bb{}", cond.0, then_block.0, else_block.0)
        }
        Terminator::Return(val) => write!(f, "ret %{}", val.0),
    }
}

#[allow(dead_code)]
const fn _keep_local_id_used(_id: LocalId) {}
