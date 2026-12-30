//! Recursive-descent + Pratt parser with constant folding for ReShell.

use super::ast::*;
use super::lexer::{InterpPart, Token, TokenKind, tokenize};
use super::value::ReshError;

pub fn parse_program(src: &str) -> Result<Vec<Stmt>, ReshError> {
    let tokens = tokenize(src)?;
    let mut parser = Parser {
        src,
        tokens,
        pos: 0,
    };
    let mut stmts = Vec::new();
    while !parser.at(&TokenKind::Eof) {
        if parser.eat(&TokenKind::Semi) {
            continue;
        }
        stmts.push(parser.parse_stmt()?);
    }
    Ok(stmts.into_iter().map(fold_stmt).collect())
}

pub fn parse_expr_str(src: &str) -> Result<Expr, ReshError> {
    let tokens = tokenize(src)?;
    let mut parser = Parser {
        src,
        tokens,
        pos: 0,
    };
    let expr = parser.parse_expr(0)?;
    if !parser.at(&TokenKind::Eof) {
        let tok = parser.peek();
        return Err(ReshError::at(
            "unexpected trailing token in expression",
            tok.line,
            tok.col,
        ));
    }
    Ok(fold_expr(expr))
}

pub fn parse_interp_template_expr(src: &str) -> Result<Expr, ReshError> {
    let parts = super::lexer::tokenize_interp_template(src)?;
    build_interp_expr_from_parts(1, 1, parts)
}

fn build_interp_expr_from_parts(
    line: u32,
    col: u32,
    parts: Vec<InterpPart>,
) -> Result<Expr, ReshError> {
    if parts.len() == 1
        && let InterpPart::Literal(s) = &parts[0]
    {
        return Ok(Expr {
            line,
            col,
            kind: ExprKind::String(s.clone()),
        });
    }
    let mut nodes = Vec::with_capacity(parts.len());
    for part in parts {
        match part {
            InterpPart::Literal(s) => nodes.push(InterpNode::Literal(s)),
            InterpPart::Var(v) => nodes.push(InterpNode::Expr {
                expr: Expr {
                    line,
                    col,
                    kind: ExprKind::DollarVar(v),
                },
                fmt: None,
            }),
            InterpPart::Expr { src, fmt } => {
                let expr = parse_expr_str(&src)?;
                nodes.push(InterpNode::Expr { expr, fmt });
            }
            InterpPart::CmdCapture(cmd) => nodes.push(InterpNode::CmdCapture(cmd)),
        }
    }
    Ok(Expr {
        line,
        col,
        kind: ExprKind::InterpString(nodes),
    })
}

struct Parser<'a> {
    src: &'a str,
    tokens: Vec<Token>,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_next(&self) -> &Token {
        &self.tokens[(self.pos + 1).min(self.tokens.len() - 1)]
    }

    fn at(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn expect(&mut self, kind: &TokenKind, msg: &str) -> Result<Token, ReshError> {
        if self.at(kind) {
            Ok(self.advance())
        } else {
            let t = self.peek();
            Err(ReshError::at(msg, t.line, t.col))
        }
    }

    fn parse_stmt(&mut self) -> Result<Stmt, ReshError> {
        let tok = self.peek().clone();
        let kind = match &tok.kind {
            TokenKind::Var => {
                self.advance();
                self.parse_var_decl(VarScope::Local)?
            }
            TokenKind::Const => {
                self.advance();
                self.parse_var_decl(VarScope::Const)?
            }
            TokenKind::Public => {
                self.advance();
                self.parse_var_decl(VarScope::Public)?
            }
            TokenKind::Define => {
                self.advance();
                self.parse_define()?
            }
            TokenKind::If => {
                self.advance();
                self.parse_if()?
            }
            TokenKind::While => {
                self.advance();
                self.parse_while()?
            }
            TokenKind::For => {
                self.advance();
                self.parse_for()?
            }
            TokenKind::Match => {
                self.advance();
                self.parse_match()?
            }
            TokenKind::Try => {
                self.advance();
                self.parse_try()?
            }
            TokenKind::Return => {
                self.advance();
                let expr = if self.at(&TokenKind::Semi) || self.at(&TokenKind::RBrace) {
                    None
                } else {
                    Some(self.parse_expr(0)?)
                };
                self.eat(&TokenKind::Semi);
                StmtKind::Return(expr)
            }
            TokenKind::Break => {
                self.advance();
                self.eat(&TokenKind::Semi);
                StmtKind::Break
            }
            TokenKind::Continue => {
                self.advance();
                self.eat(&TokenKind::Semi);
                StmtKind::Continue
            }
            TokenKind::LBrace => StmtKind::Block(self.parse_block()?),
            _ => {
                if self.looks_like_shell_stmt() {
                    let cmd = self.consume_shell_command(false)?;
                    return Ok(Stmt {
                        line: tok.line,
                        col: tok.col,
                        kind: StmtKind::ShellCmd(cmd),
                    });
                }
                let expr = self.parse_expr(0)?;
                self.eat(&TokenKind::Semi);
                StmtKind::Expr(expr)
            }
        };
        Ok(Stmt {
            line: tok.line,
            col: tok.col,
            kind,
        })
    }

    fn looks_like_shell_stmt(&self) -> bool {
        let first = self.peek();
        let second = self.peek_next();
        match (&first.kind, &second.kind) {
            // `+zoom ...` or `+fire; +jump`
            (TokenKind::Plus, TokenKind::Ident(_)) => true,
            (TokenKind::Ident(_), next) => !matches!(
                next,
                TokenKind::LParen
                    | TokenKind::Dot
                    | TokenKind::LBracket
                    | TokenKind::Assign
                    | TokenKind::PlusAssign
                    | TokenKind::MinusAssign
                    | TokenKind::StarAssign
                    | TokenKind::SlashAssign
                    | TokenKind::FloorDivAssign
                    | TokenKind::PercentAssign
                    | TokenKind::PowAssign
                    | TokenKind::BitAndAssign
                    | TokenKind::BitOrAssign
                    | TokenKind::BitXorAssign
                    | TokenKind::ShlAssign
                    | TokenKind::ShrAssign
                    | TokenKind::UShrAssign
                    | TokenKind::PlusPlus
                    | TokenKind::MinusMinus
                    | TokenKind::Semi
                    | TokenKind::RBrace
                    | TokenKind::Eof
            ),
            _ => false,
        }
    }

    fn consume_shell_command(&mut self, stop_on_comma: bool) -> Result<String, ReshError> {
        let start = self.peek().start;
        let bytes = self.src.as_bytes();
        let mut i = start;
        let mut paren = 0i32;
        let mut brace = 0i32;
        let mut in_quote: Option<u8> = None;
        let mut end = bytes.len();

        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = in_quote {
                if b == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if b == q {
                    in_quote = None;
                }
                i += 1;
                continue;
            }
            match b {
                b'\'' | b'"' | b'`' => in_quote = Some(b),
                b'(' => paren += 1,
                b')' if paren > 0 => paren -= 1,
                b'{' => brace += 1,
                b'}' => {
                    if brace == 0 && paren == 0 {
                        end = i;
                        break;
                    }
                    brace -= 1;
                }
                b';' if paren == 0 && brace == 0 => {
                    end = i;
                    i += 1;
                    break;
                }
                b',' if stop_on_comma && paren == 0 && brace == 0 => {
                    end = i;
                    break;
                }
                b'\n' if paren == 0 && brace == 0 => {
                    end = i;
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        let cmd = self.src[start..end].trim().to_owned();
        while self.pos < self.tokens.len() - 1 && self.tokens[self.pos].start < i {
            self.pos += 1;
        }
        Ok(cmd)
    }

    fn parse_var_decl(&mut self, scope: VarScope) -> Result<StmtKind, ReshError> {
        let name = self.expect_ident("expected variable name")?;
        self.expect(&TokenKind::Assign, "expected '=' in declaration")?;
        let init = self.parse_expr(0)?;
        self.eat(&TokenKind::Semi);
        Ok(StmtKind::VarDecl { scope, name, init })
    }

    fn parse_define(&mut self) -> Result<StmtKind, ReshError> {
        let is_stroke = self.eat(&TokenKind::Plus);
        let name = self.expect_ident("expected function name after 'define'")?;
        let params = if self.eat(&TokenKind::LParen) {
            self.parse_params()?
        } else {
            Vec::new()
        };
        let body = if self.eat(&TokenKind::FatArrow) {
            if self.looks_like_shell_stmt() {
                let tok = self.peek().clone();
                let cmd = self.consume_shell_command(false)?;
                vec![Stmt {
                    line: tok.line,
                    col: tok.col,
                    kind: StmtKind::ShellCmd(cmd),
                }]
            } else {
                let expr = self.parse_expr(0)?;
                self.eat(&TokenKind::Semi);
                vec![Stmt {
                    line: expr.line,
                    col: expr.col,
                    kind: StmtKind::Return(Some(expr)),
                }]
            }
        } else {
            self.parse_block()?
        };
        Ok(StmtKind::Define {
            name,
            is_stroke,
            params,
            body,
        })
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, ReshError> {
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) {
            let is_rest = self.eat(&TokenKind::DotDotDot);
            let name = self.expect_ident("expected parameter name")?;
            let default = if !is_rest && self.eat(&TokenKind::Assign) {
                Some(self.parse_expr(0)?)
            } else {
                None
            };
            params.push(Param {
                name,
                default,
                is_rest,
            });
            if is_rest || !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RParen, "expected ')' after parameter list")?;
        Ok(params)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, ReshError> {
        self.expect(&TokenKind::LBrace, "expected '{'")?;
        let mut stmts = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            if self.eat(&TokenKind::Semi) {
                continue;
            }
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&TokenKind::RBrace, "expected '}'")?;
        Ok(stmts)
    }

    fn parse_if(&mut self) -> Result<StmtKind, ReshError> {
        self.expect(&TokenKind::LParen, "expected '(' after 'if'")?;
        let cond = self.parse_expr(0)?;
        self.expect(&TokenKind::RParen, "expected ')' after condition")?;
        let then_branch = self.parse_block()?;
        let else_branch = if self.eat(&TokenKind::Else) {
            if self.at(&TokenKind::If) {
                let tok = self.advance();
                vec![Stmt {
                    line: tok.line,
                    col: tok.col,
                    kind: self.parse_if()?,
                }]
            } else {
                self.parse_block()?
            }
        } else {
            Vec::new()
        };
        Ok(StmtKind::If {
            cond,
            then_branch,
            else_branch,
        })
    }

    fn parse_while(&mut self) -> Result<StmtKind, ReshError> {
        self.expect(&TokenKind::LParen, "expected '(' after 'while'")?;
        let cond = self.parse_expr(0)?;
        self.expect(&TokenKind::RParen, "expected ')' after condition")?;
        let body = self.parse_block()?;
        Ok(StmtKind::While { cond, body })
    }

    fn parse_for(&mut self) -> Result<StmtKind, ReshError> {
        self.expect(&TokenKind::LParen, "expected '(' after 'for'")?;
        if let TokenKind::Ident(var_name) = self.peek().kind.clone()
            && matches!(self.peek_next().kind, TokenKind::In)
        {
            self.advance();
            self.advance();
            let iter = self.parse_expr(0)?;
            self.expect(&TokenKind::RParen, "expected ')' after for-in iterable")?;
            let body = self.parse_block()?;
            return Ok(StmtKind::ForIn {
                var_name,
                iter,
                body,
            });
        }

        let init = if self.eat(&TokenKind::Semi) {
            None
        } else {
            let tok = self.peek().clone();
            let s = if self.eat(&TokenKind::Var) {
                Stmt {
                    line: tok.line,
                    col: tok.col,
                    kind: self.parse_var_decl(VarScope::Local)?,
                }
            } else {
                let e = self.parse_expr(0)?;
                self.expect(&TokenKind::Semi, "expected ';' after for init")?;
                Stmt {
                    line: tok.line,
                    col: tok.col,
                    kind: StmtKind::Expr(e),
                }
            };
            Some(Box::new(s))
        };

        let cond = if self.at(&TokenKind::Semi) {
            None
        } else {
            Some(self.parse_expr(0)?)
        };
        self.expect(&TokenKind::Semi, "expected ';' after for condition")?;

        let step = if self.at(&TokenKind::RParen) {
            None
        } else {
            Some(self.parse_expr(0)?)
        };
        self.expect(&TokenKind::RParen, "expected ')' after for header")?;
        let body = self.parse_block()?;
        Ok(StmtKind::ForC {
            init,
            cond,
            step,
            body,
        })
    }

    fn parse_match(&mut self) -> Result<StmtKind, ReshError> {
        self.expect(&TokenKind::LParen, "expected '(' after 'match'")?;
        let expr = self.parse_expr(0)?;
        self.expect(&TokenKind::RParen, "expected ')' after match value")?;
        self.expect(&TokenKind::LBrace, "expected '{' in match")?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let pattern = self.parse_pattern()?;
            self.expect(&TokenKind::FatArrow, "expected '=>' in match arm")?;
            let body = if self.at(&TokenKind::LBrace) {
                self.parse_block()?
            } else if self.looks_like_shell_stmt() {
                let tok = self.peek().clone();
                let cmd = self.consume_shell_command(true)?;
                vec![Stmt {
                    line: tok.line,
                    col: tok.col,
                    kind: StmtKind::ShellCmd(cmd),
                }]
            } else {
                let e = self.parse_expr(0)?;
                vec![Stmt {
                    line: e.line,
                    col: e.col,
                    kind: StmtKind::Expr(e),
                }]
            };
            self.eat(&TokenKind::Comma);
            arms.push(MatchArm { pattern, body });
        }
        self.expect(&TokenKind::RBrace, "expected '}' closing match")?;
        Ok(StmtKind::Match { expr, arms })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, ReshError> {
        let mut items = vec![self.parse_single_pattern()?];
        while self.eat(&TokenKind::BitOr) {
            items.push(self.parse_single_pattern()?);
        }
        if items.len() == 1 {
            Ok(items.pop().unwrap())
        } else {
            Ok(Pattern::Or(items))
        }
    }

    fn parse_single_pattern(&mut self) -> Result<Pattern, ReshError> {
        if let TokenKind::Ident(s) = &self.peek().kind
            && s == "_"
        {
            self.advance();
            return Ok(Pattern::Wildcard);
        }
        let lit = self.parse_expr(6)?;
        Ok(Pattern::Literal(lit))
    }

    fn parse_try(&mut self) -> Result<StmtKind, ReshError> {
        let try_body = self.parse_block()?;
        self.expect(&TokenKind::Catch, "expected 'catch' after try block")?;
        self.expect(&TokenKind::LParen, "expected '(' after 'catch'")?;
        let err_name = self.expect_ident("expected catch error variable name")?;
        self.expect(&TokenKind::RParen, "expected ')' after catch variable")?;
        let catch_body = self.parse_block()?;
        Ok(StmtKind::TryCatch {
            try_body,
            err_name,
            catch_body,
        })
    }

    fn expect_ident(&mut self, msg: &str) -> Result<String, ReshError> {
        match &self.peek().kind {
            TokenKind::Ident(s) => {
                let name = s.clone();
                self.advance();
                Ok(name)
            }
            _ => {
                let t = self.peek();
                Err(ReshError::at(msg, t.line, t.col))
            }
        }
    }

    // Pratt parser with binding powers
    fn parse_expr(&mut self, min_bp: u8) -> Result<Expr, ReshError> {
        let mut lhs = self.parse_prefix()?;

        loop {
            let tok = self.peek().clone();
            if matches!(tok.kind, TokenKind::Semi | TokenKind::Eof | TokenKind::Comma | TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace | TokenKind::Colon) {
                break;
            }

            // Postfix call / field / index / slice / ++ / --
            if min_bp <= 15 {
                match &tok.kind {
                    TokenKind::LParen => {
                        self.advance();
                        let mut args = Vec::new();
                        while !self.at(&TokenKind::RParen) {
                            args.push(self.parse_expr(0)?);
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect(&TokenKind::RParen, "expected ')' after arguments")?;
                        lhs = Expr {
                            line: tok.line,
                            col: tok.col,
                            kind: ExprKind::Call {
                                callee: Box::new(lhs),
                                args,
                            },
                        };
                        continue;
                    }
                    TokenKind::Dot => {
                        self.advance();
                        let field = self.expect_ident("expected property name after '.'")?;
                        lhs = Expr {
                            line: tok.line,
                            col: tok.col,
                            kind: ExprKind::Prop {
                                object: Box::new(lhs),
                                field,
                            },
                        };
                        continue;
                    }
                    TokenKind::LBracket => {
                        lhs = self.parse_index_or_slice(lhs)?;
                        continue;
                    }
                    TokenKind::PlusPlus | TokenKind::MinusMinus => {
                        let inc = matches!(tok.kind, TokenKind::PlusPlus);
                        self.advance();
                        lhs = Expr {
                            line: tok.line,
                            col: tok.col,
                            kind: ExprKind::IncDec {
                                target: Box::new(lhs),
                                increment: inc,
                                prefix: false,
                            },
                        };
                        continue;
                    }
                    _ => {}
                }
            }

            // Assignment operators (right-associative, bp = 2)
            if let Some(assign_op) = token_to_assign_op(&tok.kind) {
                if 2 < min_bp {
                    break;
                }
                self.advance();
                let rhs = self.parse_expr(2)?;
                lhs = Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Assign {
                        target: Box::new(lhs),
                        op: assign_op,
                        value: Box::new(rhs),
                    },
                };
                continue;
            }

            // Ternary `? :` (bp = 3)
            if tok.kind == TokenKind::Question {
                if 3 < min_bp {
                    break;
                }
                self.advance();
                let then_expr = self.parse_expr(0)?;
                self.expect(&TokenKind::Colon, "expected ':' in ternary expression")?;
                let else_expr = self.parse_expr(3)?;
                lhs = Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Ternary {
                        cond: Box::new(lhs),
                        then_expr: Box::new(then_expr),
                        else_expr: Box::new(else_expr),
                    },
                };
                continue;
            }

            if let Some((op, l_bp, r_bp)) = token_to_binary_op(&tok.kind) {
                if l_bp < min_bp {
                    break;
                }
                self.advance();
                let rhs = self.parse_expr(r_bp)?;
                lhs = Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Binary {
                        op,
                        left: Box::new(lhs),
                        right: Box::new(rhs),
                    },
                };
                continue;
            }

            break;
        }

        Ok(lhs)
    }

    fn parse_prefix(&mut self) -> Result<Expr, ReshError> {
        let tok = self.peek().clone();
        match &tok.kind {
            TokenKind::Null => {
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Null,
                })
            }
            TokenKind::Bool(b) => {
                let b = *b;
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Bool(b),
                })
            }
            TokenKind::Int(n) => {
                let n = *n;
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Int(n),
                })
            }
            TokenKind::Float(f) => {
                let f = *f;
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Float(f),
                })
            }
            TokenKind::RawString(s) => {
                let s = s.clone();
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::String(s),
                })
            }
            TokenKind::InterpString(parts) => {
                let parts = parts.clone();
                self.advance();
                self.build_interp_expr(tok.line, tok.col, parts)
            }
            TokenKind::Ident(s) => {
                let s = s.clone();
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Ident(s),
                })
            }
            TokenKind::DollarVar(s) => {
                let s = s.clone();
                self.advance();
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::DollarVar(s),
                })
            }
            TokenKind::LBracket => self.parse_list_literal(),
            TokenKind::MapStart => self.parse_map_literal(),
            TokenKind::LParen => {
                if self.looks_like_lambda() {
                    return self.parse_lambda();
                }
                self.advance();
                let inner = self.parse_expr(0)?;
                self.expect(&TokenKind::RParen, "expected ')'")?;
                Ok(inner)
            }
            TokenKind::Minus | TokenKind::Bang | TokenKind::BitNot => {
                let op = match tok.kind {
                    TokenKind::Minus => UnaryOp::Neg,
                    TokenKind::Bang => UnaryOp::Not,
                    TokenKind::BitNot => UnaryOp::BitNot,
                    _ => unreachable!(),
                };
                self.advance();
                let expr = self.parse_expr(15)?;
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::Unary {
                        op,
                        expr: Box::new(expr),
                    },
                })
            }
            TokenKind::PlusPlus | TokenKind::MinusMinus => {
                let inc = matches!(tok.kind, TokenKind::PlusPlus);
                self.advance();
                let target = self.parse_expr(14)?;
                Ok(Expr {
                    line: tok.line,
                    col: tok.col,
                    kind: ExprKind::IncDec {
                        target: Box::new(target),
                        increment: inc,
                        prefix: true,
                    },
                })
            }
            _ => Err(ReshError::at(
                format!("unexpected token {:?}", tok.kind),
                tok.line,
                tok.col,
            )),
        }
    }

    fn build_interp_expr(
        &self,
        line: u32,
        col: u32,
        parts: Vec<InterpPart>,
    ) -> Result<Expr, ReshError> {
        build_interp_expr_from_parts(line, col, parts)
    }

    fn parse_list_literal(&mut self) -> Result<Expr, ReshError> {
        let tok = self.advance();
        let mut items = Vec::new();
        while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
            items.push(self.parse_expr(0)?);
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBracket, "expected ']'")?;
        Ok(Expr {
            line: tok.line,
            col: tok.col,
            kind: ExprKind::List(items),
        })
    }

    fn parse_map_literal(&mut self) -> Result<Expr, ReshError> {
        let tok = self.advance();
        let mut entries = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let key = match &self.peek().kind {
                TokenKind::Ident(s) | TokenKind::RawString(s) => {
                    let k = s.clone();
                    self.advance();
                    k
                }
                TokenKind::InterpString(parts) if parts.len() == 1 => {
                    if let InterpPart::Literal(s) = &parts[0] {
                        let k = s.clone();
                        self.advance();
                        k
                    } else {
                        return Err(ReshError::at(
                            "map literal keys must be constant strings or identifiers",
                            self.peek().line,
                            self.peek().col,
                        ));
                    }
                }
                _ => {
                    return Err(ReshError::at(
                        "expected map key",
                        self.peek().line,
                        self.peek().col,
                    ));
                }
            };
            self.expect(&TokenKind::Colon, "expected ':' after map key")?;
            let val = self.parse_expr(0)?;
            entries.push((key, val));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(&TokenKind::RBrace, "expected '}' closing map literal")?;
        Ok(Expr {
            line: tok.line,
            col: tok.col,
            kind: ExprKind::Map(entries),
        })
    }

    fn looks_like_lambda(&self) -> bool {
        let mut idx = self.pos;
        if self.tokens.get(idx).map(|t| &t.kind) != Some(&TokenKind::LParen) {
            return false;
        }
        let mut depth = 0i32;
        while idx < self.tokens.len() {
            match self.tokens[idx].kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return self.tokens.get(idx + 1).map(|t| &t.kind)
                            == Some(&TokenKind::FatArrow);
                    }
                }
                TokenKind::Eof => return false,
                _ => {}
            }
            idx += 1;
        }
        false
    }

    fn parse_lambda(&mut self) -> Result<Expr, ReshError> {
        let tok = self.advance();
        let params = self.parse_params()?;
        self.expect(&TokenKind::FatArrow, "expected '=>' in lambda")?;
        let body = if self.at(&TokenKind::LBrace) {
            self.parse_block()?
        } else {
            let expr = self.parse_expr(0)?;
            vec![Stmt {
                line: expr.line,
                col: expr.col,
                kind: StmtKind::Return(Some(expr)),
            }]
        };
        Ok(Expr {
            line: tok.line,
            col: tok.col,
            kind: ExprKind::Lambda { params, body },
        })
    }

    fn parse_index_or_slice(&mut self, object: Expr) -> Result<Expr, ReshError> {
        let tok = self.advance();
        let start = if self.at(&TokenKind::DotDot) || self.at(&TokenKind::DotDotEq) {
            None
        } else {
            Some(Box::new(self.parse_expr(0)?))
        };
        let inclusive = self.eat(&TokenKind::DotDotEq);
        if inclusive || self.eat(&TokenKind::DotDot) {
            let end = if self.at(&TokenKind::RBracket) {
                None
            } else {
                Some(Box::new(self.parse_expr(0)?))
            };
            self.expect(&TokenKind::RBracket, "expected ']' after slice")?;
            return Ok(Expr {
                line: tok.line,
                col: tok.col,
                kind: ExprKind::Slice {
                    object: Box::new(object),
                    start,
                    end,
                    inclusive,
                },
            });
        }
        self.expect(&TokenKind::RBracket, "expected ']' after index")?;
        Ok(Expr {
            line: tok.line,
            col: tok.col,
            kind: ExprKind::Index {
                object: Box::new(object),
                index: start.unwrap(),
            },
        })
    }
}

fn token_to_assign_op(kind: &TokenKind) -> Option<AssignOp> {
    Some(match kind {
        TokenKind::Assign => AssignOp::Assign,
        TokenKind::PlusAssign => AssignOp::Add,
        TokenKind::MinusAssign => AssignOp::Sub,
        TokenKind::StarAssign => AssignOp::Mul,
        TokenKind::SlashAssign => AssignOp::Div,
        TokenKind::FloorDivAssign => AssignOp::FloorDiv,
        TokenKind::PercentAssign => AssignOp::Mod,
        TokenKind::PowAssign => AssignOp::Pow,
        TokenKind::BitAndAssign => AssignOp::BitAnd,
        TokenKind::BitOrAssign => AssignOp::BitOr,
        TokenKind::BitXorAssign => AssignOp::BitXor,
        TokenKind::ShlAssign => AssignOp::Shl,
        TokenKind::ShrAssign => AssignOp::Shr,
        TokenKind::UShrAssign => AssignOp::UShr,
        _ => return None,
    })
}

fn token_to_binary_op(kind: &TokenKind) -> Option<(BinaryOp, u8, u8)> {
    Some(match kind {
        TokenKind::NullCoalesce => (BinaryOp::NullCoalesce, 4, 4),
        TokenKind::OrOr => (BinaryOp::Or, 5, 6),
        TokenKind::AndAnd => (BinaryOp::And, 6, 7),
        TokenKind::BitOr => (BinaryOp::BitOr, 7, 8),
        TokenKind::BitXor => (BinaryOp::BitXor, 8, 9),
        TokenKind::BitAnd => (BinaryOp::BitAnd, 9, 10),
        TokenKind::Eq => (BinaryOp::Eq, 10, 11),
        TokenKind::Ne => (BinaryOp::Ne, 10, 11),
        TokenKind::RegexMatch => (BinaryOp::RegexMatch, 10, 11),
        TokenKind::Lt => (BinaryOp::Lt, 11, 12),
        TokenKind::Le => (BinaryOp::Le, 11, 12),
        TokenKind::Gt => (BinaryOp::Gt, 11, 12),
        TokenKind::Ge => (BinaryOp::Ge, 11, 12),
        TokenKind::In => (BinaryOp::In, 11, 12),
        TokenKind::Shl => (BinaryOp::Shl, 12, 13),
        TokenKind::Shr => (BinaryOp::Shr, 12, 13),
        TokenKind::UShr => (BinaryOp::UShr, 12, 13),
        TokenKind::Plus => (BinaryOp::Add, 13, 14),
        TokenKind::Minus => (BinaryOp::Sub, 13, 14),
        TokenKind::Star => (BinaryOp::Mul, 14, 15),
        TokenKind::Slash => (BinaryOp::Div, 14, 15),
        TokenKind::FloorDiv => (BinaryOp::FloorDiv, 14, 15),
        TokenKind::Percent => (BinaryOp::Mod, 14, 15),
        TokenKind::Pow => (BinaryOp::Pow, 16, 15),
        _ => return None,
    })
}

// --- Compile-time constant folding ---

fn fold_stmt(stmt: Stmt) -> Stmt {
    let kind = match stmt.kind {
        StmtKind::VarDecl { scope, name, init } => StmtKind::VarDecl {
            scope,
            name,
            init: fold_expr(init),
        },
        StmtKind::Define {
            name,
            is_stroke,
            params,
            body,
        } => StmtKind::Define {
            name,
            is_stroke,
            params: params
                .into_iter()
                .map(|p| Param {
                    name: p.name,
                    default: p.default.map(fold_expr),
                    is_rest: p.is_rest,
                })
                .collect(),
            body: body.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::If {
            cond,
            then_branch,
            else_branch,
        } => StmtKind::If {
            cond: fold_expr(cond),
            then_branch: then_branch.into_iter().map(fold_stmt).collect(),
            else_branch: else_branch.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::While { cond, body } => StmtKind::While {
            cond: fold_expr(cond),
            body: body.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::ForC {
            init,
            cond,
            step,
            body,
        } => StmtKind::ForC {
            init: init.map(|s| Box::new(fold_stmt(*s))),
            cond: cond.map(fold_expr),
            step: step.map(fold_expr),
            body: body.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::ForIn {
            var_name,
            iter,
            body,
        } => StmtKind::ForIn {
            var_name,
            iter: fold_expr(iter),
            body: body.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::Match { expr, arms } => StmtKind::Match {
            expr: fold_expr(expr),
            arms: arms
                .into_iter()
                .map(|a| MatchArm {
                    pattern: a.pattern,
                    body: a.body.into_iter().map(fold_stmt).collect(),
                })
                .collect(),
        },
        StmtKind::TryCatch {
            try_body,
            err_name,
            catch_body,
        } => StmtKind::TryCatch {
            try_body: try_body.into_iter().map(fold_stmt).collect(),
            err_name,
            catch_body: catch_body.into_iter().map(fold_stmt).collect(),
        },
        StmtKind::Return(e) => StmtKind::Return(e.map(fold_expr)),
        StmtKind::Block(b) => StmtKind::Block(b.into_iter().map(fold_stmt).collect()),
        StmtKind::Expr(e) => StmtKind::Expr(fold_expr(e)),
        other => other,
    };
    Stmt {
        line: stmt.line,
        col: stmt.col,
        kind,
    }
}

fn fold_expr(expr: Expr) -> Expr {
    let line = expr.line;
    let col = expr.col;
    let kind = match expr.kind {
        ExprKind::Unary { op, expr: inner } => {
            let inner = fold_expr(*inner);
            match (op, &inner.kind) {
                (UnaryOp::Neg, ExprKind::Int(n)) if *n != i64::MIN => ExprKind::Int(-*n),
                (UnaryOp::Neg, ExprKind::Float(f)) => ExprKind::Float(-*f),
                (UnaryOp::Not, ExprKind::Bool(b)) => ExprKind::Bool(!*b),
                (UnaryOp::BitNot, ExprKind::Int(n)) => ExprKind::Int(!*n),
                _ => ExprKind::Unary {
                    op,
                    expr: Box::new(inner),
                },
            }
        }
        ExprKind::Binary { op, left, right } => {
            let l = fold_expr(*left);
            let r = fold_expr(*right);
            if let Some(folded) = try_fold_binary(op, &l.kind, &r.kind) {
                folded
            } else {
                ExprKind::Binary {
                    op,
                    left: Box::new(l),
                    right: Box::new(r),
                }
            }
        }
        ExprKind::List(items) => ExprKind::List(items.into_iter().map(fold_expr).collect()),
        ExprKind::Map(entries) => ExprKind::Map(
            entries
                .into_iter()
                .map(|(k, v)| (k, fold_expr(v)))
                .collect(),
        ),
        ExprKind::Call { callee, args } => ExprKind::Call {
            callee: Box::new(fold_expr(*callee)),
            args: args.into_iter().map(fold_expr).collect(),
        },
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => ExprKind::Ternary {
            cond: Box::new(fold_expr(*cond)),
            then_expr: Box::new(fold_expr(*then_expr)),
            else_expr: Box::new(fold_expr(*else_expr)),
        },
        other => other,
    };
    Expr { line, col, kind }
}

fn try_fold_binary(op: BinaryOp, l: &ExprKind, r: &ExprKind) -> Option<ExprKind> {
    match (l, r) {
        (ExprKind::Int(a), ExprKind::Int(b)) => Some(match op {
            BinaryOp::Add => ExprKind::Int(a.checked_add(*b)?),
            BinaryOp::Sub => ExprKind::Int(a.checked_sub(*b)?),
            BinaryOp::Mul => ExprKind::Int(a.checked_mul(*b)?),
            BinaryOp::Div if *b != 0 => ExprKind::Float((*a as f64) / (*b as f64)),
            BinaryOp::FloorDiv if *b != 0 => ExprKind::Int(a.checked_div_euclid(*b)?),
            BinaryOp::Mod if *b != 0 => ExprKind::Int(a.checked_rem(*b)?),
            BinaryOp::Pow if *b >= 0 => ExprKind::Int(a.checked_pow(u32::try_from(*b).ok()?)?),
            BinaryOp::BitAnd => ExprKind::Int(a & b),
            BinaryOp::BitOr => ExprKind::Int(a | b),
            BinaryOp::BitXor => ExprKind::Int(a ^ b),
            BinaryOp::Shl if (0..64).contains(b) => ExprKind::Int(a.wrapping_shl(*b as u32)),
            BinaryOp::Shr if (0..64).contains(b) => ExprKind::Int(a.wrapping_shr(*b as u32)),
            BinaryOp::UShr if (0..64).contains(b) => {
                ExprKind::Int(((*a as u64).wrapping_shr(*b as u32)) as i64)
            }
            _ => return None,
        }),
        (ExprKind::Float(a), ExprKind::Float(b)) => Some(match op {
            BinaryOp::Add => ExprKind::Float(a + b),
            BinaryOp::Sub => ExprKind::Float(a - b),
            BinaryOp::Mul => ExprKind::Float(a * b),
            BinaryOp::Div if *b != 0.0 => ExprKind::Float(a / b),
            BinaryOp::Pow => ExprKind::Float(a.powf(*b)),
            _ => return None,
        }),
        _ => None,
    }
}
