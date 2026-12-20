//! Abstract syntax tree (AST) definitions for Pyzen 0.1.
//!
//! Every node carries its byte [`Span`] in the originating
//! [`pyzen_source::SourceFile`]. Error sentinel nodes ([`TypeExprKind::Error`]
//! and [`ExprKind::Error`]) allow later phases to analyze partially invalid
//! programs without cascading redundant diagnostics.

#![forbid(unsafe_code)]

use pyzen_source::Span;

/// An identifier paired with its source [`Span`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ident {
    /// Identifier text.
    pub name: String,
    /// Source byte range.
    pub span: Span,
}

impl Ident {
    /// Creates a new identifier node.
    #[must_use]
    pub fn new(name: impl Into<String>, span: Span) -> Self {
        Self {
            name: name.into(),
            span,
        }
    }
}

/// Top-level Pyzen program (a single `.pyzen` file in 0.1).
#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    /// Sequence of top-level statements and function definitions.
    pub statements: Vec<Stmt>,
    /// Span covering the whole program.
    pub span: Span,
}

/// An indented suite of statements.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Statements inside the block (at least one in valid programs).
    pub statements: Vec<Stmt>,
    /// Span from the first statement to the end of the block.
    pub span: Span,
}

/// Syntactic type annotation (`int`, `None`, `list[T]`, `tuple[T1, T2]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeExpr {
    /// Structural kind of type annotation.
    pub kind: TypeExprKind,
    /// Source byte range.
    pub span: Span,
}

impl TypeExpr {
    /// Creates a new syntactic type annotation.
    #[must_use]
    pub const fn new(kind: TypeExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Variants of syntactic type annotations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeExprKind {
    /// `None` unit type.
    None,
    /// Simple named type such as `int`, `float`, `bool`, `str`, `range`, or local class name.
    Named(Ident),
    /// Module-qualified user type such as `modelos.Usuario` or `pkg.modelos.Usuario` (`len >= 2`).
    Qualified(Vec<Ident>),
    /// `list[T]` homogeneous list type.
    List(Box<TypeExpr>),
    /// `tuple[T1, ..., Tn]` tuple type (empty `Vec` for `tuple[]`).
    Tuple(Vec<TypeExpr>),
    /// Placeholder produced after a syntax error in a type annotation.
    Error,
}

/// Typed function parameter (`name: type`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    /// Parameter name.
    pub name: Ident,
    /// Declared parameter type.
    pub ty: TypeExpr,
    /// Full parameter span.
    pub span: Span,
}

/// Typed instance field declaration inside a `class` body (`nombre: str`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDecl {
    /// Field name.
    pub name: Ident,
    /// Declared field type.
    pub ty: TypeExpr,
    /// Full field declaration span.
    pub span: Span,
}

/// Method definition inside a `class` body (`def m(self, ...) -> Ret: ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct MethodDef {
    /// Method identifier (`__init__`, `obtener_edad`, ...).
    pub name: Ident,
    /// Whether the first parameter was `self`.
    pub has_self: bool,
    /// Span of the `self` parameter when present.
    pub self_span: Option<Span>,
    /// Optional explicit type annotation on `self` (`self: Usuario`).
    pub self_ty: Option<TypeExpr>,
    /// Typed parameters following `self`.
    pub params: Vec<Param>,
    /// Mandatory return type annotation (`-> None` for `__init__`).
    pub return_type: TypeExpr,
    /// Method body block.
    pub body: Block,
    /// Full method definition span.
    pub span: Span,
}

/// A single symbol imported in `from mod import name [as alias]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportItem {
    /// Original exported symbol name in the target module.
    pub name: Ident,
    /// Optional local alias (`as alias`).
    pub alias: Option<Ident>,
    /// Span covering `name` or `name as alias`.
    pub span: Span,
}

/// Conditional branch (`if cond: block` or `elif cond: block`).
#[derive(Clone, Debug, PartialEq)]
pub struct IfBranch {
    /// Boolean branch condition.
    pub condition: Expr,
    /// Branch body.
    pub body: Block,
    /// Span covering this branch.
    pub span: Span,
}

/// Target of an assignment statement.
#[derive(Clone, Debug, PartialEq)]
pub enum AssignTarget {
    /// Simple variable binding (`x = expr`).
    Name(Ident),
    /// Indexed element mutation (`xs[i] = expr`).
    Index {
        /// Collection expression being indexed.
        object: Box<Expr>,
        /// Index expression.
        index: Box<Expr>,
        /// Span covering `object[index]`.
        span: Span,
    },
    /// Instance field mutation (`self.edad = expr` or `u.edad = expr`).
    Attr {
        /// Receiver object expression.
        object: Box<Expr>,
        /// Field identifier.
        attr: Ident,
        /// Span covering `object.attr`.
        span: Span,
    },
}

/// A statement node paired with its [`Span`].
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    /// Statement payload.
    pub kind: StmtKind,
    /// Source byte range.
    pub span: Span,
}

impl Stmt {
    /// Creates a new statement node.
    #[must_use]
    pub const fn new(kind: StmtKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Statement variants in Pyzen 0.1.
#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// Variable declaration with explicit type (`x: T` or `x: T = expr`).
    VarDecl {
        /// Declared variable name.
        name: Ident,
        /// Explicit type annotation.
        ty: TypeExpr,
        /// Optional initializer expression.
        value: Option<Expr>,
    },
    /// Assignment to an untyped/existing variable or list element (`x = expr`, `xs[i] = expr`).
    Assign {
        /// Assignment LHS target.
        target: AssignTarget,
        /// Assigned value expression.
        value: Expr,
    },
    /// Expression statement (restricted by grammar to function calls).
    Expr(Expr),
    /// `return` or `return expr`.
    Return(Option<Expr>),
    /// `pass`.
    Pass,
    /// `break`.
    Break,
    /// `continue`.
    Continue,
    /// `if ...: ... { elif ...: ... } [ else: ... ]`.
    If {
        /// `if` followed by zero or more `elif` branches.
        branches: Vec<IfBranch>,
        /// Optional `else` block.
        else_body: Option<Block>,
    },
    /// `while cond: body`.
    While {
        /// Loop continuation condition.
        condition: Expr,
        /// Loop body.
        body: Block,
    },
    /// `for target in iter: body`.
    For {
        /// Loop induction variable.
        target: Ident,
        /// Iterable expression.
        iter: Expr,
        /// Loop body.
        body: Block,
    },
    /// Top-level function definition `def name(params) -> return_type: body`.
    FuncDef {
        /// Function name.
        name: Ident,
        /// Typed parameter list.
        params: Vec<Param>,
        /// Mandatory return type annotation.
        return_type: TypeExpr,
        /// Function body block.
        body: Block,
    },
    /// Top-level module import `import a.b [as alias]`.
    Import {
        /// Non-empty dotted module path segments (`a`, `b`).
        module: Vec<Ident>,
        /// Optional local alias (`as alias`).
        alias: Option<Ident>,
    },
    /// Top-level selective import `from a.b import x [as y], z`.
    FromImport {
        /// Non-empty dotted module path segments (`a`, `b`).
        module: Vec<Ident>,
        /// Imported symbols and optional aliases.
        items: Vec<ImportItem>,
    },
    /// Top-level class definition `class Name: ...` (Phase 13).
    ClassDef {
        /// Class identifier.
        name: Ident,
        /// Declared instance fields in declaration order.
        fields: Vec<FieldDecl>,
        /// Declared instance methods (including `__init__`).
        methods: Vec<MethodDef>,
    },
}

/// Unary operators in Pyzen 0.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// Unary `+`
    Pos,
    /// Unary `-`
    Neg,
    /// Logical `not`
    Not,
}

impl UnaryOp {
    /// Returns the source symbol/keyword of the operator.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pos => "+",
            Self::Neg => "-",
            Self::Not => "not",
        }
    }
}

/// Binary arithmetic and string operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `//`
    FloorDiv,
    /// `%`
    Mod,
}

impl BinaryOp {
    /// Returns the source symbol of the operator.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::FloorDiv => "//",
            Self::Mod => "%",
        }
    }
}

/// Short-circuiting boolean operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BoolOp {
    /// `and`
    And,
    /// `or`
    Or,
}

impl BoolOp {
    /// Returns the source keyword of the boolean operator.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::And => "and",
            Self::Or => "or",
        }
    }
}

/// Non-chainable comparison operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CmpOp {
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

impl CmpOp {
    /// Returns the source symbol of the comparison operator.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eq => "==",
            Self::NotEq => "!=",
            Self::Lt => "<",
            Self::LtEq => "<=",
            Self::Gt => ">",
            Self::GtEq => ">=",
        }
    }
}

/// An expression node paired with its [`Span`].
#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    /// Expression payload.
    pub kind: ExprKind,
    /// Source byte range.
    pub span: Span,
}

impl Expr {
    /// Creates a new expression node.
    #[must_use]
    pub const fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Expression variants in Pyzen 0.1.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    /// 64-bit integer literal.
    Int(i64),
    /// 64-bit floating-point literal.
    Float(f64),
    /// Boolean literal (`True` or `False`).
    Bool(bool),
    /// UTF-8 string literal.
    Str(String),
    /// `None` literal.
    None,
    /// Variable reference.
    Name(Ident),
    /// Parenthesized expression `(expr)`.
    Paren(Box<Expr>),
    /// Unary operation (`+x`, `-x`, `not x`).
    Unary {
        /// Unary operator.
        op: UnaryOp,
        /// Operand expression.
        operand: Box<Expr>,
    },
    /// Binary arithmetic/concatenation operation.
    Binary {
        /// Left operand.
        left: Box<Expr>,
        /// Binary operator.
        op: BinaryOp,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Short-circuiting boolean operation (`and`, `or`).
    BoolOp {
        /// Left operand.
        left: Box<Expr>,
        /// Boolean operator.
        op: BoolOp,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Binary comparison (`a == b`, `a < b`, ...).
    Compare {
        /// Left operand.
        left: Box<Expr>,
        /// Comparison operator.
        op: CmpOp,
        /// Right operand.
        right: Box<Expr>,
    },
    /// Function or builtin call `callee(arg1, arg2, ...)`.
    Call {
        /// Function identifier.
        callee: Ident,
        /// Positional arguments.
        args: Vec<Expr>,
    },
    /// Attribute / qualified module member read `object.attr`.
    Attr {
        /// Receiver or module expression.
        object: Box<Expr>,
        /// Member identifier.
        attr: Ident,
    },
    /// Method or qualified module function call `object.method(arg1, arg2, ...)`.
    MethodCall {
        /// Receiver or module expression.
        object: Box<Expr>,
        /// Method or function identifier.
        method: Ident,
        /// Positional arguments.
        args: Vec<Expr>,
    },
    /// Subscript indexing `object[index]`.
    Index {
        /// Indexed collection expression.
        object: Box<Expr>,
        /// Index expression.
        index: Box<Expr>,
    },
    /// List literal `[e1, e2, ...]`.
    List(Vec<Expr>),
    /// Tuple literal `()`, `(e1,)`, `(e1, e2, ...)`.
    Tuple(Vec<Expr>),
    /// Placeholder produced after a syntax error in an expression.
    Error,
}

#[cfg(test)]
mod tests {
    use pyzen_source::Span;

    use super::{BinaryOp, BoolOp, CmpOp, Expr, ExprKind, Ident, UnaryOp};

    #[test]
    fn constructs_ast_nodes_and_operator_spellings() {
        let id = Ident::new("x", Span::new(0, 1));
        assert_eq!(id.name, "x");
        let expr = Expr::new(ExprKind::Name(id), Span::new(0, 1));
        assert_eq!(expr.span, Span::new(0, 1));
        assert_eq!(UnaryOp::Not.as_str(), "not");
        assert_eq!(BinaryOp::FloorDiv.as_str(), "//");
        assert_eq!(BoolOp::And.as_str(), "and");
        assert_eq!(CmpOp::NotEq.as_str(), "!=");
    }
}
