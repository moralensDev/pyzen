//! Core byte/character scanner and indentation state machine.

use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_source::{SourceFile, Span};

use crate::token::{Token, TokenKind, classify_ident};

/// Output produced by lexing a [`SourceFile`].
#[derive(Clone, Debug)]
pub struct LexOutput {
    /// Stream of tokens ending with [`TokenKind::Eof`].
    pub tokens: Vec<Token>,
    /// Lexical diagnostics collected while scanning.
    pub diagnostics: Vec<Diagnostic>,
}

impl LexOutput {
    /// Returns `true` if any error diagnostic was emitted during lexing.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

pub(crate) struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    cursor: usize,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
    indent_stack: Vec<usize>,
    bracket_depth: usize,
    at_line_start: bool,
    has_line_tokens: bool,
}

impl<'a> Scanner<'a> {
    pub(crate) fn new(source: &'a SourceFile) -> Self {
        let text = source.text();
        let bytes = text.as_bytes();
        // Skip optional UTF-8 BOM at offset 0 while preserving exact byte offsets.
        let cursor = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3
        } else {
            0
        };

        Self {
            text,
            bytes,
            cursor,
            tokens: Vec::new(),
            diagnostics: Vec::new(),
            indent_stack: vec![0],
            bracket_depth: 0,
            at_line_start: true,
            has_line_tokens: false,
        }
    }

    pub(crate) fn scan_all(mut self) -> LexOutput {
        while self.cursor < self.bytes.len() {
            if self.at_line_start {
                self.scan_line_indentation();
                continue;
            }

            self.scan_next_item();
        }

        let eof_offset = self.bytes.len();
        if self.has_line_tokens && self.bracket_depth == 0 {
            self.tokens
                .push(Token::new(TokenKind::Newline, Span::empty(eof_offset)));
        }

        while self.indent_stack.len() > 1 {
            self.indent_stack.pop();
            self.tokens
                .push(Token::new(TokenKind::Dedent, Span::empty(eof_offset)));
        }

        self.tokens
            .push(Token::new(TokenKind::Eof, Span::empty(eof_offset)));

        LexOutput {
            tokens: self.tokens,
            diagnostics: self.diagnostics,
        }
    }

    fn scan_line_indentation(&mut self) {
        let line_start = self.cursor;
        let mut saw_space = false;
        let mut saw_tab = false;
        let mut column = 0usize;

        while let Some(&byte) = self.bytes.get(self.cursor) {
            match byte {
                b' ' => {
                    saw_space = true;
                    column += 1;
                    self.cursor += 1;
                }
                b'\t' => {
                    saw_tab = true;
                    column += 8 - (column % 8);
                    self.cursor += 1;
                }
                _ => break,
            }
        }

        let indent_end = self.cursor;

        // Blank lines and comment-only lines never alter indentation.
        match self.bytes.get(self.cursor).copied() {
            None => {
                self.at_line_start = false;
                return;
            }
            Some(b'#') => {
                self.skip_comment();
                self.consume_line_ending_at_blank_line();
                return;
            }
            Some(b'\n' | b'\r') => {
                self.consume_line_ending_at_blank_line();
                return;
            }
            Some(_) => {}
        }

        self.at_line_start = false;
        self.has_line_tokens = false;

        let indent_span = Span::new(line_start, indent_end);
        let mixed = saw_space && saw_tab;
        if mixed {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0006_MIXED_INDENTATION,
                    "mezcla de tabuladores y espacios en la indentación",
                )
                .with_label(
                    indent_span,
                    "usa únicamente espacios o únicamente tabuladores",
                )
                .with_help("sustituye los tabuladores por 4 espacios"),
            );
        }

        let current_indent = self.indent_stack.last().copied().unwrap_or(0);
        if column > current_indent {
            self.indent_stack.push(column);
            self.tokens.push(Token::new(TokenKind::Indent, indent_span));
        } else if column < current_indent {
            let mut dedents = 0usize;
            while self.indent_stack.last().copied().unwrap_or(0) > column {
                self.indent_stack.pop();
                dedents += 1;
            }

            let aligned = self.indent_stack.last().copied().unwrap_or(0) == column;
            if !aligned && !mixed {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0002_INVALID_INDENTATION,
                        "nivel de indentación no coincide con ningún bloque abierto",
                    )
                    .with_label(indent_span, "indentación inconsistente")
                    .with_help("alinea esta instrucción con un bloque exterior válido"),
                );
            }

            for _ in 0..dedents {
                self.tokens.push(Token::new(TokenKind::Dedent, indent_span));
            }
        }
    }

    fn consume_line_ending_at_blank_line(&mut self) {
        match self.bytes.get(self.cursor).copied() {
            Some(b'\n') => {
                self.cursor += 1;
                self.at_line_start = true;
            }
            Some(b'\r') => {
                if self.bytes.get(self.cursor + 1) == Some(&b'\n') {
                    self.cursor += 2;
                } else {
                    let span = Span::new(self.cursor, self.cursor + 1);
                    self.emit_lone_cr(span);
                    self.cursor += 1;
                }
                self.at_line_start = true;
            }
            _ => {
                self.at_line_start = false;
            }
        }
    }

    fn scan_next_item(&mut self) {
        let Some(&byte) = self.bytes.get(self.cursor) else {
            return;
        };

        match byte {
            b' ' | b'\t' => {
                self.cursor += 1;
            }
            b'#' => {
                self.skip_comment();
            }
            b'\n' => {
                let span = Span::new(self.cursor, self.cursor + 1);
                self.cursor += 1;
                self.finish_physical_line(span);
            }
            b'\r' => {
                if self.bytes.get(self.cursor + 1) == Some(&b'\n') {
                    let span = Span::new(self.cursor, self.cursor + 2);
                    self.cursor += 2;
                    self.finish_physical_line(span);
                } else {
                    let span = Span::new(self.cursor, self.cursor + 1);
                    self.emit_lone_cr(span);
                    self.cursor += 1;
                    self.finish_physical_line(span);
                }
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                self.scan_identifier_or_keyword();
            }
            b'0'..=b'9' => {
                self.scan_number();
            }
            b'.' if self
                .bytes
                .get(self.cursor + 1)
                .is_some_and(u8::is_ascii_digit) =>
            {
                self.scan_number();
            }
            b'"' | b'\'' => {
                self.scan_string(byte);
            }
            _ => {
                self.scan_operator_or_invalid();
            }
        }
    }

    fn finish_physical_line(&mut self, span: Span) {
        if self.bracket_depth == 0 {
            if self.has_line_tokens {
                self.tokens.push(Token::new(TokenKind::Newline, span));
                self.has_line_tokens = false;
            }
            self.at_line_start = true;
        }
    }

    fn emit_lone_cr(&mut self, span: Span) {
        self.diagnostics.push(
            Diagnostic::error(
                codes::E0007_INVALID_LINE_ENDING,
                "final de línea `CR` aislado no válido",
            )
            .with_label(span, "carácter `\\r` sin `\\n`")
            .with_help("convierte los saltos de línea del archivo a `LF` o `CRLF`"),
        );
    }

    fn skip_comment(&mut self) {
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte == b'\n' || byte == b'\r' {
                break;
            }
            self.cursor += 1;
        }
    }

    fn push_token(&mut self, kind: TokenKind, span: Span) {
        self.tokens.push(Token::new(kind, span));
        self.has_line_tokens = true;
    }

    fn scan_identifier_or_keyword(&mut self) {
        let start = self.cursor;
        self.cursor += 1;
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                self.cursor += 1;
            } else {
                break;
            }
        }
        let span = Span::new(start, self.cursor);
        if let Some(lexeme) = self.text.get(start..self.cursor) {
            let kind = classify_ident(lexeme);
            self.push_token(kind, span);
        }
    }

    fn scan_number(&mut self) {
        let start = self.cursor;

        // Radix integer literals: 0x / 0o / 0b
        if self.bytes.get(self.cursor) == Some(&b'0')
            && let Some(&prefix) = self.bytes.get(self.cursor + 1)
            && matches!(prefix, b'x' | b'X' | b'o' | b'O' | b'b' | b'B')
        {
            self.scan_radix_integer(start, prefix);
            return;
        }

        // Leading-dot float (.5, .25e-2)
        if self.bytes.get(self.cursor) == Some(&b'.') {
            self.cursor += 1; // '.'
            let frac_start = self.cursor;
            self.consume_ascii_digits_and_underscores();
            let frac_end = self.cursor;

            let exp_valid = self.consume_optional_exponent();
            let has_trailing_junk = self.consume_trailing_numeric_junk();
            let span = Span::new(start, self.cursor);

            let frac_ok = self
                .text
                .get(frac_start..frac_end)
                .is_some_and(|s| validate_digits_with_underscores(s, u8::is_ascii_digit));

            if !frac_ok || !exp_valid || has_trailing_junk {
                self.emit_invalid_number(span, "literal flotante mal formado");
                self.push_token(TokenKind::Float(0.0), span);
                return;
            }

            self.finish_float_parse(span);
            return;
        }

        // Decimal integer or float starting with digit
        let int_start = self.cursor;
        self.consume_ascii_digits_and_underscores();
        let int_end = self.cursor;

        let mut is_float = false;
        let mut frac_range = None;

        if self.bytes.get(self.cursor) == Some(&b'.') {
            is_float = true;
            self.cursor += 1;
            let f_start = self.cursor;
            self.consume_ascii_digits_and_underscores();
            let f_end = self.cursor;
            frac_range = Some((f_start, f_end));
        }

        let before_exp = self.cursor;
        let exp_valid = self.consume_optional_exponent();
        if self.cursor > before_exp {
            is_float = true;
        }

        let has_trailing_junk = self.consume_trailing_numeric_junk();
        let span = Span::new(start, self.cursor);

        let Some(int_part) = self.text.get(int_start..int_end) else {
            return;
        };
        let int_ok = validate_digits_with_underscores(int_part, u8::is_ascii_digit);

        if is_float {
            let frac_ok = match frac_range {
                None => true,
                Some((f_start, f_end)) if f_start == f_end => true,
                Some((f_start, f_end)) => self
                    .text
                    .get(f_start..f_end)
                    .is_some_and(|s| validate_digits_with_underscores(s, u8::is_ascii_digit)),
            };

            if !int_ok || !frac_ok || !exp_valid || has_trailing_junk {
                self.emit_invalid_number(span, "literal flotante mal formado");
                self.push_token(TokenKind::Float(0.0), span);
                return;
            }

            self.finish_float_parse(span);
        } else {
            if !int_ok || has_trailing_junk {
                self.emit_invalid_number(span, "literal entero mal formado");
                self.push_token(TokenKind::Int(0), span);
                return;
            }

            if int_part.starts_with('0') && int_part != "0" {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0005_INVALID_NUMBER,
                        "los literales enteros decimales no admiten ceros a la izquierda",
                    )
                    .with_label(span, "usa `0o` si pretendías escribir un número octal"),
                );
                self.push_token(TokenKind::Int(0), span);
                return;
            }

            let cleaned: String = int_part.chars().filter(|&c| c != '_').collect();
            match cleaned.parse::<i64>() {
                Ok(value) => self.push_token(TokenKind::Int(value), span),
                Err(_) => {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E0005_INVALID_NUMBER,
                            "literal entero fuera del rango de `int` (`i64`)",
                        )
                        .with_label(span, "el valor excede el máximo representable en 64 bits"),
                    );
                    self.push_token(TokenKind::Int(0), span);
                }
            }
        }
    }

    fn scan_radix_integer(&mut self, start: usize, prefix: u8) {
        self.cursor += 2; // 0x / 0o / 0b
        let digits_start = self.cursor;
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                self.cursor += 1;
            } else {
                break;
            }
        }

        let span = Span::new(start, self.cursor);
        let (radix, validator, base_name): (u32, fn(&u8) -> bool, &str) = match prefix {
            b'x' | b'X' => (16, u8::is_ascii_hexdigit, "hexadecimal"),
            b'o' | b'O' => (8, is_octal_digit, "octal"),
            _ => (2, is_binary_digit, "binario"),
        };

        let Some(raw_digits) = self.text.get(digits_start..self.cursor) else {
            return;
        };

        if !validate_digits_with_underscores(raw_digits, validator) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E0005_INVALID_NUMBER,
                    format!("literal entero {base_name} no válido"),
                )
                .with_label(span, format!("dígitos no válidos para base {radix}")),
            );
            self.push_token(TokenKind::Int(0), span);
            return;
        }

        let cleaned: String = raw_digits.chars().filter(|&c| c != '_').collect();
        match i64::from_str_radix(&cleaned, radix) {
            Ok(value) => self.push_token(TokenKind::Int(value), span),
            Err(_) => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0005_INVALID_NUMBER,
                        format!("literal entero {base_name} fuera del rango de `int` (`i64`)"),
                    )
                    .with_label(span, "el valor excede el máximo representable en 64 bits"),
                );
                self.push_token(TokenKind::Int(0), span);
            }
        }
    }

    fn consume_ascii_digits_and_underscores(&mut self) {
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_digit() || byte == b'_' {
                self.cursor += 1;
            } else {
                break;
            }
        }
    }

    fn consume_optional_exponent(&mut self) -> bool {
        let Some(&byte) = self.bytes.get(self.cursor) else {
            return true;
        };
        if byte != b'e' && byte != b'E' {
            return true;
        }

        self.cursor += 1;
        if let Some(&sign) = self.bytes.get(self.cursor)
            && (sign == b'+' || sign == b'-')
        {
            self.cursor += 1;
        }

        let exp_start = self.cursor;
        self.consume_ascii_digits_and_underscores();
        let exp_end = self.cursor;

        self.text
            .get(exp_start..exp_end)
            .is_some_and(|s| validate_digits_with_underscores(s, u8::is_ascii_digit))
    }

    fn consume_trailing_numeric_junk(&mut self) -> bool {
        let start = self.cursor;
        while let Some(&byte) = self.bytes.get(self.cursor) {
            if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'.' {
                self.cursor += 1;
            } else {
                break;
            }
        }
        self.cursor > start
    }

    fn finish_float_parse(&mut self, span: Span) {
        let Some(raw) = self.text.get(span.start()..span.end()) else {
            return;
        };
        let cleaned: String = raw.chars().filter(|&c| c != '_').collect();
        match cleaned.parse::<f64>() {
            Ok(value) if value.is_finite() => {
                self.push_token(TokenKind::Float(value), span);
            }
            _ => {
                self.emit_invalid_number(span, "literal flotante fuera del rango finito de `f64`");
                self.push_token(TokenKind::Float(0.0), span);
            }
        }
    }

    fn emit_invalid_number(&mut self, span: Span, detail: &str) {
        self.diagnostics.push(
            Diagnostic::error(codes::E0005_INVALID_NUMBER, detail)
                .with_label(span, "número no válido"),
        );
    }

    fn scan_string(&mut self, quote: u8) {
        let start = self.cursor;
        let quote_char = char::from(quote);
        self.cursor += 1;

        let mut value = String::new();

        while let Some(rest) = self.text.get(self.cursor..) {
            let Some(ch) = rest.chars().next() else {
                // Reached EOF without closing quote.
                let span = Span::new(start, self.cursor);
                self.diagnostics.push(
                    Diagnostic::error(codes::E0003_UNTERMINATED_STRING, "cadena sin cerrar")
                        .with_label(span, format!("falta la comilla de cierre `{quote_char}`")),
                );
                self.push_token(TokenKind::String(value), span);
                return;
            };

            if ch == quote_char {
                self.cursor += 1;
                let span = Span::new(start, self.cursor);
                self.push_token(TokenKind::String(value), span);
                return;
            }

            if ch == '\n' || ch == '\r' {
                // Do not consume the line terminator so logical line handling sees it.
                let span = Span::new(start, self.cursor);
                self.diagnostics.push(
                    Diagnostic::error(codes::E0003_UNTERMINATED_STRING, "cadena sin cerrar")
                        .with_label(span, format!("falta `{quote_char}` antes del fin de línea")),
                );
                self.push_token(TokenKind::String(value), span);
                return;
            }

            if ch == '\\' {
                let esc_start = self.cursor;
                self.cursor += 1;
                let next_ch = self.text.get(self.cursor..).and_then(|s| s.chars().next());
                match next_ch {
                    None | Some('\n' | '\r') => {
                        let span = Span::new(start, self.cursor);
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E0003_UNTERMINATED_STRING,
                                "cadena sin cerrar",
                            )
                            .with_label(
                                span,
                                format!("secuencia de escape incompleta; falta `{quote_char}`"),
                            ),
                        );
                        self.push_token(TokenKind::String(value), span);
                        return;
                    }
                    Some(escaped) => {
                        self.cursor += escaped.len_utf8();
                        match escaped {
                            '\\' => value.push('\\'),
                            '\'' => value.push('\''),
                            '"' => value.push('"'),
                            'n' => value.push('\n'),
                            't' => value.push('\t'),
                            'r' => value.push('\r'),
                            '0' => value.push('\0'),
                            other => {
                                let esc_span = Span::new(esc_start, self.cursor);
                                self.diagnostics.push(
                                    Diagnostic::error(
                                        codes::E0004_INVALID_ESCAPE,
                                        format!("escape no válido `\\{other}` en cadena"),
                                    )
                                    .with_label(esc_span, "secuencia de escape no reconocida")
                                    .with_help(
                                        "los escapes admitidos son \\\\, \\', \\\", \\n, \\t, \\r y \\0",
                                    ),
                                );
                            }
                        }
                    }
                }
                continue;
            }

            self.cursor += ch.len_utf8();
            value.push(ch);
        }
    }

    fn scan_operator_or_invalid(&mut self) {
        let start = self.cursor;
        let b0 = self.bytes[start];
        let b1 = self.bytes.get(start + 1).copied();
        let b2 = self.bytes.get(start + 2).copied();

        // Three-character unsupported Python operators
        if let (Some(c1), Some(c2)) = (b1, b2) {
            let triple = match (b0, c1, c2) {
                (b'/', b'/', b'=') => Some("//="),
                (b'*', b'*', b'=') => Some("**="),
                (b'<', b'<', b'=') => Some("<<="),
                (b'>', b'>', b'=') => Some(">>="),
                _ => None,
            };
            if let Some(op) = triple {
                self.cursor += 3;
                self.push_token(
                    TokenKind::UnsupportedPunct(op),
                    Span::new(start, self.cursor),
                );
                return;
            }
        }

        // Two-character tokens
        if let Some(c1) = b1 {
            let two_char = match (b0, c1) {
                (b'/', b'/') => Some(TokenKind::DoubleSlash),
                (b'=', b'=') => Some(TokenKind::EqEq),
                (b'!', b'=') => Some(TokenKind::NotEq),
                (b'<', b'=') => Some(TokenKind::LtEq),
                (b'>', b'=') => Some(TokenKind::GtEq),
                (b'-', b'>') => Some(TokenKind::Arrow),
                (b'*', b'*') => Some(TokenKind::UnsupportedPunct("**")),
                (b':', b'=') => Some(TokenKind::UnsupportedPunct(":=")),
                (b'<', b'<') => Some(TokenKind::UnsupportedPunct("<<")),
                (b'>', b'>') => Some(TokenKind::UnsupportedPunct(">>")),
                (b'+', b'=') => Some(TokenKind::UnsupportedPunct("+=")),
                (b'-', b'=') => Some(TokenKind::UnsupportedPunct("-=")),
                (b'*', b'=') => Some(TokenKind::UnsupportedPunct("*=")),
                (b'/', b'=') => Some(TokenKind::UnsupportedPunct("/=")),
                (b'%', b'=') => Some(TokenKind::UnsupportedPunct("%=")),
                (b'&', b'=') => Some(TokenKind::UnsupportedPunct("&=")),
                (b'|', b'=') => Some(TokenKind::UnsupportedPunct("|=")),
                (b'^', b'=') => Some(TokenKind::UnsupportedPunct("^=")),
                (b'@', b'=') => Some(TokenKind::UnsupportedPunct("@=")),
                _ => None,
            };
            if let Some(kind) = two_char {
                self.cursor += 2;
                self.push_token(kind, Span::new(start, self.cursor));
                return;
            }
        }

        // Single-character tokens
        let one_char = match b0 {
            b'+' => Some(TokenKind::Plus),
            b'-' => Some(TokenKind::Minus),
            b'*' => Some(TokenKind::Star),
            b'/' => Some(TokenKind::Slash),
            b'%' => Some(TokenKind::Percent),
            b'<' => Some(TokenKind::Lt),
            b'>' => Some(TokenKind::Gt),
            b'=' => Some(TokenKind::Eq),
            b':' => Some(TokenKind::Colon),
            b',' => Some(TokenKind::Comma),
            b'(' => {
                self.bracket_depth += 1;
                Some(TokenKind::LParen)
            }
            b')' => {
                self.bracket_depth = self.bracket_depth.saturating_sub(1);
                Some(TokenKind::RParen)
            }
            b'[' => {
                self.bracket_depth += 1;
                Some(TokenKind::LBracket)
            }
            b']' => {
                self.bracket_depth = self.bracket_depth.saturating_sub(1);
                Some(TokenKind::RBracket)
            }
            b';' => Some(TokenKind::Semicolon),
            b'.' => Some(TokenKind::Dot),
            b'{' => Some(TokenKind::UnsupportedPunct("{")),
            b'}' => Some(TokenKind::UnsupportedPunct("}")),
            b'@' => Some(TokenKind::UnsupportedPunct("@")),
            b'&' => Some(TokenKind::UnsupportedPunct("&")),
            b'|' => Some(TokenKind::UnsupportedPunct("|")),
            b'^' => Some(TokenKind::UnsupportedPunct("^")),
            b'~' => Some(TokenKind::UnsupportedPunct("~")),
            _ => None,
        };

        if let Some(kind) = one_char {
            self.cursor += 1;
            self.push_token(kind, Span::new(start, self.cursor));
            return;
        }

        if b0 == b'!' {
            self.cursor += 1;
            let span = Span::new(start, self.cursor);
            self.diagnostics.push(
                Diagnostic::error(codes::E0008_INVALID_TOKEN, "token `!` no válido")
                    .with_label(span, "carácter `!` aislado")
                    .with_help("usa `not` para negación booleana o `!=` para desigualdad"),
            );
            return;
        }

        // Any other ASCII or non-ASCII UTF-8 character is invalid in Pyzen 0.1.
        let ch = self
            .text
            .get(start..)
            .and_then(|s| s.chars().next())
            .unwrap_or('\u{FFFD}');
        let char_len = ch.len_utf8();
        self.cursor += char_len;
        let span = Span::new(start, self.cursor);

        let mut diag = Diagnostic::error(
            codes::E0001_INVALID_CHARACTER,
            format!("carácter no válido `{ch}`"),
        )
        .with_label(span, "este carácter no forma parte de la sintaxis de Pyzen");

        if ch == '\\' {
            diag = diag.with_help(
                "la continuación de línea con `\\` no se admite; usa paréntesis `(...)`",
            );
        }

        self.diagnostics.push(diag);
    }
}

fn validate_digits_with_underscores(raw: &str, is_digit: fn(&u8) -> bool) -> bool {
    let bytes = raw.as_bytes();
    let (Some(first), Some(last)) = (bytes.first(), bytes.last()) else {
        return false;
    };
    if !is_digit(first) || !is_digit(last) {
        return false;
    }

    let mut prev_underscore = false;
    for byte in bytes {
        if *byte == b'_' {
            if prev_underscore {
                return false;
            }
            prev_underscore = true;
        } else if is_digit(byte) {
            prev_underscore = false;
        } else {
            return false;
        }
    }

    true
}

const fn is_octal_digit(byte: &u8) -> bool {
    matches!(*byte, b'0'..=b'7')
}

const fn is_binary_digit(byte: &u8) -> bool {
    matches!(*byte, b'0' | b'1')
}
