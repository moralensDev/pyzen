//! Recursive-descent parser implementation for Pyzen 0.1.

use pyzen_ast::{
    AssignTarget, BinaryOp, Block, BoolOp, CmpOp, Expr, ExprKind, FieldDecl, Ident, IfBranch,
    ImportItem, MethodDef, Param, Program, Stmt, StmtKind, TypeExpr, TypeExprKind, UnaryOp,
};
use pyzen_diagnostics::{Diagnostic, codes};
use pyzen_lexer::{Keyword, ReservedKeyword, Token, TokenKind};
use pyzen_source::Span;

/// Maximum syntactic nesting (expressions and blocks) accepted before reporting
/// `E1007` instead of recursing deeply enough to overflow the native stack.
const MAX_NESTING_DEPTH: usize = 64;

/// Maximum composed expression nodes (binary/unary/postfix operations) per
/// statement. Left-nested operator chains grow the AST linearly, so this budget
/// bounds the recursion depth of later semantic passes and lowering.
const MAX_EXPR_NODES: usize = 512;

pub(crate) struct Parser<'a> {
    tokens: &'a [Token],
    cursor: usize,
    diagnostics: Vec<Diagnostic>,
    block_depth: usize,
    nesting_depth: usize,
    block_nesting: usize,
    expr_nodes: usize,
    expr_budget_reported: bool,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(tokens: &'a [Token], initial_diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            tokens,
            cursor: 0,
            diagnostics: initial_diagnostics,
            block_depth: 0,
            nesting_depth: 0,
            block_nesting: 0,
            expr_nodes: 0,
            expr_budget_reported: false,
        }
    }

    pub(crate) fn parse_program(mut self, full_span: Span) -> (Program, Vec<Diagnostic>) {
        let mut statements = Vec::new();

        while !self.at_eof() {
            if self.eat_kind(&TokenKind::Newline) {
                continue;
            }
            if self.check_kind(&TokenKind::Dedent) {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1001_UNEXPECTED_TOKEN,
                        "cierre de bloque inesperado en el nivel superior",
                    )
                    .with_label(tok.span, "fin de bloque sin apertura correspondiente"),
                );
                continue;
            }
            if self.check_kind(&TokenKind::Indent) {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(codes::E0002_INVALID_INDENTATION, "indentación inesperada")
                        .with_label(tok.span, "esta instrucción no pertenece a un bloque nuevo"),
                );
                self.skip_indented_region_after_indent();
                continue;
            }

            if let Some(stmt) = self.parse_statement() {
                statements.push(stmt);
            }
        }

        (
            Program {
                statements,
                span: full_span,
            },
            self.diagnostics,
        )
    }

    fn parse_statement(&mut self) -> Option<Stmt> {
        self.expr_nodes = 0;
        self.expr_budget_reported = false;
        match self.current_kind().clone() {
            TokenKind::Keyword(Keyword::Def) => self.parse_func_def(),
            TokenKind::Keyword(Keyword::If) => Some(self.parse_if_stmt()),
            TokenKind::Keyword(Keyword::While) => Some(self.parse_while_stmt()),
            TokenKind::Keyword(Keyword::For) => self.parse_for_stmt(),
            TokenKind::Keyword(Keyword::Elif | Keyword::Else) => {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1003_INVALID_SYNTAX,
                        format!("{} sin `if` previo correspondiente", tok.kind),
                    )
                    .with_label(tok.span, "cláusula fuera de una instrucción `if`"),
                );
                self.skip_line_and_optional_block();
                None
            }
            TokenKind::Keyword(Keyword::Return) => Some(self.parse_return_stmt()),
            TokenKind::Keyword(Keyword::Pass) => {
                let tok = self.advance();
                self.finish_simple_stmt();
                Some(Stmt::new(StmtKind::Pass, tok.span))
            }
            TokenKind::Keyword(Keyword::Break) => {
                let tok = self.advance();
                self.finish_simple_stmt();
                Some(Stmt::new(StmtKind::Break, tok.span))
            }
            TokenKind::Keyword(Keyword::Continue) => {
                let tok = self.advance();
                self.finish_simple_stmt();
                Some(Stmt::new(StmtKind::Continue, tok.span))
            }
            TokenKind::Reserved(ReservedKeyword::Import) => self.parse_import_stmt(),
            TokenKind::Reserved(ReservedKeyword::From) => self.parse_from_import_stmt(),
            TokenKind::Reserved(ReservedKeyword::Class) => self.parse_class_def(),
            TokenKind::Reserved(kw) => {
                let tok = self.advance();
                self.report_unsupported_keyword(kw, tok.span);
                self.skip_line_and_optional_block();
                None
            }
            TokenKind::UnsupportedPunct("@") => {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        "los decoradores `@` no están admitidos en Pyzen 0.1",
                    )
                    .with_label(tok.span, "construcción no admitida"),
                );
                self.synchronize_line();
                None
            }
            _ => self.parse_assign_or_expr_stmt(),
        }
    }

    fn parse_import_stmt(&mut self) -> Option<Stmt> {
        let import_tok = self.advance(); // `import`
        if self.block_depth > 0 {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "las instrucciones `import` deben declararse en el nivel superior del módulo",
                )
                .with_label(
                    import_tok.span,
                    "mueve esta importación al inicio del archivo",
                ),
            );
            self.synchronize_line();
            return None;
        }

        let module =
            self.parse_dotted_module_path("se esperaba una ruta de módulo después de `import`")?;
        let mut last_span = module.last().map_or(import_tok.span, |id| id.span);

        let alias = if self.eat_reserved(ReservedKeyword::As) {
            let al = self.expect_ident("se esperaba un alias después de `as`")?;
            last_span = al.span;
            Some(al)
        } else {
            None
        };

        if self.check_kind(&TokenKind::Comma) {
            let comma_span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "múltiples módulos en un mismo `import a, b` no están admitidos; usa una línea por módulo",
                )
                .with_label(comma_span, "separa en varias instrucciones `import`"),
            );
            self.synchronize_line();
            return None;
        }

        self.finish_simple_stmt();
        Some(Stmt::new(
            StmtKind::Import { module, alias },
            import_tok.span.join(last_span),
        ))
    }

    fn parse_from_import_stmt(&mut self) -> Option<Stmt> {
        let from_tok = self.advance(); // `from`
        if self.block_depth > 0 {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "las instrucciones `from ... import ...` deben declararse en el nivel superior del módulo",
                )
                .with_label(from_tok.span, "mueve esta importación al inicio del archivo"),
            );
            self.synchronize_line();
            return None;
        }

        if self.check_kind(&TokenKind::Dot) {
            let dot_tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "las importaciones relativas con `.` inicial no están admitidas; usa rutas desde la raíz del proyecto",
                )
                .with_label(dot_tok.span, "importación relativa no admitida"),
            );
            self.synchronize_line();
            return None;
        }

        let Some(module) =
            self.parse_dotted_module_path("se esperaba una ruta de módulo después de `from`")
        else {
            self.synchronize_line();
            return None;
        };

        if !self.eat_reserved(ReservedKeyword::Import) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba `import` después de la ruta del módulo en `from ... import ...`",
                )
                .with_label(span, "falta `import`"),
            );
            self.synchronize_line();
            return None;
        }

        if self.check_kind(&TokenKind::Star) {
            let star_tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "la importación comodín `from ... import *` no está admitida en Pyzen",
                )
                .with_label(
                    star_tok.span,
                    "importa explícitamente los nombres necesarios",
                ),
            );
            self.synchronize_line();
            return None;
        }

        let parenthesized = self.eat_kind(&TokenKind::LParen);
        let mut items = Vec::new();
        let mut last_span = from_tok.span;

        loop {
            if parenthesized && self.check_kind(&TokenKind::RParen) {
                break;
            }
            let Some(name) = self.expect_ident("se esperaba un nombre de símbolo para importar")
            else {
                self.synchronize_line();
                return None;
            };
            let mut item_end = name.span;
            let alias = if self.eat_reserved(ReservedKeyword::As) {
                let Some(al) = self.expect_ident("se esperaba un alias después de `as`") else {
                    self.synchronize_line();
                    return None;
                };
                item_end = al.span;
                Some(al)
            } else {
                None
            };
            let item_span = name.span.join(item_end);
            last_span = item_end;
            items.push(ImportItem {
                name,
                alias,
                span: item_span,
            });

            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
            if !parenthesized && self.at_simple_stmt_end() {
                break;
            }
        }

        if parenthesized {
            last_span = self.expect_kind(
                &TokenKind::RParen,
                "se esperaba `)` al cerrar la lista de importaciones",
            );
        }

        if items.is_empty() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1003_INVALID_SYNTAX,
                    "`from ... import` requiere al menos un símbolo",
                )
                .with_label(from_tok.span, "lista de importación vacía"),
            );
            self.synchronize_line();
            return None;
        }

        self.finish_simple_stmt();
        Some(Stmt::new(
            StmtKind::FromImport { module, items },
            from_tok.span.join(last_span),
        ))
    }

    fn parse_dotted_module_path(&mut self, err_msg: &str) -> Option<Vec<Ident>> {
        let first = match self.expect_ident(err_msg) {
            Some(id) => id,
            None => {
                self.synchronize_line();
                return None;
            }
        };
        let mut segments = vec![first];
        while self.eat_kind(&TokenKind::Dot) {
            let Some(seg) =
                self.expect_ident("se esperaba un identificador de módulo después de `.`")
            else {
                self.synchronize_line();
                return None;
            };
            segments.push(seg);
        }
        Some(segments)
    }

    fn parse_class_def(&mut self) -> Option<Stmt> {
        let class_tok = self.advance(); // `class`
        if self.block_depth > 0 {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "las clases anidadas no están admitidas; declara `class` en el nivel superior del módulo",
                )
                .with_label(
                    class_tok.span,
                    "mueve esta declaración de clase al nivel superior",
                ),
            );
            self.skip_line_and_optional_block();
            return None;
        }

        let Some(name) = self.expect_ident("se esperaba el nombre de la clase después de `class`")
        else {
            self.skip_line_and_optional_block();
            return None;
        };

        if self.check_kind(&TokenKind::LParen) {
            let lparen = self.advance();
            self.skip_until_closing(&TokenKind::RParen);
            let close_span = self.expect_kind(
                &TokenKind::RParen,
                "se esperaba `)` en la cabecera de `class`",
            );
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "la herencia y las listas de clases base no están admitidas en esta versión",
                )
                .with_label(
                    lparen.span.join(close_span),
                    "escribe `class Nombre:` sin paréntesis ni clase base",
                ),
            );
            self.skip_line_and_optional_block();
            return None;
        }

        let colon_span = self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` después del nombre de la clase",
        );

        if !self.eat_kind(&TokenKind::Newline) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba un salto de línea antes del cuerpo de la clase",
                )
                .with_label(span, "el cuerpo de la clase debe ir en un bloque indentado"),
            );
        }

        if !self.eat_kind(&TokenKind::Indent) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba un bloque indentado para la clase",
                )
                .with_label(span, "añade campos, métodos o `pass`"),
            );
            return Some(Stmt::new(
                StmtKind::ClassDef {
                    name,
                    fields: Vec::new(),
                    methods: Vec::new(),
                },
                class_tok.span.join(colon_span),
            ));
        }

        self.block_depth += 1;
        let body_start = self.current_span();
        let mut fields = Vec::new();
        let mut methods = Vec::new();
        let mut saw_item = false;
        let mut last_span = colon_span;

        while !self.check_kind(&TokenKind::Dedent) && !self.at_eof() {
            if self.eat_kind(&TokenKind::Newline) {
                continue;
            }
            if self.check_kind(&TokenKind::Indent) {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0002_INVALID_INDENTATION,
                        "indentación inesperada dentro del cuerpo de la clase",
                    )
                    .with_label(tok.span, "nivel de indentación no esperado"),
                );
                self.skip_indented_region_after_indent();
                continue;
            }

            if self.check_keyword(Keyword::Pass) {
                let pass_tok = self.advance();
                saw_item = true;
                last_span = pass_tok.span;
                self.finish_simple_stmt();
                continue;
            }

            if self.check_keyword(Keyword::Def) {
                if let Some(method) = self.parse_method_def() {
                    saw_item = true;
                    last_span = method.span;
                    methods.push(method);
                }
                continue;
            }

            if self.check_kind(&TokenKind::UnsupportedPunct("@")) {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        "los decoradores `@` (`@staticmethod`, `@classmethod`, `@property`) no están admitidos",
                    )
                    .with_label(tok.span, "decorador no admitido"),
                );
                self.synchronize_line();
                continue;
            }

            if matches!(self.current_kind(), TokenKind::Name(_))
                && matches!(self.peek_kind(1), TokenKind::Colon)
            {
                if let Some(field_name) = self.expect_ident("se esperaba nombre de campo") {
                    self.advance(); // `:`
                    let ty = self.parse_type_expr();
                    let mut field_end = ty.span;
                    if self.eat_kind(&TokenKind::Eq) {
                        let eq_val = self.parse_expression();
                        field_end = eq_val.span;
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E1007_UNSUPPORTED_FEATURE,
                                "los valores por defecto de campos en la cabecera de `class` no están admitidos",
                            )
                            .with_label(
                                field_name.span.join(eq_val.span),
                                "inicializa los campos explícitamente dentro de `def __init__(self, ...) -> None:`",
                            ),
                        );
                    }
                    self.finish_simple_stmt();
                    let span = field_name.span.join(field_end);
                    saw_item = true;
                    last_span = span;
                    fields.push(FieldDecl {
                        name: field_name,
                        ty,
                        span,
                    });
                }
                continue;
            }

            let bad_span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1003_INVALID_SYNTAX,
                    "solo se permiten campos tipados (`campo: Tipo`), métodos (`def ...`) o `pass` dentro de `class`",
                )
                .with_label(bad_span, "instrucción no válida en el cuerpo de una clase"),
            );
            self.skip_line_and_optional_block();
        }

        self.block_depth -= 1;
        let dedent_span = if self.check_kind(&TokenKind::Dedent) {
            self.advance().span
        } else {
            self.current_span()
        };

        if !saw_item {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1003_INVALID_SYNTAX,
                    "el cuerpo de la clase no contiene ninguna declaración válida",
                )
                .with_label(body_start, "usa `pass` para una clase vacía"),
            );
            last_span = dedent_span;
        }

        Some(Stmt::new(
            StmtKind::ClassDef {
                name,
                fields,
                methods,
            },
            class_tok.span.join(last_span),
        ))
    }

    fn parse_method_def(&mut self) -> Option<MethodDef> {
        let def_tok = self.advance(); // `def`
        let Some(name) = self.expect_ident("se esperaba el nombre del método después de `def`")
        else {
            self.skip_line_and_optional_block();
            return None;
        };
        self.expect_kind(&TokenKind::LParen, "se esperaba `(` en la firma del método");

        let mut has_self = false;
        let mut self_span = None;
        let mut self_ty = None;
        let mut params = Vec::new();
        let mut is_first_param = true;

        while !self.check_kind(&TokenKind::RParen)
            && !self.check_kind(&TokenKind::Newline)
            && !self.at_eof()
        {
            if let Some(param_name) = self.expect_ident("se esperaba un nombre de parámetro o `)`")
            {
                if is_first_param && param_name.name == "self" {
                    has_self = true;
                    self_span = Some(param_name.span);
                    if self.eat_kind(&TokenKind::Colon) {
                        self_ty = Some(self.parse_type_expr());
                    }
                } else {
                    let ty = if self.eat_kind(&TokenKind::Colon) {
                        self.parse_type_expr()
                    } else {
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E1005_EXPECTED_TYPE_ANNOTATION,
                                format!(
                                    "falta la anotación de tipo en el parámetro `{}`",
                                    param_name.name
                                ),
                            )
                            .with_label(param_name.span, "añade `: Tipo` a este parámetro"),
                        );
                        TypeExpr::new(TypeExprKind::Error, param_name.span)
                    };
                    let span = param_name.span.join(ty.span);
                    params.push(Param {
                        name: param_name,
                        ty,
                        span,
                    });
                }
            } else if !self.check_kind(&TokenKind::Comma) && !self.check_kind(&TokenKind::RParen) {
                self.advance();
            }

            is_first_param = false;
            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }

        self.expect_kind(&TokenKind::RParen, "se esperaba `)` tras los parámetros");

        let return_type = if self.eat_kind(&TokenKind::Arrow) {
            self.parse_type_expr()
        } else {
            let err_span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1005_EXPECTED_TYPE_ANNOTATION,
                    format!(
                        "falta la anotación de tipo de retorno en el método `{}`",
                        name.name
                    ),
                )
                .with_label(err_span, "se esperaba `-> Tipo` antes de `:`")
                .with_help("usa `-> None` en `__init__` y en métodos que no devuelven valor"),
            );
            TypeExpr::new(TypeExprKind::Error, err_span)
        };

        self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` al final de la cabecera del método",
        );
        let body = self.parse_block();
        let span = def_tok.span.join(body.span);

        Some(MethodDef {
            name,
            has_self,
            self_span,
            self_ty,
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_func_def(&mut self) -> Option<Stmt> {
        let def_tok = self.advance(); // `def`
        if self.block_depth > 0 {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "las funciones anidadas no están admitidas en Pyzen 0.1",
                )
                .with_label(
                    def_tok.span,
                    "define las funciones únicamente en el nivel superior",
                ),
            );
            self.skip_line_and_optional_block();
            return None;
        }

        let name = self.expect_ident("se esperaba el nombre de la función después de `def`")?;
        self.expect_kind(&TokenKind::LParen, "se esperaba `(` en la firma de función");

        let mut params = Vec::new();
        while !self.check_kind(&TokenKind::RParen)
            && !self.check_kind(&TokenKind::Newline)
            && !self.at_eof()
        {
            if let Some(param_name) = self.expect_ident("se esperaba un nombre de parámetro o `)`")
            {
                let ty = if self.eat_kind(&TokenKind::Colon) {
                    self.parse_type_expr()
                } else {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1005_EXPECTED_TYPE_ANNOTATION,
                            format!(
                                "falta la anotación de tipo en el parámetro `{}`",
                                param_name.name
                            ),
                        )
                        .with_label(param_name.span, "añade `: Tipo` a este parámetro"),
                    );
                    TypeExpr::new(TypeExprKind::Error, param_name.span)
                };
                let span = param_name.span.join(ty.span);
                params.push(Param {
                    name: param_name,
                    ty,
                    span,
                });
            } else {
                // Skip invalid token inside parameter list to prevent infinite loop.
                if !self.check_kind(&TokenKind::Comma) && !self.check_kind(&TokenKind::RParen) {
                    self.advance();
                }
            }

            if !self.eat_kind(&TokenKind::Comma) {
                break;
            }
        }

        self.expect_kind(&TokenKind::RParen, "se esperaba `)` tras los parámetros");

        let return_type = if self.eat_kind(&TokenKind::Arrow) {
            self.parse_type_expr()
        } else {
            let err_span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1005_EXPECTED_TYPE_ANNOTATION,
                    format!(
                        "falta la anotación de tipo de retorno en la función `{}`",
                        name.name
                    ),
                )
                .with_label(err_span, "se esperaba `-> Tipo` antes de `:`")
                .with_help("usa `-> None` si la función no devuelve ningún valor"),
            );
            TypeExpr::new(TypeExprKind::Error, err_span)
        };

        self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` al final de la cabecera de función",
        );
        let body = self.parse_block();
        let full_span = def_tok.span.join(body.span);

        Some(Stmt::new(
            StmtKind::FuncDef {
                name,
                params,
                return_type,
                body,
            },
            full_span,
        ))
    }

    fn parse_if_stmt(&mut self) -> Stmt {
        let if_tok = self.advance(); // `if`
        let cond = self.parse_expression();
        self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` después de la condición de `if`",
        );
        let body = self.parse_block();
        let first_span = if_tok.span.join(body.span);
        let mut last_span = body.span;

        let mut branches = vec![IfBranch {
            condition: cond,
            body,
            span: first_span,
        }];

        while self.check_keyword(Keyword::Elif) {
            let elif_tok = self.advance();
            let elif_cond = self.parse_expression();
            self.expect_kind(
                &TokenKind::Colon,
                "se esperaba `:` después de la condición de `elif`",
            );
            let elif_body = self.parse_block();
            let branch_span = elif_tok.span.join(elif_body.span);
            last_span = elif_body.span;
            branches.push(IfBranch {
                condition: elif_cond,
                body: elif_body,
                span: branch_span,
            });
        }

        let else_body = if self.check_keyword(Keyword::Else) {
            self.advance();
            self.expect_kind(&TokenKind::Colon, "se esperaba `:` después de `else`");
            let block = self.parse_block();
            last_span = block.span;
            Some(block)
        } else {
            None
        };

        Stmt::new(
            StmtKind::If {
                branches,
                else_body,
            },
            if_tok.span.join(last_span),
        )
    }

    fn parse_while_stmt(&mut self) -> Stmt {
        let while_tok = self.advance();
        let condition = self.parse_expression();
        self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` después de la condición de `while`",
        );
        let body = self.parse_block();
        let span = while_tok.span.join(body.span);

        if self.check_keyword(Keyword::Else) {
            let else_tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "la cláusula `else` en bucles `while` no está admitida en Pyzen 0.1",
                )
                .with_label(else_tok.span, "construcción no admitida"),
            );
            self.skip_line_and_optional_block();
        }

        Stmt::new(StmtKind::While { condition, body }, span)
    }

    fn parse_for_stmt(&mut self) -> Option<Stmt> {
        let for_tok = self.advance();
        let Some(target) = self.expect_ident("se esperaba un nombre de variable después de `for`")
        else {
            self.skip_line_and_optional_block();
            return None;
        };

        if self.check_kind(&TokenKind::Comma) {
            let comma_span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "el desempaquetado de variables en `for` no está admitido en Pyzen 0.1",
                )
                .with_label(comma_span, "usa una única variable de iteración"),
            );
            while !self.check_keyword(Keyword::In)
                && !self.check_kind(&TokenKind::Colon)
                && !self.check_kind(&TokenKind::Newline)
                && !self.at_eof()
            {
                self.advance();
            }
        }

        if !self.eat_keyword(Keyword::In) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba `in` en el bucle `for`",
                )
                .with_label(span, "falta la palabra clave `in`"),
            );
        }

        let iter = self.parse_expression();
        self.expect_kind(
            &TokenKind::Colon,
            "se esperaba `:` al final de la cabecera de `for`",
        );
        let body = self.parse_block();
        let span = for_tok.span.join(body.span);

        if self.check_keyword(Keyword::Else) {
            let else_tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "la cláusula `else` en bucles `for` no está admitida en Pyzen 0.1",
                )
                .with_label(else_tok.span, "construcción no admitida"),
            );
            self.skip_line_and_optional_block();
        }

        Some(Stmt::new(StmtKind::For { target, iter, body }, span))
    }

    fn parse_return_stmt(&mut self) -> Stmt {
        let ret_tok = self.advance();
        let value = if self.at_simple_stmt_end() {
            None
        } else {
            Some(self.parse_expression())
        };
        let end_span = value.as_ref().map_or(ret_tok.span, |e| e.span);
        self.finish_simple_stmt();
        Stmt::new(StmtKind::Return(value), ret_tok.span.join(end_span))
    }

    fn parse_assign_or_expr_stmt(&mut self) -> Option<Stmt> {
        // Explicit variable declaration: `NAME ":" type [ "=" expression ]`
        if matches!(self.current_kind(), TokenKind::Name(_))
            && matches!(self.peek_kind(1), TokenKind::Colon)
        {
            let name = self.expect_ident("se esperaba identificador")?;
            let start_span = name.span;
            self.advance(); // `:`
            let ty = self.parse_type_expr();
            let value = if self.eat_kind(&TokenKind::Eq) {
                Some(self.parse_expression())
            } else {
                None
            };
            let end_span = value.as_ref().map_or(ty.span, |v| v.span);
            self.finish_simple_stmt();
            return Some(Stmt::new(
                StmtKind::VarDecl { name, ty, value },
                start_span.join(end_span),
            ));
        }

        let lhs = self.parse_expression();

        if self.eat_kind(&TokenKind::Eq) {
            let rhs = self.parse_expression();
            let full_span = lhs.span.join(rhs.span);
            self.finish_simple_stmt();

            return match lhs.kind {
                ExprKind::Name(ident) => Some(Stmt::new(
                    StmtKind::Assign {
                        target: AssignTarget::Name(ident),
                        value: rhs,
                    },
                    full_span,
                )),
                ExprKind::Index { object, index } => Some(Stmt::new(
                    StmtKind::Assign {
                        target: AssignTarget::Index {
                            object,
                            index,
                            span: lhs.span,
                        },
                        value: rhs,
                    },
                    full_span,
                )),
                ExprKind::Attr { object, attr } => Some(Stmt::new(
                    StmtKind::Assign {
                        target: AssignTarget::Attr {
                            object,
                            attr,
                            span: lhs.span,
                        },
                        value: rhs,
                    },
                    full_span,
                )),
                ExprKind::Error => None,
                _ => {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1006_INVALID_ASSIGNMENT_TARGET,
                            "destino de asignación no válido",
                        )
                        .with_label(
                            lhs.span,
                            "solo se puede asignar a una variable, un campo `obj.campo` o un elemento de lista `xs[i]`",
                        ),
                    );
                    None
                }
            };
        }

        if let TokenKind::UnsupportedPunct(op) = *self.current_kind()
            && op.ends_with('=')
        {
            let tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    format!("la asignación aumentada `{op}` no está admitida en Pyzen 0.1"),
                )
                .with_label(tok.span, "escribe la asignación explícita `x = x ...`"),
            );
            self.synchronize_line();
            return None;
        }

        if self.check_kind(&TokenKind::Comma) {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1006_INVALID_ASSIGNMENT_TARGET,
                    "las tuplas sin paréntesis o el desempaquetado no son instrucciones válidas",
                )
                .with_label(lhs.span, "destino o instrucción no admitida"),
            );
            self.synchronize_line();
            return None;
        }

        match lhs.kind {
            ExprKind::Call { .. } | ExprKind::MethodCall { .. } => {
                let span = lhs.span;
                self.finish_simple_stmt();
                Some(Stmt::new(StmtKind::Expr(lhs), span))
            }
            ExprKind::Error => {
                self.synchronize_line();
                None
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1003_INVALID_SYNTAX,
                        "solo las llamadas a función pueden usarse como instrucción",
                    )
                    .with_label(
                        lhs.span,
                        "esta expresión calcula un valor que se descarta sin efecto",
                    )
                    .with_help("asigna el resultado a una variable o pásalo a `print(...)`"),
                );
                self.synchronize_line();
                None
            }
        }
    }

    fn parse_block(&mut self) -> Block {
        let header_end = self.current_span();
        if !self.eat_kind(&TokenKind::Newline) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba un salto de línea antes del bloque indentado",
                )
                .with_label(span, "los bloques de una sola línea no están admitidos"),
            );
        }

        if !self.eat_kind(&TokenKind::Indent) {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1002_EXPECTED_TOKEN,
                    "se esperaba un bloque indentado",
                )
                .with_label(span, "añade al menos una instrucción indentada o `pass`"),
            );
            return Block {
                statements: Vec::new(),
                span: header_end,
            };
        }

        if self.block_nesting >= MAX_NESTING_DEPTH {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    format!(
                        "anidamiento de bloques demasiado profundo (máximo {MAX_NESTING_DEPTH} niveles)"
                    ),
                )
                .with_label(span, "reduce el número de bloques anidados"),
            );
            self.skip_indented_region_after_indent();
            return Block {
                statements: Vec::new(),
                span: header_end,
            };
        }

        self.block_nesting += 1;
        self.block_depth += 1;
        let mut statements = Vec::new();
        let block_start = self.current_span();

        while !self.check_kind(&TokenKind::Dedent) && !self.at_eof() {
            if self.eat_kind(&TokenKind::Newline) {
                continue;
            }
            if self.check_kind(&TokenKind::Indent) {
                let tok = self.advance();
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E0002_INVALID_INDENTATION,
                        "indentación inesperada dentro del bloque",
                    )
                    .with_label(tok.span, "nivel de indentación no esperado"),
                );
                self.skip_indented_region_after_indent();
                continue;
            }
            if let Some(stmt) = self.parse_statement() {
                statements.push(stmt);
            }
        }

        self.block_depth -= 1;
        self.block_nesting -= 1;

        let dedent_span = if self.check_kind(&TokenKind::Dedent) {
            self.advance().span
        } else {
            self.current_span()
        };

        if statements.is_empty() {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1003_INVALID_SYNTAX,
                    "el bloque no contiene ninguna instrucción válida",
                )
                .with_label(block_start, "usa `pass` para un bloque vacío"),
            );
        }

        let span = match (statements.first(), statements.last()) {
            (Some(first), Some(last)) => first.span.join(last.span),
            _ => block_start.join(dedent_span),
        };

        Block { statements, span }
    }

    fn parse_type_expr(&mut self) -> TypeExpr {
        if self.nesting_depth >= MAX_NESTING_DEPTH {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    format!(
                        "anidamiento de tipos demasiado profundo (máximo {MAX_NESTING_DEPTH} niveles)"
                    ),
                )
                .with_label(span, "simplifica la anotación de tipo"),
            );
            let tok = self.advance();
            return TypeExpr::new(TypeExprKind::Error, span.join(tok.span));
        }
        self.nesting_depth += 1;
        let ty = self.parse_type_expr_inner();
        self.nesting_depth -= 1;
        ty
    }

    fn parse_type_expr_inner(&mut self) -> TypeExpr {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Keyword(Keyword::None) => {
                self.advance();
                TypeExpr::new(TypeExprKind::None, tok.span)
            }
            TokenKind::Name(ref name) if name == "list" => {
                self.advance();
                if !self.eat_kind(&TokenKind::LBracket) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1004_INVALID_TYPE_ANNOTATION,
                            "`list` requiere un argumento de tipo: `list[T]`",
                        )
                        .with_label(tok.span, "especifica el tipo de elemento entre corchetes"),
                    );
                    return TypeExpr::new(TypeExprKind::Error, tok.span);
                }

                if self.check_kind(&TokenKind::RBracket) {
                    let close = self.advance();
                    let span = tok.span.join(close.span);
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1004_INVALID_TYPE_ANNOTATION,
                            "`list` requiere exactamente un argumento de tipo",
                        )
                        .with_label(span, "anotación `list[]` vacía no válida"),
                    );
                    return TypeExpr::new(TypeExprKind::Error, span);
                }

                let elem = self.parse_type_expr();
                if self.eat_kind(&TokenKind::Comma) {
                    let extra_span = self.current_span();
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1004_INVALID_TYPE_ANNOTATION,
                            "`list` solo admite un tipo de elemento; usa `tuple[...]` para varios",
                        )
                        .with_label(extra_span, "argumento de tipo adicional no válido"),
                    );
                    while !self.check_kind(&TokenKind::RBracket)
                        && !self.check_kind(&TokenKind::Newline)
                        && !self.at_eof()
                    {
                        self.advance();
                    }
                }

                let close_span =
                    self.expect_kind(&TokenKind::RBracket, "se esperaba `]` al cerrar `list[T]`");
                TypeExpr::new(
                    TypeExprKind::List(Box::new(elem)),
                    tok.span.join(close_span),
                )
            }
            TokenKind::Name(ref name) if name == "tuple" => {
                self.advance();
                if !self.eat_kind(&TokenKind::LBracket) {
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1004_INVALID_TYPE_ANNOTATION,
                            "`tuple` requiere corchetes con los tipos de sus elementos",
                        )
                        .with_label(tok.span, "por ejemplo `tuple[int, str]` o `tuple[]`"),
                    );
                    return TypeExpr::new(TypeExprKind::Error, tok.span);
                }

                let mut elements = Vec::new();
                while !self.check_kind(&TokenKind::RBracket)
                    && !self.check_kind(&TokenKind::Newline)
                    && !self.at_eof()
                {
                    elements.push(self.parse_type_expr());
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }

                let close_span = self.expect_kind(
                    &TokenKind::RBracket,
                    "se esperaba `]` al cerrar `tuple[...]`",
                );
                TypeExpr::new(TypeExprKind::Tuple(elements), tok.span.join(close_span))
            }
            TokenKind::Name(name) => {
                self.advance();
                let first = Ident::new(name, tok.span);
                if self.check_kind(&TokenKind::Dot) {
                    let mut segments = vec![first];
                    let mut last_span = tok.span;
                    while self.eat_kind(&TokenKind::Dot) {
                        if let Some(seg) = self
                            .expect_ident("se esperaba un nombre de tipo o módulo después de `.`")
                        {
                            last_span = seg.span;
                            segments.push(seg);
                        } else {
                            return TypeExpr::new(
                                TypeExprKind::Error,
                                tok.span.join(self.current_span()),
                            );
                        }
                    }
                    TypeExpr::new(TypeExprKind::Qualified(segments), tok.span.join(last_span))
                } else {
                    TypeExpr::new(TypeExprKind::Named(first), tok.span)
                }
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1004_INVALID_TYPE_ANNOTATION,
                        format!("anotación de tipo no válida antes de {}", tok.kind),
                    )
                    .with_label(
                        tok.span,
                        "se esperaba un nombre de tipo como `int`, `str` o `list[T]`",
                    ),
                );
                if !self.at_simple_stmt_end()
                    && !self.check_kind(&TokenKind::Eq)
                    && !self.check_kind(&TokenKind::Colon)
                    && !self.check_kind(&TokenKind::RParen)
                    && !self.check_kind(&TokenKind::RBracket)
                {
                    self.advance();
                }
                TypeExpr::new(TypeExprKind::Error, tok.span)
            }
        }
    }

    /// Counts one composed expression node and reports `E1007` once when the
    /// per-statement budget is exhausted. Returns `false` when callers must stop
    /// extending the expression (returning an error node instead of a deep tree).
    fn note_expr_node(&mut self, span: Span) -> bool {
        self.expr_nodes += 1;
        if self.expr_nodes <= MAX_EXPR_NODES {
            return true;
        }
        if !self.expr_budget_reported {
            self.expr_budget_reported = true;
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    format!(
                        "la expresión es demasiado grande o está anidada en exceso (máximo {MAX_EXPR_NODES} operaciones por instrucción)"
                    ),
                )
                .with_label(span, "divide la expresión en varias asignaciones"),
            );
        }
        false
    }

    fn parse_expression(&mut self) -> Expr {
        if self.nesting_depth >= MAX_NESTING_DEPTH {
            let span = self.current_span();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    format!(
                        "anidamiento de expresiones demasiado profundo (máximo {MAX_NESTING_DEPTH} niveles)"
                    ),
                )
                .with_label(span, "simplifica la expresión"),
            );
            // Guarantee forward progress so callers cannot loop on an error node.
            let tok = self.advance();
            return Expr::new(ExprKind::Error, span.join(tok.span));
        }
        self.nesting_depth += 1;
        let expr = self.parse_expression_inner();
        self.nesting_depth -= 1;
        expr
    }

    fn parse_expression_inner(&mut self) -> Expr {
        let expr = self.parse_or();

        // Catch unsupported conditional expression `a if cond else b`
        if self.check_keyword(Keyword::If) {
            let if_tok = self.advance();
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "la expresión condicional `a if c else b` no está admitida en Pyzen 0.1",
                )
                .with_label(if_tok.span, "usa una instrucción `if` / `else`"),
            );
            let _ = self.parse_or();
            if self.eat_keyword(Keyword::Else) {
                let end = self.parse_expression();
                return Expr::new(ExprKind::Error, expr.span.join(end.span));
            }
            return Expr::new(ExprKind::Error, expr.span.join(if_tok.span));
        }

        expr
    }

    fn parse_or(&mut self) -> Expr {
        let mut left = self.parse_and();
        while self.eat_keyword(Keyword::Or) {
            let right = self.parse_and();
            let span = left.span.join(right.span);
            if !self.note_expr_node(span) {
                return Expr::new(ExprKind::Error, span);
            }
            left = Expr::new(
                ExprKind::BoolOp {
                    left: Box::new(left),
                    op: BoolOp::Or,
                    right: Box::new(right),
                },
                span,
            );
        }
        left
    }

    fn parse_and(&mut self) -> Expr {
        let mut left = self.parse_not();
        while self.eat_keyword(Keyword::And) {
            let right = self.parse_not();
            let span = left.span.join(right.span);
            if !self.note_expr_node(span) {
                return Expr::new(ExprKind::Error, span);
            }
            left = Expr::new(
                ExprKind::BoolOp {
                    left: Box::new(left),
                    op: BoolOp::And,
                    right: Box::new(right),
                },
                span,
            );
        }
        left
    }

    fn parse_not(&mut self) -> Expr {
        let mut not_spans = Vec::new();
        while self.check_keyword(Keyword::Not) {
            let not_tok = self.advance();
            if self.check_keyword(Keyword::In) {
                let in_tok = self.advance();
                let span = not_tok.span.join(in_tok.span);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        "el operador `not in` no está admitido en Pyzen 0.1",
                    )
                    .with_label(span, "operador no admitido"),
                );
                let rhs = self.parse_additive();
                return Expr::new(ExprKind::Error, span.join(rhs.span));
            }
            if !self.note_expr_node(not_tok.span) {
                return Expr::new(ExprKind::Error, not_tok.span);
            }
            not_spans.push(not_tok.span);
        }

        let mut expr = self.parse_comparison();
        for not_span in not_spans.into_iter().rev() {
            let span = not_span.join(expr.span);
            expr = Expr::new(
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(expr),
                },
                span,
            );
        }
        expr
    }

    fn parse_comparison(&mut self) -> Expr {
        let left = self.parse_additive();

        if self.check_keyword(Keyword::In) || self.check_reserved(ReservedKeyword::Is) {
            let op_tok = self.advance();
            let mut op_span = op_tok.span;
            if self.check_keyword(Keyword::Not) {
                let not_tok = self.advance();
                op_span = op_span.join(not_tok.span);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1007_UNSUPPORTED_FEATURE,
                    "los operadores `in` e `is` no están admitidos en expresiones en Pyzen 0.1",
                )
                .with_label(op_span, "operador no admitido"),
            );
            let right = self.parse_additive();
            return Expr::new(ExprKind::Error, left.span.join(right.span));
        }

        let Some(op) = self.match_cmp_op() else {
            return left;
        };

        let right = self.parse_additive();
        let mut full_span = left.span.join(right.span);

        if self.peek_cmp_op().is_some() {
            let chain_tok = self.current().clone();
            while self.match_cmp_op().is_some() {
                let extra = self.parse_additive();
                full_span = full_span.join(extra.span);
            }
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1003_INVALID_SYNTAX,
                    "las comparaciones encadenadas no están admitidas en Pyzen 0.1",
                )
                .with_label(chain_tok.span, "encadenamiento de comparación no válido")
                .with_help("separa las comparaciones con `and`, por ejemplo `a < b and b < c`"),
            );
            return Expr::new(ExprKind::Error, full_span);
        }

        Expr::new(
            ExprKind::Compare {
                left: Box::new(left),
                op,
                right: Box::new(right),
            },
            full_span,
        )
    }

    fn parse_additive(&mut self) -> Expr {
        let mut left = self.parse_multiplicative();
        loop {
            let op = match self.current_kind() {
                TokenKind::Plus => BinaryOp::Add,
                TokenKind::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplicative();
            let span = left.span.join(right.span);
            if !self.note_expr_node(span) {
                return Expr::new(ExprKind::Error, span);
            }
            left = Expr::new(
                ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            );
        }
        left
    }

    fn parse_multiplicative(&mut self) -> Expr {
        let mut left = self.parse_unary();
        loop {
            if let TokenKind::UnsupportedPunct("**") = *self.current_kind() {
                let op_tok = self.advance();
                let right = self.parse_unary();
                let span = left.span.join(right.span);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        "el operador de exponenciación `**` no está admitido en Pyzen 0.1",
                    )
                    .with_label(op_tok.span, "operador no admitido"),
                );
                left = Expr::new(ExprKind::Error, span);
                continue;
            }

            let op = match self.current_kind() {
                TokenKind::Star => BinaryOp::Mul,
                TokenKind::Slash => BinaryOp::Div,
                TokenKind::DoubleSlash => BinaryOp::FloorDiv,
                TokenKind::Percent => BinaryOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_unary();
            let span = left.span.join(right.span);
            if !self.note_expr_node(span) {
                return Expr::new(ExprKind::Error, span);
            }
            left = Expr::new(
                ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            );
        }
        left
    }

    fn parse_unary(&mut self) -> Expr {
        let mut ops: Vec<(UnaryOp, Span)> = Vec::new();
        let mut had_error = false;
        loop {
            match self.current_kind() {
                TokenKind::Plus => {
                    let op_tok = self.advance();
                    if !self.note_expr_node(op_tok.span) {
                        return Expr::new(ExprKind::Error, op_tok.span);
                    }
                    ops.push((UnaryOp::Pos, op_tok.span));
                }
                TokenKind::Minus => {
                    let op_tok = self.advance();
                    if !self.note_expr_node(op_tok.span) {
                        return Expr::new(ExprKind::Error, op_tok.span);
                    }
                    ops.push((UnaryOp::Neg, op_tok.span));
                }
                TokenKind::UnsupportedPunct("~") => {
                    let op_tok = self.advance();
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1007_UNSUPPORTED_FEATURE,
                            "el operador bit a bit `~` no está admitido en Pyzen 0.1",
                        )
                        .with_label(op_tok.span, "operador no admitido"),
                    );
                    had_error = true;
                }
                _ => break,
            }
        }

        let mut expr = self.parse_postfix();
        for (op, op_span) in ops.into_iter().rev() {
            let span = op_span.join(expr.span);
            expr = Expr::new(
                ExprKind::Unary {
                    op,
                    operand: Box::new(expr),
                },
                span,
            );
        }
        if had_error {
            Expr::new(ExprKind::Error, expr.span)
        } else {
            expr
        }
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();

        loop {
            if !self.note_expr_node(expr.span) {
                return Expr::new(ExprKind::Error, expr.span);
            }
            if self.eat_kind(&TokenKind::LBracket) {
                if self.check_kind(&TokenKind::Colon) {
                    let colon_span = self.current_span();
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1007_UNSUPPORTED_FEATURE,
                            "los slices `a[i:j]` no están admitidos en Pyzen 0.1",
                        )
                        .with_label(colon_span, "slice no admitido"),
                    );
                    self.skip_until_closing(&TokenKind::RBracket);
                    let close_span = self.expect_kind(&TokenKind::RBracket, "se esperaba `]`");
                    expr = Expr::new(ExprKind::Error, expr.span.join(close_span));
                    continue;
                }

                let index = self.parse_expression();
                if self.check_kind(&TokenKind::Colon) {
                    let colon_span = self.current_span();
                    self.diagnostics.push(
                        Diagnostic::error(
                            codes::E1007_UNSUPPORTED_FEATURE,
                            "los slices `a[i:j]` no están admitidos en Pyzen 0.1",
                        )
                        .with_label(colon_span, "slice no admitido"),
                    );
                    self.skip_until_closing(&TokenKind::RBracket);
                    let close_span = self.expect_kind(&TokenKind::RBracket, "se esperaba `]`");
                    expr = Expr::new(ExprKind::Error, expr.span.join(close_span));
                    continue;
                }

                let close_span = self.expect_kind(
                    &TokenKind::RBracket,
                    "se esperaba `]` al cerrar la indexación",
                );
                let span = expr.span.join(close_span);
                expr = Expr::new(
                    ExprKind::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                    },
                    span,
                );
                continue;
            }

            if self.check_kind(&TokenKind::Dot) {
                let dot_tok = self.advance();
                let Some(member) =
                    self.expect_ident("se esperaba un nombre de atributo o función después de `.`")
                else {
                    expr = Expr::new(ExprKind::Error, expr.span.join(dot_tok.span));
                    continue;
                };
                if self.eat_kind(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    while !self.check_kind(&TokenKind::RParen) && !self.at_eof() {
                        args.push(self.parse_expression());
                        if !self.eat_kind(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let close_span = self.expect_kind(
                        &TokenKind::RParen,
                        "se esperaba `)` al cerrar la llamada calificada",
                    );
                    let span = expr.span.join(close_span);
                    expr = Expr::new(
                        ExprKind::MethodCall {
                            object: Box::new(expr),
                            method: member,
                            args,
                        },
                        span,
                    );
                } else {
                    let span = expr.span.join(member.span);
                    expr = Expr::new(
                        ExprKind::Attr {
                            object: Box::new(expr),
                            attr: member,
                        },
                        span,
                    );
                }
                continue;
            }

            if self.check_kind(&TokenKind::LParen) {
                let paren_tok = self.advance();
                self.skip_until_closing(&TokenKind::RParen);
                let close_span = self.expect_kind(&TokenKind::RParen, "se esperaba `)`");
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        "las llamadas sobre expresiones arbitrarias no están admitidas; las funciones no son valores en Pyzen 0.1",
                    )
                    .with_label(paren_tok.span.join(close_span), "llamada indirecta no admitida"),
                );
                expr = Expr::new(ExprKind::Error, expr.span.join(close_span));
                continue;
            }

            if let TokenKind::UnsupportedPunct(op) = *self.current_kind()
                && matches!(op, "&" | "|" | "^" | "<<" | ">>" | "@" | ":=")
            {
                let op_tok = self.advance();
                let rhs = self.parse_unary();
                let span = expr.span.join(rhs.span);
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1007_UNSUPPORTED_FEATURE,
                        format!("el operador `{op}` no está admitido en Pyzen 0.1"),
                    )
                    .with_label(op_tok.span, "operador no admitido"),
                );
                expr = Expr::new(ExprKind::Error, span);
                continue;
            }

            break;
        }

        expr
    }

    fn parse_primary(&mut self) -> Expr {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Int(v) => {
                self.advance();
                Expr::new(ExprKind::Int(v), tok.span)
            }
            TokenKind::Float(v) => {
                self.advance();
                Expr::new(ExprKind::Float(v), tok.span)
            }
            TokenKind::String(s) => {
                self.advance();
                Expr::new(ExprKind::Str(s), tok.span)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.advance();
                Expr::new(ExprKind::Bool(true), tok.span)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.advance();
                Expr::new(ExprKind::Bool(false), tok.span)
            }
            TokenKind::Keyword(Keyword::None) => {
                self.advance();
                Expr::new(ExprKind::None, tok.span)
            }
            TokenKind::Name(name) => {
                self.advance();
                let callee = Ident::new(name, tok.span);
                if self.eat_kind(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    while !self.check_kind(&TokenKind::RParen) && !self.at_eof() {
                        args.push(self.parse_expression());
                        if !self.eat_kind(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let close_span = self.expect_kind(
                        &TokenKind::RParen,
                        "se esperaba `)` al cerrar la llamada a función",
                    );
                    Expr::new(ExprKind::Call { callee, args }, tok.span.join(close_span))
                } else {
                    Expr::new(ExprKind::Name(callee), tok.span)
                }
            }
            TokenKind::LParen => {
                self.advance();
                if self.check_kind(&TokenKind::RParen) {
                    let close = self.advance();
                    return Expr::new(ExprKind::Tuple(Vec::new()), tok.span.join(close.span));
                }

                let first = self.parse_expression();
                if self.eat_kind(&TokenKind::Comma) {
                    let mut items = vec![first];
                    while !self.check_kind(&TokenKind::RParen) && !self.at_eof() {
                        items.push(self.parse_expression());
                        if !self.eat_kind(&TokenKind::Comma) {
                            break;
                        }
                    }
                    let close_span =
                        self.expect_kind(&TokenKind::RParen, "se esperaba `)` al cerrar la tupla");
                    Expr::new(ExprKind::Tuple(items), tok.span.join(close_span))
                } else {
                    let close_span = self.expect_kind(
                        &TokenKind::RParen,
                        "se esperaba `)` al cerrar el paréntesis",
                    );
                    Expr::new(ExprKind::Paren(Box::new(first)), tok.span.join(close_span))
                }
            }
            TokenKind::LBracket => {
                self.advance();
                let mut items = Vec::new();
                while !self.check_kind(&TokenKind::RBracket) && !self.at_eof() {
                    let item = self.parse_expression();
                    if self.check_keyword(Keyword::For) {
                        let for_tok = self.advance();
                        self.diagnostics.push(
                            Diagnostic::error(
                                codes::E1007_UNSUPPORTED_FEATURE,
                                "las comprensiones de listas no están admitidas en Pyzen 0.1",
                            )
                            .with_label(for_tok.span, "comprensión de lista no admitida"),
                        );
                        self.skip_until_closing(&TokenKind::RBracket);
                        let close_span = self.expect_kind(&TokenKind::RBracket, "se esperaba `]`");
                        return Expr::new(ExprKind::Error, tok.span.join(close_span));
                    }
                    items.push(item);
                    if !self.eat_kind(&TokenKind::Comma) {
                        break;
                    }
                }
                let close_span =
                    self.expect_kind(&TokenKind::RBracket, "se esperaba `]` al cerrar la lista");
                Expr::new(ExprKind::List(items), tok.span.join(close_span))
            }
            TokenKind::Reserved(kw) => {
                self.advance();
                self.report_unsupported_keyword(kw, tok.span);
                Expr::new(ExprKind::Error, tok.span)
            }
            TokenKind::UnsupportedPunct(op) => {
                self.advance();
                let msg = if op == "{" {
                    "los diccionarios y conjuntos `{...}` no están admitidos en Pyzen 0.1"
                        .to_owned()
                } else {
                    format!("el símbolo `{op}` no está admitido en Pyzen 0.1")
                };
                self.diagnostics.push(
                    Diagnostic::error(codes::E1007_UNSUPPORTED_FEATURE, msg)
                        .with_label(tok.span, "construcción no admitida"),
                );
                if op == "{" {
                    self.skip_until_closing(&TokenKind::UnsupportedPunct("}"));
                    let _ = self.eat_kind(&TokenKind::UnsupportedPunct("}"));
                }
                Expr::new(ExprKind::Error, tok.span)
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(
                        codes::E1001_UNEXPECTED_TOKEN,
                        format!("se esperaba una expresión, pero se encontró {}", tok.kind),
                    )
                    .with_label(tok.span, "token inesperado en expresión"),
                );
                if !matches!(
                    tok.kind,
                    TokenKind::Newline
                        | TokenKind::Dedent
                        | TokenKind::Eof
                        | TokenKind::RParen
                        | TokenKind::RBracket
                ) {
                    self.advance();
                }
                Expr::new(ExprKind::Error, tok.span)
            }
        }
    }

    fn report_unsupported_keyword(&mut self, kw: ReservedKeyword, span: Span) {
        self.diagnostics.push(
            Diagnostic::error(
                codes::E1007_UNSUPPORTED_FEATURE,
                format!(
                    "la construcción `{}` no está admitida en Pyzen 0.1",
                    kw.as_str()
                ),
            )
            .with_label(span, "palabra clave reservada para una versión futura"),
        );
    }

    fn finish_simple_stmt(&mut self) {
        if self.eat_kind(&TokenKind::Newline)
            || self.at_eof()
            || self.check_kind(&TokenKind::Dedent)
        {
            return;
        }

        let tok = self.current().clone();
        if tok.kind == TokenKind::Semicolon {
            self.diagnostics.push(
                Diagnostic::error(
                    codes::E1001_UNEXPECTED_TOKEN,
                    "no se admite `;` para separar instrucciones",
                )
                .with_label(tok.span, "escribe cada instrucción en su propia línea"),
            );
            self.synchronize_line();
            return;
        }

        self.diagnostics.push(
            Diagnostic::error(
                codes::E1001_UNEXPECTED_TOKEN,
                format!("token inesperado {} al final de la instrucción", tok.kind),
            )
            .with_label(tok.span, "se esperaba un salto de línea"),
        );
        self.synchronize_line();
    }

    fn synchronize_line(&mut self) {
        while !self.at_eof()
            && !self.check_kind(&TokenKind::Newline)
            && !self.check_kind(&TokenKind::Dedent)
        {
            self.advance();
        }
        let _ = self.eat_kind(&TokenKind::Newline);
    }

    fn skip_line_and_optional_block(&mut self) {
        while !self.at_eof()
            && !self.check_kind(&TokenKind::Newline)
            && !self.check_kind(&TokenKind::Dedent)
        {
            self.advance();
        }
        let _ = self.eat_kind(&TokenKind::Newline);
        if self.eat_kind(&TokenKind::Indent) {
            self.skip_indented_region_after_indent();
        }
    }

    fn skip_indented_region_after_indent(&mut self) {
        let mut depth = 1usize;
        while !self.at_eof() && depth > 0 {
            match self.current_kind() {
                TokenKind::Indent => {
                    depth += 1;
                    self.advance();
                }
                TokenKind::Dedent => {
                    depth -= 1;
                    self.advance();
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn skip_until_closing(&mut self, closing: &TokenKind) {
        let mut nested = 0usize;
        while !self.at_eof() {
            let kind = self.current_kind();
            if kind == closing && nested == 0 {
                break;
            }
            match kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::UnsupportedPunct("{") => {
                    nested += 1;
                }
                TokenKind::RParen | TokenKind::RBracket | TokenKind::UnsupportedPunct("}") => {
                    nested = nested.saturating_sub(1);
                }
                _ => {}
            }
            self.advance();
        }
    }

    fn peek_cmp_op(&self) -> Option<CmpOp> {
        match self.current_kind() {
            TokenKind::EqEq => Some(CmpOp::Eq),
            TokenKind::NotEq => Some(CmpOp::NotEq),
            TokenKind::Lt => Some(CmpOp::Lt),
            TokenKind::LtEq => Some(CmpOp::LtEq),
            TokenKind::Gt => Some(CmpOp::Gt),
            TokenKind::GtEq => Some(CmpOp::GtEq),
            _ => None,
        }
    }

    fn match_cmp_op(&mut self) -> Option<CmpOp> {
        let op = self.peek_cmp_op()?;
        self.advance();
        Some(op)
    }

    fn expect_ident(&mut self, message: &str) -> Option<Ident> {
        let tok = self.current().clone();
        match tok.kind {
            TokenKind::Name(name) => {
                self.advance();
                Some(Ident::new(name, tok.span))
            }
            _ => {
                self.diagnostics.push(
                    Diagnostic::error(codes::E1002_EXPECTED_TOKEN, message)
                        .with_label(tok.span, format!("se encontró {}", tok.kind)),
                );
                None
            }
        }
    }

    fn expect_kind(&mut self, expected: &TokenKind, message: &str) -> Span {
        if self.current_kind() == expected {
            return self.advance().span;
        }

        let tok = self.current().clone();
        self.diagnostics.push(
            Diagnostic::error(codes::E1002_EXPECTED_TOKEN, message).with_label(
                tok.span,
                format!("se esperaba {expected}, se encontró {}", tok.kind),
            ),
        );
        tok.span
    }

    fn at_simple_stmt_end(&self) -> bool {
        matches!(
            self.current_kind(),
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::Dedent | TokenKind::Eof
        )
    }

    fn check_kind(&self, expected: &TokenKind) -> bool {
        self.current_kind() == expected
    }

    fn eat_kind(&mut self, expected: &TokenKind) -> bool {
        if self.check_kind(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_keyword(&self, kw: Keyword) -> bool {
        matches!(self.current_kind(), TokenKind::Keyword(k) if *k == kw)
    }

    fn eat_keyword(&mut self, kw: Keyword) -> bool {
        if self.check_keyword(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_reserved(&self, kw: ReservedKeyword) -> bool {
        matches!(self.current_kind(), TokenKind::Reserved(k) if *k == kw)
    }

    fn eat_reserved(&mut self, kw: ReservedKeyword) -> bool {
        if self.check_reserved(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at_eof(&self) -> bool {
        matches!(self.current_kind(), TokenKind::Eof)
    }

    fn current(&self) -> &Token {
        static EOF_FALLBACK: Token = Token::new(TokenKind::Eof, Span::empty(0));
        self.tokens
            .get(self.cursor)
            .or_else(|| self.tokens.last())
            .unwrap_or(&EOF_FALLBACK)
    }

    fn current_kind(&self) -> &TokenKind {
        &self.current().kind
    }

    fn current_span(&self) -> Span {
        self.current().span
    }

    fn peek_kind(&self, offset: usize) -> &TokenKind {
        static EOF_KIND: TokenKind = TokenKind::Eof;
        self.tokens
            .get(self.cursor + offset)
            .or_else(|| self.tokens.last())
            .map_or(&EOF_KIND, |t| &t.kind)
    }

    fn advance(&mut self) -> Token {
        let tok = self.current().clone();
        if self.cursor + 1 < self.tokens.len() {
            self.cursor += 1;
        }
        tok
    }
}
