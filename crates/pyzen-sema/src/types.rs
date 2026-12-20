//! Semantic types, function signatures, and builtin definitions for Pyzen 0.1.

use std::collections::BTreeMap;
use std::fmt;

use pyzen_source::Span;

/// Canonical identity of a user-defined `class` across modules (Phase 13).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClassId {
    /// Logical dotted module path where the class is defined (`""` for the entry module).
    pub module: String,
    /// Unqualified class identifier (`"Usuario"`).
    pub name: String,
}

impl ClassId {
    /// Canonical IR class identifier (`"Usuario"` for entry module, `"modelos::Usuario"` for imported).
    #[must_use]
    pub fn canonical_ir_name(&self) -> String {
        if self.module.is_empty() {
            self.name.clone()
        } else {
            format!("{}::{}", self.module, self.name)
        }
    }

    /// Canonical IR function name for `method` on this class (`"Usuario.obtener_edad"` or `"modelos::Usuario.obtener_edad"`).
    #[must_use]
    pub fn canonical_method_ir_name(&self, method: &str) -> String {
        format!("{}.{method}", self.canonical_ir_name())
    }
}

/// Static type representation in Pyzen 0.1.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    /// 64-bit signed integer (`int`).
    Int,
    /// 64-bit IEEE-754 floating-point number (`float`).
    Float,
    /// Boolean (`bool`).
    Bool,
    /// Immutable UTF-8 string (`str`).
    Str,
    /// Unit type (`None`).
    None,
    /// Homogeneous fixed-length list with mutable elements (`list[T]`).
    List(Box<Type>),
    /// Heterogeneous immutable tuple (`tuple[T1, ..., Tn]`).
    Tuple(Vec<Type>),
    /// Arithmetic integer sequence (`range`).
    Range,
    /// Instance of a user-defined `class` (Phase 13).
    Class(ClassId),
    /// Internal recovery sentinel after a type/syntax error; never valid in codegen.
    Error,
}

impl Type {
    /// Returns `true` if this is the error recovery sentinel [`Type::Error`].
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self, Self::Error)
    }

    /// Returns `true` if `self` contains [`Type::Error`] at any nesting level.
    #[must_use]
    pub fn contains_error(&self) -> bool {
        match self {
            Self::Error => true,
            Self::List(inner) => inner.contains_error(),
            Self::Tuple(items) => items.iter().any(Self::contains_error),
            Self::Int
            | Self::Float
            | Self::Bool
            | Self::Str
            | Self::None
            | Self::Range
            | Self::Class(_) => false,
        }
    }

    /// Canonical user-facing spelling of the type.
    #[must_use]
    pub fn display_name(&self) -> String {
        match self {
            Self::Int => "int".to_owned(),
            Self::Float => "float".to_owned(),
            Self::Bool => "bool".to_owned(),
            Self::Str => "str".to_owned(),
            Self::None => "None".to_owned(),
            Self::List(elem) => format!("list[{}]", elem.display_name()),
            Self::Tuple(elems) => {
                let inner = elems
                    .iter()
                    .map(Self::display_name)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("tuple[{inner}]")
            }
            Self::Range => "range".to_owned(),
            Self::Class(id) => {
                if id.module.is_empty() {
                    id.name.clone()
                } else {
                    format!("{}.{}", id.module, id.name)
                }
            }
            Self::Error => "<error>".to_owned(),
        }
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_name())
    }
}

/// Resolved signature of a top-level user function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuncSig {
    /// Function identifier.
    pub name: String,
    /// Parameter `(name, type)` pairs in positional order.
    pub params: Vec<(String, Type)>,
    /// Return type.
    pub return_type: Type,
    /// Span of the function name in its `def` header.
    pub name_span: Span,
}

/// Symbol metadata for a module or local variable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VarSymbol {
    /// Resolved or inferred static type of the variable.
    pub ty: Type,
    /// Span of the initial declaration or binding site.
    pub decl_span: Span,
}

/// Builtin and Phase 11 standard-library functions recognized in the default environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Builtin {
    /// `print(x)`
    Print,
    /// `eprint(x)`
    Eprint,
    /// `len(x)`
    Len,
    /// `range(stop)` / `range(start, stop)` / `range(start, stop, step)`
    Range,
    /// `int(x)`
    Int,
    /// `float(x)`
    Float,
    /// `str(x)`
    Str,
    /// `input()`
    Input,
    /// `bool(...)` (recognized so calls report `E0307` unsupported conversion)
    Bool,
    /// `parse_int(s: str) -> int`
    ParseInt,
    /// `parse_float(s: str) -> float`
    ParseFloat,
    /// `ord(c: str) -> int`
    Ord,
    /// `chr(code: int) -> str`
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
    /// `str_slice(s: str, start: int, end: int) -> str`
    StrSlice,
    /// `str_split(s: str, sep: str) -> list[str]`
    StrSplit,
    /// `str_join(parts: list[str], sep: str) -> str`
    StrJoin,
    /// `list_push(xs: list[T], value: T) -> None`
    ListPush,
    /// `list_pop(xs: list[T]) -> T`
    ListPop,
    /// `list_concat(a: list[T], b: list[T]) -> list[T]`
    ListConcat,
    /// `list_slice(xs: list[T], start: int, end: int) -> list[T]`
    ListSlice,
    /// `tuple_to_list(t: tuple[T, ...]) -> list[T]`
    TupleToList,
    /// `abs(x: int | float) -> int | float`
    Abs,
    /// `min(a: T, b: T) -> T` (`T` in `{int, float}`)
    Min,
    /// `max(a: T, b: T) -> T` (`T` in `{int, float}`)
    Max,
    /// `sum(xs: list[int] | list[float]) -> int | float`
    Sum,
    /// `pow_int(base: int, exp: int) -> int`
    PowInt,
    /// `pow_float(base: float, exp: float) -> float`
    PowFloat,
    /// `sqrt(x: float) -> float`
    Sqrt,
    /// `floor(x: float) -> int`
    Floor,
    /// `ceil(x: float) -> int`
    Ceil,
    /// `round(x: float) -> int`
    Round,
    /// `clamp_int(val: int, lo: int, hi: int) -> int`
    ClampInt,
    /// `clamp_float(val: float, lo: float, hi: float) -> float`
    ClampFloat,
    /// `assert_true(cond: bool, msg: str) -> None`
    AssertTrue,
    /// `panic(msg: str) -> None`
    Panic,
    /// `read_file(path: str) -> str`
    ReadFile,
    /// `write_file(path: str, content: str) -> None`
    WriteFile,
    /// `append_file(path: str, content: str) -> None`
    AppendFile,
    /// `file_exists(path: str) -> bool`
    FileExists,
}

impl Builtin {
    /// Looks up a builtin or standard-library function by identifier name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "print" => Some(Self::Print),
            "eprint" => Some(Self::Eprint),
            "len" => Some(Self::Len),
            "range" => Some(Self::Range),
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "str" => Some(Self::Str),
            "input" => Some(Self::Input),
            "bool" => Some(Self::Bool),
            "parse_int" => Some(Self::ParseInt),
            "parse_float" => Some(Self::ParseFloat),
            "ord" => Some(Self::Ord),
            "chr" => Some(Self::Chr),
            "str_trim" => Some(Self::StrTrim),
            "str_upper" => Some(Self::StrUpper),
            "str_lower" => Some(Self::StrLower),
            "str_starts_with" => Some(Self::StrStartsWith),
            "str_ends_with" => Some(Self::StrEndsWith),
            "str_contains" => Some(Self::StrContains),
            "str_find" => Some(Self::StrFind),
            "str_replace" => Some(Self::StrReplace),
            "str_slice" => Some(Self::StrSlice),
            "str_split" => Some(Self::StrSplit),
            "str_join" => Some(Self::StrJoin),
            "list_push" => Some(Self::ListPush),
            "list_pop" => Some(Self::ListPop),
            "list_concat" => Some(Self::ListConcat),
            "list_slice" => Some(Self::ListSlice),
            "tuple_to_list" => Some(Self::TupleToList),
            "abs" => Some(Self::Abs),
            "min" => Some(Self::Min),
            "max" => Some(Self::Max),
            "sum" => Some(Self::Sum),
            "pow_int" => Some(Self::PowInt),
            "pow_float" => Some(Self::PowFloat),
            "sqrt" => Some(Self::Sqrt),
            "floor" => Some(Self::Floor),
            "ceil" => Some(Self::Ceil),
            "round" => Some(Self::Round),
            "clamp_int" => Some(Self::ClampInt),
            "clamp_float" => Some(Self::ClampFloat),
            "assert_true" => Some(Self::AssertTrue),
            "panic" => Some(Self::Panic),
            "read_file" => Some(Self::ReadFile),
            "write_file" => Some(Self::WriteFile),
            "append_file" => Some(Self::AppendFile),
            "file_exists" => Some(Self::FileExists),
            _ => None,
        }
    }

    /// Canonical user-facing spelling of this builtin function.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Print => "print",
            Self::Eprint => "eprint",
            Self::Len => "len",
            Self::Range => "range",
            Self::Int => "int",
            Self::Float => "float",
            Self::Str => "str",
            Self::Input => "input",
            Self::Bool => "bool",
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
            Self::Abs => "abs",
            Self::Min => "min",
            Self::Max => "max",
            Self::Sum => "sum",
            Self::PowInt => "pow_int",
            Self::PowFloat => "pow_float",
            Self::Sqrt => "sqrt",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
            Self::ClampInt => "clamp_int",
            Self::ClampFloat => "clamp_float",
            Self::AssertTrue => "assert_true",
            Self::Panic => "panic",
            Self::ReadFile => "read_file",
            Self::WriteFile => "write_file",
            Self::AppendFile => "append_file",
            Self::FileExists => "file_exists",
        }
    }
}

/// Cross-module symbol reference resolved during semantic analysis.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QualifiedSymbol {
    /// Logical dotted module identifier (empty `""` for the entry module itself).
    pub module: String,
    /// Original symbol name defined in `module`.
    pub name: String,
}

impl QualifiedSymbol {
    /// Canonical IR symbol name (`"mod.sub::sym"` for imported modules, `"sym"` for entry).
    #[must_use]
    pub fn canonical_ir_name(&self) -> String {
        if self.module.is_empty() {
            self.name.clone()
        } else {
            format!("{}::{}", self.module, self.name)
        }
    }
}

/// Metadata for a single declared field on a user-defined `class`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassFieldInfo {
    /// Field identifier.
    pub name: String,
    /// Resolved static type of the field.
    pub ty: Type,
    /// Zero-based slot index inside the object arena allocation.
    pub index: usize,
    /// Declaration span.
    pub span: Span,
}

/// Complete resolved schema of a user-defined `class` (Phase 13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassInfo {
    /// Canonical class identity.
    pub id: ClassId,
    /// Declared instance fields in slot order (`0..fields.len()`).
    pub fields: Vec<ClassFieldInfo>,
    /// Fast lookup from field name to slot index.
    pub field_indices: BTreeMap<String, usize>,
    /// Whether the class defines an explicit `__init__` constructor.
    pub has_init: bool,
    /// Positional `(name, type)` parameters expected by `Class(...)` (excluding `self`).
    pub init_params: Vec<(String, Type)>,
    /// Instance method signatures indexed by method name (parameters exclude `self`).
    pub methods: BTreeMap<String, FuncSig>,
    /// Span of the class identifier in `class Name:`.
    pub name_span: Span,
}

/// Resolved object construction call (`Usuario(...)` or `modelos.Usuario(...)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedConstruction {
    /// Target class being instantiated.
    pub class_id: ClassId,
    /// Field types in slot order (`0..n`).
    pub field_types: Vec<Type>,
    /// Whether `<class>.__init__` must be invoked after arena allocation.
    pub has_init: bool,
}

/// Resolved instance method call (`u.obtener_edad(...)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedMethodCall {
    /// Receiver's static class identity.
    pub class_id: ClassId,
    /// Target method name on `class_id`.
    pub method_name: String,
}

/// Resolved instance field read or write (`self.edad`, `u.edad = 31`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedFieldAccess {
    /// Receiver's static class identity.
    pub class_id: ClassId,
    /// Zero-based field slot index.
    pub field_index: usize,
    /// Static type of the accessed field.
    pub field_ty: Type,
}

/// Semantic summary produced after type-checking a program.
///
/// Serves as the typed symbol table contract for IR lowering.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticModel {
    /// Module-level variables indexed by name.
    pub module_vars: BTreeMap<String, VarSymbol>,
    /// Top-level user function signatures indexed by name.
    pub functions: BTreeMap<String, FuncSig>,
    /// Local symbol tables for each top-level function indexed by function name.
    pub function_locals: BTreeMap<String, BTreeMap<String, VarSymbol>>,
    /// User-defined classes declared in this module indexed by class name.
    pub classes: BTreeMap<String, ClassInfo>,
    /// Local symbol tables for each class method indexed by `"ClassName.method_name"`.
    pub method_locals: BTreeMap<String, BTreeMap<String, VarSymbol>>,
    /// Cross-module function calls indexed by call expression [`Span`].
    pub resolved_calls: BTreeMap<Span, QualifiedSymbol>,
    /// Cross-module global variable reads indexed by expression [`Span`].
    pub resolved_attrs: BTreeMap<Span, QualifiedSymbol>,
    /// Class instantiation calls (`Clase(...)` / `mod.Clase(...)`) indexed by call [`Span`].
    pub resolved_constructions: BTreeMap<Span, ResolvedConstruction>,
    /// Instance method calls (`obj.metodo(...)`) indexed by call [`Span`].
    pub resolved_method_calls: BTreeMap<Span, ResolvedMethodCall>,
    /// Instance field reads (`obj.campo`) indexed by expression [`Span`].
    pub resolved_field_gets: BTreeMap<Span, ResolvedFieldAccess>,
    /// Instance field writes (`obj.campo = valor`) indexed by target `obj.campo` [`Span`].
    pub resolved_field_sets: BTreeMap<Span, ResolvedFieldAccess>,
}
