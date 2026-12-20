//! Core intermediate representation (IR) types, instructions, and basic blocks.
//!
//! This module is deliberately independent of `pyzen-ast` so that future
//! optimization passes and the Cranelift code generator depend only on
//! verified control-flow structures and static [`IrType`]s.

use std::fmt;

use pyzen_source::Span;

/// Static value representation in Pyzen IR.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IrType {
    /// 64-bit signed integer (`i64`).
    Int,
    /// 64-bit IEEE-754 float (`f64`).
    Float,
    /// Boolean (`u8` 0 or 1).
    Bool,
    /// Arena-backed immutable UTF-8 string slice.
    Str,
    /// Zero-sized unit value (`None`).
    Unit,
    /// Arena-backed fixed-length mutable homogeneous list.
    List(Box<IrType>),
    /// Arena-backed heterogeneous immutable tuple.
    Tuple(Vec<IrType>),
    /// Arithmetic integer sequence `(start, stop, step)`.
    Range,
    /// Arena-backed instance of a user-defined class identified by its canonical name.
    Class(String),
}

impl fmt::Display for IrType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int => f.write_str("int"),
            Self::Float => f.write_str("float"),
            Self::Bool => f.write_str("bool"),
            Self::Str => f.write_str("str"),
            Self::Unit => f.write_str("unit"),
            Self::List(elem) => write!(f, "list[{elem}]"),
            Self::Tuple(elems) => {
                f.write_str("tuple[")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{elem}")?;
                }
                f.write_str("]")
            }
            Self::Range => f.write_str("range"),
            Self::Class(name) => write!(f, "class[{name}]"),
        }
    }
}

/// Identifier of a module-level global variable slot (`@g0`, `@g1`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlobalId(pub u32);

/// Identifier of an IR function (`fn0`, `fn1`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FuncId(pub u32);

/// Identifier of a function-scoped local variable slot (`$l0`, `$l1`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(pub u32);

/// Identifier of a block-local single-assignment temporary (`%0`, `%1`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempId(pub u32);

/// Identifier of a basic block within a function (`bb0`, `bb1`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(pub u32);

/// Metadata for a module-level variable slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalSlot {
    /// Slot identifier.
    pub id: GlobalId,
    /// Original source identifier.
    pub name: String,
    /// Static type stored in this global slot.
    pub ty: IrType,
}

/// Metadata for a function-local variable slot (user variable, parameter, or compiler temporary slot).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSlot {
    /// Slot identifier.
    pub id: LocalId,
    /// Debug name (`x`, `_tmp0`, ...).
    pub name: String,
    /// Static type stored in this local slot.
    pub ty: IrType,
}

/// Immediate constant payload.
#[derive(Clone, Debug, PartialEq)]
pub enum ConstValue {
    /// 64-bit signed integer constant.
    Int(i64),
    /// 64-bit IEEE-754 float constant.
    Float(f64),
    /// Boolean constant.
    Bool(bool),
    /// UTF-8 string constant.
    Str(String),
    /// Unit (`None`) constant.
    Unit,
}

impl ConstValue {
    /// Returns the [`IrType`] of this constant.
    #[must_use]
    pub const fn ty(&self) -> IrType {
        match self {
            Self::Int(_) => IrType::Int,
            Self::Float(_) => IrType::Float,
            Self::Bool(_) => IrType::Bool,
            Self::Str(_) => IrType::Str,
            Self::Unit => IrType::Unit,
        }
    }
}

/// Monomorphic unary opcodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrUnaryOp {
    /// Checked `i64` negation (`-x`, traps with `E6002` on `i64::MIN`).
    NegInt,
    /// IEEE-754 `f64` negation (`-x`).
    NegFloat,
    /// Logical boolean negation (`not x`).
    NotBool,
}

/// Monomorphic binary opcodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrBinOp {
    /// Checked `i64` addition (`E6002` on overflow).
    AddInt,
    /// Checked `i64` subtraction (`E6002` on overflow).
    SubInt,
    /// Checked `i64` multiplication (`E6002` on overflow).
    MulInt,
    /// True division of two `i64` values yielding `f64` (`E6001` if divisor is 0).
    DivIntToFloat,
    /// Python floor division of two `i64` values (`E6001` on 0, `E6002` on `MIN // -1`).
    FloorDivInt,
    /// Python modulo of two `i64` values (`E6001` on 0, `E6002` on `MIN % -1`).
    ModInt,
    /// IEEE-754 `f64` addition.
    AddFloat,
    /// IEEE-754 `f64` subtraction.
    SubFloat,
    /// IEEE-754 `f64` multiplication.
    MulFloat,
    /// IEEE-754 `f64` division (`E6001` if divisor is `0.0`).
    DivFloat,
    /// Python floor division on `f64` (`E6001` if divisor is `0.0`).
    FloorDivFloat,
    /// Python modulo on `f64` (`E6001` if divisor is `0.0`).
    ModFloat,
    /// UTF-8 string concatenation in arena.
    ConcatStr,
}

/// Comparison relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrCmpOp {
    /// `==`
    Eq,
    /// `!=`
    NotEq,
    /// `<`
    Lt,
    /// `<=`
    LtEq,
    /// `>`
    Gt,
    /// `>=`
    GtEq,
}

/// Monomorphic domain of a comparison instruction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrCmpDomain {
    /// Signed 64-bit integer comparison.
    Int,
    /// IEEE-754 64-bit float comparison.
    Float,
    /// Boolean equality (`==`, `!=` only).
    Bool,
    /// Lexicographical Unicode scalar string comparison.
    Str,
    /// Unit (`None`) equality (`==`, `!=` only).
    Unit,
}

/// Monomorphized builtin and Phase 11 standard-library operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IrBuiltin {
    /// `print(x: int) -> unit`
    PrintInt,
    /// `print(x: float) -> unit`
    PrintFloat,
    /// `print(x: bool) -> unit`
    PrintBool,
    /// `print(x: str) -> unit`
    PrintStr,
    /// `eprint(x: int) -> unit`
    EprintInt,
    /// `eprint(x: float) -> unit`
    EprintFloat,
    /// `eprint(x: bool) -> unit`
    EprintBool,
    /// `eprint(x: str) -> unit`
    EprintStr,
    /// `len(x: str) -> int` (counts Unicode scalar values)
    LenStr,
    /// `len(x: list[T]) -> int`
    LenList,
    /// `len(x: tuple[...]) -> int`
    LenTuple,
    /// `int(x: float) -> int` (truncates toward zero; `E6002` on NaN/inf/out-of-range)
    IntFromFloat,
    /// `float(x: int) -> float`
    FloatFromInt,
    /// `str(x: int) -> str`
    StrFromInt,
    /// `str(x: float) -> str`
    StrFromFloat,
    /// `str(x: bool) -> str`
    StrFromBool,
    /// `input() -> str`
    Input,
    /// `parse_int(s: str) -> int` (`E6007` on invalid/overflow)
    ParseInt,
    /// `parse_float(s: str) -> float` (`E6007` on invalid)
    ParseFloat,
    /// `ord(c: str) -> int` (`E6007` if `len(c) != 1`)
    Ord,
    /// `chr(code: int) -> str` (`E6007` if invalid Unicode scalar)
    Chr,
    /// `str_trim(s: str) -> str`
    StrTrim,
    /// `str_upper(s: str) -> str`
    StrUpper,
    /// `str_lower(s: str) -> str`
    StrLower,
    /// `str_starts_with(s: str, prefix: str) -> bool`
    StrStartsWith,
    /// `str_ends_with(s: str, suffix: str) -> bool`
    StrEndsWith,
    /// `str_contains(s: str, sub: str) -> bool`
    StrContains,
    /// `str_find(s: str, sub: str) -> int`
    StrFind,
    /// `str_replace(s: str, old: str, new: str) -> str`
    StrReplace,
    /// `str_slice(s: str, start: int, end: int) -> str` (`E6003` on out-of-bounds)
    StrSlice,
    /// `str_split(s: str, sep: str) -> list[str]` (`E6007` if `sep == ""`)
    StrSplit,
    /// `str_join(parts: list[str], sep: str) -> str`
    StrJoin,
    /// `list_push(xs: list[T], val: T) -> unit`
    ListPush,
    /// `list_pop(xs: list[T]) -> T` (`E6003` if empty)
    ListPop,
    /// `list_concat(a: list[T], b: list[T]) -> list[T]`
    ListConcat,
    /// `list_slice(xs: list[T], start: int, end: int) -> list[T]` (`E6003` on out-of-bounds)
    ListSlice,
    /// `tuple_to_list(t: tuple[T, ...]) -> list[T]`
    TupleToList,
    /// `abs(x: int) -> int` (`E6002` on `i64::MIN`)
    AbsInt,
    /// `abs(x: float) -> float`
    AbsFloat,
    /// `min(a: int, b: int) -> int`
    MinInt,
    /// `min(a: float, b: float) -> float`
    MinFloat,
    /// `max(a: int, b: int) -> int`
    MaxInt,
    /// `max(a: float, b: float) -> float`
    MaxFloat,
    /// `sum(xs: list[int]) -> int` (`E6002` on overflow)
    SumInt,
    /// `sum(xs: list[float]) -> float`
    SumFloat,
    /// `pow_int(base: int, exp: int) -> int` (`E6007` if `exp < 0`, `E6002` on overflow)
    PowInt,
    /// `pow_float(base: float, exp: float) -> float`
    PowFloat,
    /// `sqrt(x: float) -> float` (`E6007` if `x < 0.0`)
    Sqrt,
    /// `floor(x: float) -> int` (`E6002` on NaN/inf/out-of-range)
    Floor,
    /// `ceil(x: float) -> int` (`E6002` on NaN/inf/out-of-range)
    Ceil,
    /// `round(x: float) -> int` (`E6002` on NaN/inf/out-of-range)
    Round,
    /// `clamp_int(val: int, lo: int, hi: int) -> int` (`E6007` if `lo > hi`)
    ClampInt,
    /// `clamp_float(val: float, lo: float, hi: float) -> float` (`E6007` if `lo > hi` or NaN bounds)
    ClampFloat,
    /// `assert_true(cond: bool, msg: str) -> unit` (`E6006` if `!cond`)
    AssertTrue,
    /// `panic(msg: str) -> unit` (`E6006` unconditionally)
    Panic,
    /// `read_file(path: str) -> str` (`E6005` on I/O failure)
    ReadFile,
    /// `write_file(path: str, content: str) -> unit` (`E6005` on I/O failure)
    WriteFile,
    /// `append_file(path: str, content: str) -> unit` (`E6005` on I/O failure)
    AppendFile,
    /// `file_exists(path: str) -> bool`
    FileExists,
}

impl IrBuiltin {
    /// Canonical mnemonic printed in textual `pyzen-ir`.
    #[must_use]
    pub const fn mnemonic(self) -> &'static str {
        match self {
            Self::PrintInt => "print.int",
            Self::PrintFloat => "print.float",
            Self::PrintBool => "print.bool",
            Self::PrintStr => "print.str",
            Self::EprintInt => "eprint.int",
            Self::EprintFloat => "eprint.float",
            Self::EprintBool => "eprint.bool",
            Self::EprintStr => "eprint.str",
            Self::LenStr => "len.str",
            Self::LenList => "len.list",
            Self::LenTuple => "len.tuple",
            Self::IntFromFloat => "int_from_float",
            Self::FloatFromInt => "float_from_int",
            Self::StrFromInt => "str_from_int",
            Self::StrFromFloat => "str_from_float",
            Self::StrFromBool => "str_from_bool",
            Self::Input => "input",
            Self::ParseInt => "parse_int",
            Self::ParseFloat => "parse_float",
            Self::Ord => "ord",
            Self::Chr => "chr",
            Self::StrTrim => "str_trim",
            Self::StrUpper => "str_upper",
            Self::StrLower => "str_lower",
            Self::StrStartsWith => "str_starts_with",
            Self::StrEndsWith => "str_ends_with",
            Self::StrContains => "str_contains",
            Self::StrFind => "str_find",
            Self::StrReplace => "str_replace",
            Self::StrSlice => "str_slice",
            Self::StrSplit => "str_split",
            Self::StrJoin => "str_join",
            Self::ListPush => "list_push",
            Self::ListPop => "list_pop",
            Self::ListConcat => "list_concat",
            Self::ListSlice => "list_slice",
            Self::TupleToList => "tuple_to_list",
            Self::AbsInt => "abs.int",
            Self::AbsFloat => "abs.float",
            Self::MinInt => "min.int",
            Self::MinFloat => "min.float",
            Self::MaxInt => "max.int",
            Self::MaxFloat => "max.float",
            Self::SumInt => "sum.int",
            Self::SumFloat => "sum.float",
            Self::PowInt => "pow.int",
            Self::PowFloat => "pow.float",
            Self::Sqrt => "sqrt",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
            Self::ClampInt => "clamp.int",
            Self::ClampFloat => "clamp.float",
            Self::AssertTrue => "assert_true",
            Self::Panic => "panic",
            Self::ReadFile => "read_file",
            Self::WriteFile => "write_file",
            Self::AppendFile => "append_file",
            Self::FileExists => "file_exists",
        }
    }
}

/// A single straight-line IR instruction paired with its source [`Span`].
#[derive(Clone, Debug, PartialEq)]
pub struct Inst {
    /// Instruction operation and operands.
    pub kind: InstKind,
    /// Originating source span (used for runtime diagnostics and debug info).
    pub span: Span,
}

/// Straight-line (non-branching) IR instruction variants.
#[derive(Clone, Debug, PartialEq)]
pub enum InstKind {
    /// Materialize an immediate constant into `dst`.
    Const {
        /// Destination temporary.
        dst: TempId,
        /// Constant payload.
        value: ConstValue,
    },
    /// Read function-local slot `local` into `dst`.
    LoadLocal {
        /// Destination temporary.
        dst: TempId,
        /// Source local slot.
        local: LocalId,
    },
    /// Write temporary `src` into function-local slot `local`.
    StoreLocal {
        /// Target local slot.
        local: LocalId,
        /// Value temporary.
        src: TempId,
    },
    /// Read module-global slot `global` into `dst`.
    LoadGlobal {
        /// Destination temporary.
        dst: TempId,
        /// Source global slot.
        global: GlobalId,
    },
    /// Write temporary `src` into module-global slot `global`.
    StoreGlobal {
        /// Target global slot.
        global: GlobalId,
        /// Value temporary.
        src: TempId,
    },
    /// Monomorphic unary operation.
    Unary {
        /// Destination temporary.
        dst: TempId,
        /// Unary opcode.
        op: IrUnaryOp,
        /// Source temporary.
        src: TempId,
    },
    /// Monomorphic binary operation.
    Binary {
        /// Destination temporary.
        dst: TempId,
        /// Binary opcode.
        op: IrBinOp,
        /// Left operand temporary.
        lhs: TempId,
        /// Right operand temporary.
        rhs: TempId,
    },
    /// Monomorphic comparison producing `IrType::Bool`.
    Cmp {
        /// Destination `bool` temporary.
        dst: TempId,
        /// Comparison relation.
        op: IrCmpOp,
        /// Operand domain.
        domain: IrCmpDomain,
        /// Left operand temporary.
        lhs: TempId,
        /// Right operand temporary.
        rhs: TempId,
    },
    /// Construct a homogeneous `list[elem_ty]` in the arena.
    MakeList {
        /// Destination `list[elem_ty]` temporary.
        dst: TempId,
        /// Static element type.
        elem_ty: IrType,
        /// Element temporaries in order.
        elements: Vec<TempId>,
    },
    /// Construct a heterogeneous `tuple[elem_tys...]` in the arena.
    MakeTuple {
        /// Destination `tuple[...]` temporary.
        dst: TempId,
        /// Static element types.
        elem_tys: Vec<IrType>,
        /// Element temporaries in order.
        elements: Vec<TempId>,
    },
    /// Construct a `range(start, stop, step)` value (`E6001` at runtime if `step == 0`).
    MakeRange {
        /// Destination `range` temporary.
        dst: TempId,
        /// Start `int` temporary.
        start: TempId,
        /// Stop `int` temporary.
        stop: TempId,
        /// Step `int` temporary.
        step: TempId,
    },
    /// Compute number of elements in a `range` (`>= 0`).
    RangeLen {
        /// Destination `int` temporary.
        dst: TempId,
        /// Source `range` temporary.
        range: TempId,
    },
    /// Compute the `index`-th element (`start + index * step`) of `range`.
    RangeGet {
        /// Destination `int` temporary.
        dst: TempId,
        /// Source `range` temporary.
        range: TempId,
        /// Zero-based `int` index temporary.
        index: TempId,
    },
    /// Bounds-checked list read `list[index]` (`E6003` if negative or `>= len`).
    ListGet {
        /// Destination element temporary.
        dst: TempId,
        /// Source `list[T]` temporary.
        list: TempId,
        /// `int` index temporary.
        index: TempId,
    },
    /// Bounds-checked in-place list element write `list[index] = value` (`E6003` if out of bounds).
    ListSet {
        /// Target `list[T]` temporary.
        list: TempId,
        /// `int` index temporary.
        index: TempId,
        /// Value temporary of type `T`.
        value: TempId,
    },
    /// Static-index tuple field read `tuple[index]`.
    TupleGet {
        /// Destination field temporary.
        dst: TempId,
        /// Source `tuple[...]` temporary.
        tuple: TempId,
        /// Compile-time verified field index.
        index: usize,
    },
    /// Allocate a class instance with `field_tys.len()` zero-initialized slots in the arena.
    ObjectNew {
        /// Destination class-instance temporary.
        dst: TempId,
        /// Canonical class name (`Usuario` or `modelos::Usuario`).
        class: String,
        /// Static types of the fields in slot order.
        field_tys: Vec<IrType>,
    },
    /// Static-index object field read `obj.campo`.
    ObjectGet {
        /// Destination field temporary.
        dst: TempId,
        /// Source class-instance temporary.
        object: TempId,
        /// Compile-time verified field slot index.
        field: usize,
        /// Static type of the read field.
        field_ty: IrType,
    },
    /// Static-index object field write `obj.campo = value`.
    ObjectSet {
        /// Target class-instance temporary.
        object: TempId,
        /// Compile-time verified field slot index.
        field: usize,
        /// Value temporary of the field's static type.
        value: TempId,
        /// Static type of the written field.
        field_ty: IrType,
    },
    /// Direct call to a user-defined IR function.
    Call {
        /// Destination temporary receiving the return value.
        dst: TempId,
        /// Target function identifier.
        func: FuncId,
        /// Positional argument temporaries.
        args: Vec<TempId>,
    },
    /// Direct call to a monomorphized runtime builtin.
    CallBuiltin {
        /// Destination temporary receiving the builtin result.
        dst: TempId,
        /// Builtin opcode.
        builtin: IrBuiltin,
        /// Positional argument temporaries.
        args: Vec<TempId>,
    },
}

/// Control-flow terminator ending a [`BasicBlock`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Terminator {
    /// Unconditional jump to `target`.
    Jump(BlockId),
    /// Conditional branch on `cond` (`IrType::Bool`).
    Branch {
        /// Boolean condition temporary defined in this block.
        cond: TempId,
        /// Target block when `cond` is true.
        then_block: BlockId,
        /// Target block when `cond` is false.
        else_block: BlockId,
    },
    /// Return `value` from the enclosing function.
    Return(TempId),
}

/// A basic block: a straight-line sequence of instructions ending in a single [`Terminator`].
#[derive(Clone, Debug, PartialEq)]
pub struct BasicBlock {
    /// Block identifier (`bb0`, `bb1`, ...).
    pub id: BlockId,
    /// Straight-line instructions executed sequentially.
    pub instructions: Vec<Inst>,
    /// Control-flow exit of this basic block.
    pub terminator: Terminator,
    /// Originating span for the terminator.
    pub terminator_span: Span,
}

/// An IR function with explicit locals, typed temporaries, and a basic-block CFG.
#[derive(Clone, Debug, PartialEq)]
pub struct IrFunction {
    /// Function identifier.
    pub id: FuncId,
    /// Function name (`__pyzen_main` for top-level module code).
    pub name: String,
    /// Parameter `(LocalId, IrType)` slots initialized on entry.
    pub params: Vec<(LocalId, IrType)>,
    /// All local slots owned by this function (including parameters).
    pub locals: Vec<LocalSlot>,
    /// Static types of every temporary `%0 .. %n-1` in this function.
    pub temps: Vec<IrType>,
    /// Return type (`IrType::Unit` for `-> None`).
    pub return_type: IrType,
    /// Basic blocks indexed by `BlockId(0..blocks.len())`.
    pub blocks: Vec<BasicBlock>,
    /// Entry basic block (`BlockId(0)`).
    pub entry: BlockId,
    /// Span of the function definition (or module span for `__pyzen_main`).
    pub span: Span,
}

/// Complete IR module for a single Pyzen compilation unit.
#[derive(Clone, Debug, PartialEq)]
pub struct IrModule {
    /// Module-level variable slots (`@g0 .. @gn-1`).
    pub globals: Vec<GlobalSlot>,
    /// All IR functions, including the module entry function `entry_func`.
    pub functions: Vec<IrFunction>,
    /// Identifier of the synthetic top-level entry function (`__pyzen_main`).
    pub entry_func: FuncId,
}
