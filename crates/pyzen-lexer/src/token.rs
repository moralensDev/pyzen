//! Lexical tokens and keywords for Pyzen 0.1.

use std::fmt;

use pyzen_source::Span;

/// A lexical token paired with its source byte [`Span`].
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// Classification and payload of the token.
    pub kind: TokenKind,
    /// Half-open byte range in the [`pyzen_source::SourceFile`].
    pub span: Span,
}

impl Token {
    /// Creates a new token with `kind` and `span`.
    #[must_use]
    pub const fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// Keywords active in Pyzen 0.1 grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keyword {
    /// `False`
    False,
    /// `None`
    None,
    /// `True`
    True,
    /// `and`
    And,
    /// `break`
    Break,
    /// `continue`
    Continue,
    /// `def`
    Def,
    /// `elif`
    Elif,
    /// `else`
    Else,
    /// `for`
    For,
    /// `if`
    If,
    /// `in`
    In,
    /// `not`
    Not,
    /// `or`
    Or,
    /// `pass`
    Pass,
    /// `return`
    Return,
    /// `while`
    While,
}

impl Keyword {
    /// Returns the source spelling of the keyword.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::False => "False",
            Self::None => "None",
            Self::True => "True",
            Self::And => "and",
            Self::Break => "break",
            Self::Continue => "continue",
            Self::Def => "def",
            Self::Elif => "elif",
            Self::Else => "else",
            Self::For => "for",
            Self::If => "if",
            Self::In => "in",
            Self::Not => "not",
            Self::Or => "or",
            Self::Pass => "pass",
            Self::Return => "return",
            Self::While => "while",
        }
    }
}

/// Python keywords reserved by Pyzen but unsupported in version 0.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReservedKeyword {
    /// `as`
    As,
    /// `assert`
    Assert,
    /// `async`
    Async,
    /// `await`
    Await,
    /// `case`
    Case,
    /// `class`
    Class,
    /// `del`
    Del,
    /// `except`
    Except,
    /// `finally`
    Finally,
    /// `from`
    From,
    /// `global`
    Global,
    /// `import`
    Import,
    /// `is`
    Is,
    /// `lambda`
    Lambda,
    /// `match`
    Match,
    /// `nonlocal`
    Nonlocal,
    /// `raise`
    Raise,
    /// `try`
    Try,
    /// `with`
    With,
    /// `yield`
    Yield,
}

impl ReservedKeyword {
    /// Returns the source spelling of the reserved keyword.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::As => "as",
            Self::Assert => "assert",
            Self::Async => "async",
            Self::Await => "await",
            Self::Case => "case",
            Self::Class => "class",
            Self::Del => "del",
            Self::Except => "except",
            Self::Finally => "finally",
            Self::From => "from",
            Self::Global => "global",
            Self::Import => "import",
            Self::Is => "is",
            Self::Lambda => "lambda",
            Self::Match => "match",
            Self::Nonlocal => "nonlocal",
            Self::Raise => "raise",
            Self::Try => "try",
            Self::With => "with",
            Self::Yield => "yield",
        }
    }
}

/// Classification of a lexical [`Token`].
#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// Identifier (`[A-Za-z_][A-Za-z0-9_]*`).
    Name(String),
    /// Active keyword in Pyzen 0.1.
    Keyword(Keyword),
    /// Reserved Python keyword not supported in Pyzen 0.1.
    Reserved(ReservedKeyword),

    /// 64-bit signed integer literal.
    Int(i64),
    /// 64-bit IEEE-754 floating-point literal.
    Float(f64),
    /// Unescaped UTF-8 string literal value.
    String(String),

    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `//`
    DoubleSlash,
    /// `%`
    Percent,

    /// `==`
    EqEq,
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

    /// `=`
    Eq,
    /// `:`
    Colon,
    /// `,`
    Comma,
    /// `->`
    Arrow,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBracket,
    /// `]`
    RBracket,

    /// `;` (recognized so the parser reports `E1001`).
    Semicolon,
    /// `.` (recognized so the parser reports unsupported attribute/slice syntax).
    Dot,
    /// Recognized Python operator or delimiter excluded in Pyzen 0.1 (e.g. `**`, `+=`, `{`).
    UnsupportedPunct(&'static str),

    /// Logical line termination.
    Newline,
    /// Increase in block indentation.
    Indent,
    /// Decrease in block indentation.
    Dedent,
    /// End of file.
    Eof,
}

impl TokenKind {
    /// Human-readable Spanish description of the token for diagnostics.
    #[must_use]
    pub fn description(&self) -> String {
        match self {
            Self::Name(name) => format!("identificador `{name}`"),
            Self::Keyword(kw) => format!("palabra clave `{}`", kw.as_str()),
            Self::Reserved(kw) => format!("palabra reservada `{}`", kw.as_str()),
            Self::Int(_) => "literal entero".to_owned(),
            Self::Float(_) => "literal flotante".to_owned(),
            Self::String(_) => "literal de cadena".to_owned(),
            Self::Plus => "`+`".to_owned(),
            Self::Minus => "`-`".to_owned(),
            Self::Star => "`*`".to_owned(),
            Self::Slash => "`/`".to_owned(),
            Self::DoubleSlash => "`//`".to_owned(),
            Self::Percent => "`%`".to_owned(),
            Self::EqEq => "`==`".to_owned(),
            Self::NotEq => "`!=`".to_owned(),
            Self::Lt => "`<`".to_owned(),
            Self::LtEq => "`<=`".to_owned(),
            Self::Gt => "`>`".to_owned(),
            Self::GtEq => "`>=`".to_owned(),
            Self::Eq => "`=`".to_owned(),
            Self::Colon => "`:`".to_owned(),
            Self::Comma => "`,`".to_owned(),
            Self::Arrow => "`->`".to_owned(),
            Self::LParen => "`(`".to_owned(),
            Self::RParen => "`)`".to_owned(),
            Self::LBracket => "`[`".to_owned(),
            Self::RBracket => "`]`".to_owned(),
            Self::Semicolon => "`;`".to_owned(),
            Self::Dot => "`.`".to_owned(),
            Self::UnsupportedPunct(op) => format!("`{op}`"),
            Self::Newline => "salto de línea".to_owned(),
            Self::Indent => "inicio de bloque indentado".to_owned(),
            Self::Dedent => "fin de bloque indentado".to_owned(),
            Self::Eof => "fin de archivo".to_owned(),
        }
    }
}

impl fmt::Display for TokenKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description())
    }
}

/// Classifies an ASCII identifier string into a [`Keyword`], [`ReservedKeyword`], or identifier.
#[must_use]
pub fn classify_ident(ident: &str) -> TokenKind {
    match ident {
        "False" => TokenKind::Keyword(Keyword::False),
        "None" => TokenKind::Keyword(Keyword::None),
        "True" => TokenKind::Keyword(Keyword::True),
        "and" => TokenKind::Keyword(Keyword::And),
        "break" => TokenKind::Keyword(Keyword::Break),
        "continue" => TokenKind::Keyword(Keyword::Continue),
        "def" => TokenKind::Keyword(Keyword::Def),
        "elif" => TokenKind::Keyword(Keyword::Elif),
        "else" => TokenKind::Keyword(Keyword::Else),
        "for" => TokenKind::Keyword(Keyword::For),
        "if" => TokenKind::Keyword(Keyword::If),
        "in" => TokenKind::Keyword(Keyword::In),
        "not" => TokenKind::Keyword(Keyword::Not),
        "or" => TokenKind::Keyword(Keyword::Or),
        "pass" => TokenKind::Keyword(Keyword::Pass),
        "return" => TokenKind::Keyword(Keyword::Return),
        "while" => TokenKind::Keyword(Keyword::While),

        "as" => TokenKind::Reserved(ReservedKeyword::As),
        "assert" => TokenKind::Reserved(ReservedKeyword::Assert),
        "async" => TokenKind::Reserved(ReservedKeyword::Async),
        "await" => TokenKind::Reserved(ReservedKeyword::Await),
        "case" => TokenKind::Reserved(ReservedKeyword::Case),
        "class" => TokenKind::Reserved(ReservedKeyword::Class),
        "del" => TokenKind::Reserved(ReservedKeyword::Del),
        "except" => TokenKind::Reserved(ReservedKeyword::Except),
        "finally" => TokenKind::Reserved(ReservedKeyword::Finally),
        "from" => TokenKind::Reserved(ReservedKeyword::From),
        "global" => TokenKind::Reserved(ReservedKeyword::Global),
        "import" => TokenKind::Reserved(ReservedKeyword::Import),
        "is" => TokenKind::Reserved(ReservedKeyword::Is),
        "lambda" => TokenKind::Reserved(ReservedKeyword::Lambda),
        "match" => TokenKind::Reserved(ReservedKeyword::Match),
        "nonlocal" => TokenKind::Reserved(ReservedKeyword::Nonlocal),
        "raise" => TokenKind::Reserved(ReservedKeyword::Raise),
        "try" => TokenKind::Reserved(ReservedKeyword::Try),
        "with" => TokenKind::Reserved(ReservedKeyword::With),
        "yield" => TokenKind::Reserved(ReservedKeyword::Yield),

        _ => TokenKind::Name(ident.to_owned()),
    }
}
