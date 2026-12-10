//! Semantic types, function signatures, and builtin definitions for Pyzen 0.1.

use std::collections::BTreeMap;
use std::fmt;

use pyzen_source::Span;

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
            Self::Int | Self::Float | Self::Bool | Self::Str | Self::None | Self::Range => false,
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

/// Builtin functions recognized in the default module/function environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Builtin {
    /// `print(x)`
    Print,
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
}

impl Builtin {
    /// Looks up a builtin by identifier name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "print" => Some(Self::Print),
            "len" => Some(Self::Len),
            "range" => Some(Self::Range),
            "int" => Some(Self::Int),
            "float" => Some(Self::Float),
            "str" => Some(Self::Str),
            "input" => Some(Self::Input),
            "bool" => Some(Self::Bool),
            _ => None,
        }
    }
}

/// Semantic summary produced after type-checking a program.
///
/// Serves as the typed symbol table contract for future IR lowering (Phase 6).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticModel {
    /// Module-level variables indexed by name.
    pub module_vars: BTreeMap<String, VarSymbol>,
    /// Top-level user function signatures indexed by name.
    pub functions: BTreeMap<String, FuncSig>,
    /// Local symbol tables for each top-level function indexed by function name.
    pub function_locals: BTreeMap<String, BTreeMap<String, VarSymbol>>,
}
