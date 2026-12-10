//! Lexical analyzer for Pyzen 0.1.
//!
//! Converts a [`pyzen_source::SourceFile`] into a flat stream of [`Token`]s
//! with explicit [`TokenKind::Newline`], [`TokenKind::Indent`],
//! [`TokenKind::Dedent`] and [`TokenKind::Eof`] markers, plus structured
//! [`pyzen_diagnostics::Diagnostic`]s on lexical errors.
//!
//! # Example
//!
//! ```
//! use pyzen_lexer::{Keyword, TokenKind, lex};
//! use pyzen_source::SourceFile;
//!
//! let source = SourceFile::new("main.pyzen", "if True:\n    pass\n");
//! let output = lex(&source);
//! assert!(!output.has_errors());
//! assert!(output.tokens.iter().any(|t| t.kind == TokenKind::Indent));
//! assert!(output.tokens.iter().any(|t| t.kind == TokenKind::Keyword(Keyword::Pass)));
//! assert!(output.tokens.iter().any(|t| t.kind == TokenKind::Dedent));
//! ```

#![forbid(unsafe_code)]

mod scanner;
mod token;

use pyzen_source::SourceFile;

pub use scanner::LexOutput;
pub use token::{Keyword, ReservedKeyword, Token, TokenKind, classify_ident};

/// Tokenizes `source` according to the Pyzen 0.1 lexical specification.
#[must_use]
pub fn lex(source: &SourceFile) -> LexOutput {
    scanner::Scanner::new(source).scan_all()
}

#[cfg(test)]
mod tests {
    use pyzen_diagnostics::codes;
    use pyzen_source::SourceFile;

    use super::{Keyword, ReservedKeyword, TokenKind, lex};

    fn kinds(text: &str) -> Vec<TokenKind> {
        let file = SourceFile::new("test.pyzen", text);
        let out = lex(&file);
        assert!(
            out.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            out.diagnostics
        );
        out.tokens.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn skips_utf8_bom_and_preserves_byte_spans() {
        let file = SourceFile::new("bom.pyzen", "\u{FEFF}x = 1\n");
        let out = lex(&file);
        assert!(!out.has_errors());
        assert_eq!(out.tokens[0].kind, TokenKind::Name("x".to_owned()));
        assert_eq!(out.tokens[0].span.start(), 3);
        assert_eq!(out.tokens[0].span.end(), 4);
    }

    #[test]
    fn tokenizes_keywords_and_identifiers() {
        assert_eq!(
            kinds("def f_1() -> None:\n    return\n"),
            vec![
                TokenKind::Keyword(Keyword::Def),
                TokenKind::Name("f_1".to_owned()),
                TokenKind::LParen,
                TokenKind::RParen,
                TokenKind::Arrow,
                TokenKind::Keyword(Keyword::None),
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Keyword(Keyword::Return),
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn recognizes_reserved_python_keywords_without_lexer_error() {
        assert_eq!(
            kinds("import math\nclass A:\n    pass\n"),
            vec![
                TokenKind::Reserved(ReservedKeyword::Import),
                TokenKind::Name("math".to_owned()),
                TokenKind::Newline,
                TokenKind::Reserved(ReservedKeyword::Class),
                TokenKind::Name("A".to_owned()),
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Keyword(Keyword::Pass),
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn tokenizes_integers_in_all_bases_and_separators() {
        assert_eq!(
            kinds("0 1_000_000 0xFF 0o755 0b1010\n"),
            vec![
                TokenKind::Int(0),
                TokenKind::Int(1_000_000),
                TokenKind::Int(255),
                TokenKind::Int(0o755),
                TokenKind::Int(10),
                TokenKind::Newline,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn rejects_invalid_and_out_of_range_numbers() {
        for bad in [
            "0b102",
            "0o89",
            "0xGG",
            "012",
            "1__0",
            "1_",
            "999999999999999999999999999999",
            "9223372036854775808",
            "1.5e",
            "1e999",
            "123abc",
        ] {
            let file = SourceFile::new("bad.pyzen", bad);
            let out = lex(&file);
            assert!(
                out.diagnostics
                    .iter()
                    .any(|d| d.code() == codes::E0005_INVALID_NUMBER),
                "expected E0005 for `{bad}`, got {:?}",
                out.diagnostics
            );
        }
    }

    #[test]
    fn tokenizes_floats_in_all_documented_forms() {
        assert_eq!(
            kinds("1.0 0.5 .5 1. 1e3 1.5e-3 2E+10\n"),
            vec![
                TokenKind::Float(1.0),
                TokenKind::Float(0.5),
                TokenKind::Float(0.5),
                TokenKind::Float(1.0),
                TokenKind::Float(1000.0),
                TokenKind::Float(0.0015),
                TokenKind::Float(2e10),
                TokenKind::Newline,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn tokenizes_strings_and_escapes() {
        assert_eq!(
            kinds("\"Hola\\nPyzen\\t\\\"ok\\\"\\0\" 'a\\'b\\\\c\\r'\n"),
            vec![
                TokenKind::String("Hola\nPyzen\t\"ok\"\0".to_owned()),
                TokenKind::String("a'b\\c\r".to_owned()),
                TokenKind::Newline,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn reports_unterminated_strings_and_invalid_escapes() {
        let unclosed = SourceFile::new("s.pyzen", "print(\"hola)\n");
        let out = lex(&unclosed);
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0003_UNTERMINATED_STRING)
        );

        let bad_esc = SourceFile::new("s.pyzen", "print(\"\\q\")\n");
        let out2 = lex(&bad_esc);
        assert!(
            out2.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0004_INVALID_ESCAPE)
        );
    }

    #[test]
    fn handles_nested_indentation_blank_lines_and_multiple_dedents() {
        let src = concat!(
            "def f(x: int) -> int:\n",
            "    # comentario\n",
            "\n",
            "    if x > 0:\n",
            "        if x > 10:\n",
            "            return 10\n",
            "    return 0\n",
        );
        assert_eq!(
            kinds(src),
            vec![
                TokenKind::Keyword(Keyword::Def),
                TokenKind::Name("f".to_owned()),
                TokenKind::LParen,
                TokenKind::Name("x".to_owned()),
                TokenKind::Colon,
                TokenKind::Name("int".to_owned()),
                TokenKind::RParen,
                TokenKind::Arrow,
                TokenKind::Name("int".to_owned()),
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Keyword(Keyword::If),
                TokenKind::Name("x".to_owned()),
                TokenKind::Gt,
                TokenKind::Int(0),
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Keyword(Keyword::If),
                TokenKind::Name("x".to_owned()),
                TokenKind::Gt,
                TokenKind::Int(10),
                TokenKind::Colon,
                TokenKind::Newline,
                TokenKind::Indent,
                TokenKind::Keyword(Keyword::Return),
                TokenKind::Int(10),
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Dedent,
                TokenKind::Keyword(Keyword::Return),
                TokenKind::Int(0),
                TokenKind::Newline,
                TokenKind::Dedent,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn ignores_newlines_and_indentation_inside_brackets_and_parens() {
        let src = "xs = [\n    1,\n        2,\n]\ny = (\n  3\n)\n";
        assert_eq!(
            kinds(src),
            vec![
                TokenKind::Name("xs".to_owned()),
                TokenKind::Eq,
                TokenKind::LBracket,
                TokenKind::Int(1),
                TokenKind::Comma,
                TokenKind::Int(2),
                TokenKind::Comma,
                TokenKind::RBracket,
                TokenKind::Newline,
                TokenKind::Name("y".to_owned()),
                TokenKind::Eq,
                TokenKind::LParen,
                TokenKind::Int(3),
                TokenKind::RParen,
                TokenKind::Newline,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn reports_mixed_indentation_and_misaligned_dedent() {
        let mixed = SourceFile::new("mixed.pyzen", "if True:\n    pass\n\t pass\n");
        let out = lex(&mixed);
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0006_MIXED_INDENTATION)
        );

        let misaligned = SourceFile::new("bad.pyzen", "if True:\n    pass\n  pass\n");
        let out2 = lex(&misaligned);
        assert!(
            out2.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0002_INVALID_INDENTATION)
        );
    }

    #[test]
    fn reports_lone_carriage_return_and_invalid_characters() {
        let cr = SourceFile::new("cr.pyzen", "x = 1\ry = 2\n");
        let out = lex(&cr);
        assert!(
            out.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0007_INVALID_LINE_ENDING)
        );

        let euro = SourceFile::new("euro.pyzen", "x = 1 € 2\n");
        let out2 = lex(&euro);
        assert!(
            out2.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0001_INVALID_CHARACTER)
        );

        let bang = SourceFile::new("bang.pyzen", "x = !True\n");
        let out3 = lex(&bang);
        assert!(
            out3.diagnostics
                .iter()
                .any(|d| d.code() == codes::E0008_INVALID_TOKEN)
        );
    }
}
