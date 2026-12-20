use std::iter::Peekable;

use log::{debug, error, warn};

use crate::lexer::Token::{self, *};

pub struct AstBuilder {
    tokens: Peekable<std::vec::IntoIter<Token>>,
    tree: Vec<Node>,
    metadata: Vec<AstMetadata>,
    ///starts at 1
    line: u32,
    ///starts at 0
    current_char: u32,
}
impl AstBuilder {
    pub fn new(mut tokens: Vec<Token>) -> Self {
        tokens.retain(|t| t != &Token::WhiteSpace);
        Self {
            tokens: tokens.into_iter().peekable(),
            tree: Vec::new(),
            metadata: Vec::new(),
            line: 1,
            current_char: 0,
        }
    }

    // fn next(&mut self) -> Option<Token> {
    //     self.tokens.next()
    // }
    fn peek(&mut self) -> Option<&Token> {
        while self.tokens.peek() == Some(&Token::NewLine) {
            self.next().ok();
        }
        self.tokens.peek()
    }
    ///returns true if token was consumed
    fn consume_if(&mut self, c: impl FnOnce(&Token) -> bool) -> bool {
        self.tokens.next_if(c).is_some()
    }

    fn next_if_name(&mut self) -> Result<String, AstError> {
        let token = self.next()?;
        if let Name(name) = token {
            Ok(name)
        } else {
            Err(AstError::unexpeced_token(
                "Name",
                token,
                self.line,
                self.current_char,
            ))
        }
    }
    fn next(&mut self) -> Result<Token, AstError> {
        let t = self.tokens.next().ok_or(AstError::NoNextToken);
        if let Ok(t) = &t {
            self.current_char += t.span();
        }
        t
    }
    fn parse_class(&mut self) -> Result<Node, AstError> {
        self.consume_if(|t| t == &Class);
        let class_name = self.next_if_name()?;

        if self.peek() != Some(&LeftBrace) {
            error!("next token was not left brace");
            return Err(AstError::unexpeced_token(
                "{",
                self.next()?,
                self.line,
                self.current_char,
            ));
        }

        let body = self.parse_sequence_of_exprs(LeftBrace, RightBrace, SemiColon)?;

        Ok(Node::ClassDeclare {
            name: class_name,
            body,
        })
    }
    ///call when type is next
    /// returns type and if type is nullable
    fn parse_type(&mut self) -> AstType {
        let name = if matches!(self.peek(), Some(Name(_))) {
            self.next_if_name().ok()
        } else {
            None
        };

        let nullable = self.consume_if(|t| t == &Token::QuestionMark);

        AstType { ty: name, nullable }
    }
    fn parse_var_declare(&mut self, is_static_base: bool) -> Result<Node, AstError> {
        self.consume_if(|t| t == &Let);

        let mut attrs: VariableAttributes = VariableAttributes {
            is_static: is_static_base,
        };
        if !attrs.is_static() && self.consume_if(|t| t == &Static) {
            attrs.is_static = true;
        }

        let name = self.next_if_name()?;
        //parse type
        let ty = if self.peek() == Some(&Colon) {
            self.next()?;
            self.parse_type()
        } else {
            AstType::default()
        };
        // attrs.is_nullable = nullable;
        if !self.consume_if(|t| t == &Equals) {
            error!("not equals after var name");
            return Err(AstError::unexpeced_token(
                "=",
                self.next()?,
                self.line,
                self.current_char,
            ));
        }
        let value = self.parse_next_expr(&None)?;

        Ok(Node::VarDeclare {
            attributes: attrs,
            name,
            var_type: ty,
            value: Box::new(value),
        })
    }
    fn parse_return(&mut self) -> Result<Node, AstError> {
        let return_value = match self.peek() {
            Some(SemiColon) => None,
            _ => Some(self.parse_next_expr(&None)?),
        }
        .map(Box::new);
        Ok(Node::Return(return_value))
    }
    fn parse_group(&mut self) -> Result<Node, AstError> {
        self.consume_if(|t| t == &Group);

        let name = self.next_if_name()?;
        let body = self.parse_scope()?;

        Ok(Node::CreateGroup { name, body })
    }

    fn parse_expr<'expr, E>(&mut self, token: Token, end_token: &'expr E) -> Result<Node, AstError>
    where
        E: Into<Option<Token>>,
        Option<&'expr Token>: From<&'expr E>,
    {
        let node: Node = match token {
            NumberLiteral(_) | Name(_) | StringLiteral(_) | LeftParen | Minus | BoolLiteral(_)
            | Null | LessThan | LessThanEqual | GreaterThan | GreaterThanEqual | And | Or | Not
            | This => pratt_parser::parse_expression(self, 0, token, end_token.into()),
            Return => self.parse_return(),
            Import => self.parse_import(),
            If => self.parse_if_statement(),
            LeftBracket => self.parse_array(),
            Let => self.parse_var_declare(false),
            Fn => self.parse_function(false),
            Static => self.parse_static(),
            //newline increase line counter and reset char counter
            NewLine => {
                self.current_char = 0;
                self.line += 1;
                return Ok(Node::NewLine);
            }
            LeftBrace | RightBrace | RightParen | SemiColon | Comma | Colon | WhiteSpace
            | Equals | EOF | Class | Plus | Asterisk | RightBracket | Division | Dot | IsEqual
            | NotEqual | QuestionMark | ThinArrow | At | Group | Extend | Pipe | Ampersand => {
                error!("unexpected token while parsing expresion: {:?}", token);
                Err(AstError::unexpeced_token(
                    "Number,name,string,bool,return,import,if,let,fn,-,[,(,",
                    token,
                    self.line,
                    self.current_char,
                ))
            }
        }?;

        let end_token: Option<&Token> = end_token.into();
        let end = if let Some(end_token) = end_token
            && self.peek() == Some(end_token)
        {
            self.next()?;
            Ok(node)
        } else if end_token.is_none() {
            Ok(node)
        } else {
            let end = if let Some(end) = end_token {
                format!("{end:?}").to_lowercase()
            } else {
                "No end was specified".to_string()
            };
            error!("no {end} after expresion {node:?}");
            Err(AstError::InvalidExprEnd {
                line: self.line,
                char: self.current_char,
            })
        };

        if end.is_ok() {
            self.metadata.push(AstMetadata {
                line: self.line,
                char: self.current_char,
            });
        }

        // self.current_char += span;
        end
    }

    fn parse_sequence_of_exprs(
        &mut self,
        start: Token,
        end: Token,
        sep: Token,
    ) -> Result<Vec<Node>, AstError> {
        let mut args = Vec::new();
        if !self.consume_if(|t| t == &start) {
            warn!("List does not start with token: {start:?}");
        }
        while let Ok(token) = self.next() {
            debug!("token = {token:?}, end token = {end:?}");
            if token == end {
                break;
            }

            let expr = self.parse_expr(token, &None)?;
            args.push(expr);

            if self.consume_if(|t| t == &sep) {
                continue;
            }
        }

        Ok(args)
    }

    fn parse_next_expr<'expr, E>(&mut self, end: &'expr E) -> Result<Node, AstError>
    where
        E: Into<Option<Token>>,
        Option<&'expr Token>: From<&'expr E>,
    {
        let next = self.next()?;
        self.parse_expr(next, end)
    }

    fn parse_extend_group(&mut self) -> Result<Node, AstError> {
        self.consume_if(|t| t == &Group);
        let group_name = self.next_if_name()?;
        Ok(Node::ExtendGroup {
            name: group_name,
            body: self.parse_scope()?,
        })
    }

    fn parse_args(&mut self) -> Result<Vec<Node>, AstError> {
        self.parse_sequence_of_exprs(LeftParen, RightParen, Comma)
    }
    fn parse_if_statement(&mut self) -> Result<Node, AstError> {
        self.consume_if(|t| t == &If);
        let con = self.parse_next_expr(&LeftBrace)?;
        let body = self.parse_scope()?;
        Ok(Node::If {
            condition: Box::new(con),
            body,
        })
    }
    fn parse_static(&mut self) -> Result<Node, AstError> {
        // if self.peek()!=Some(&Static){
        //     return Err(AstError::unexpeced_token("static", self.next()?, self.line, self.current_char) )
        // }

        if self.peek() != Some(&Fn) {
            self.parse_var_declare(true)
        } else {
            self.parse_function(true)
        }
    }
    fn parse_array(&mut self) -> Result<Node, AstError> {
        Ok(Node::ArrayLiteral(self.parse_sequence_of_exprs(
            LeftBracket,
            RightBracket,
            Comma,
        )?))
    }
    fn parse_import(&mut self) -> Result<Node, AstError> {
        let name = self.next_if_name()?;
        Ok(Node::Import(name))
    }
    fn parse_function_header(&mut self, is_static: bool) -> Result<FunctionHeader, AstError> {
        self.consume_if(|t| t == &Fn);
        let name = self.next_if_name()?;
        if !self.consume_if(|t| t == &LeftParen) {
            error!("no left paren after function name");
            return Err(AstError::unexpeced_token(
                "(",
                self.next()?,
                self.line,
                self.current_char,
            ));
        }
        let mut params = Vec::new();

        while let Ok(token) = self.next() {
            if token == RightParen {
                break;
            }

            if token == Comma {
                continue;
            }
            if let Name(param_name) = token {
                let ty = if self.peek() == Some(&Colon) {
                    self.next()?;
                    self.parse_type()
                } else {
                    AstType::default()
                };
                params.push((param_name, ty));
                continue;
            }
            error!("unexpected token {:?} while parsing fn header", token);
            break;
        }
        let ret_type = if self.peek() == Some(&ThinArrow) {
            self.next()?;
            self.parse_type()
        } else {
            AstType::default()
        };
        Ok(FunctionHeader {
            name,
            parameters: params,
            ret_type,
            static_func: is_static,
        })
    }

    fn parse_function(&mut self, is_static: bool) -> Result<Node, AstError> {
        let header = self.parse_function_header(is_static)?;
        if self.peek() == Some(&LeftBrace) {
            Ok(Node::FnDeclare {
                header,
                body: self.parse_scope()?,
            })
        } else {
            Ok(Node::FunctionHeader(header))
        }
    }
    fn parse_scope(&mut self) -> Result<Vec<Node>, AstError> {
        self.parse_sequence_of_exprs(LeftBrace, RightBrace, SemiColon)
    }
    fn parse_name(&mut self, name: String) -> Result<Node, AstError> {
        let peeked = self.peek();
        match peeked {
            Some(LeftParen) => {
                let args = self.parse_args()?;
                let call = Node::FnCall {
                    name,
                    arguments: args,
                };
                if self.peek() == Some(&Dot) {
                    self.next()?;
                    let name = self.next_if_name()?;
                    let node = self.parse_name(name)?;
                    Ok(Node::CallChain {
                        item: Box::new(call),
                        other: Box::new(node),
                    })
                } else {
                    Ok(call)
                }
            }
            Some(Equals) => {
                self.next()?;
                Ok(Node::VarReasign {
                    name,
                    new_value: Box::new(self.parse_next_expr(&None)?),
                })
            }
            //this branch is for assigning instance vars
            Some(Colon) => {
                self.next()?;

                Ok(Node::VarReasign {
                    name,
                    new_value: Box::new(self.parse_next_expr(&None)?),
                })
            }
            Some(Dot) => {
                self.next()?;
                let accessed_name = self.next_if_name()?;
                let peeked = self.peek();
                let next = match peeked {
                    Some(LeftParen) => {
                        let args = self.parse_args()?;
                        Ok(Node::MethodCall {
                            var_name: name,
                            method_name: accessed_name,
                            args,
                        })
                    }
                    Some(Equals) => {
                        self.next()?;
                        Ok(Node::FieldReasign {
                            var_name: name,
                            field_name: accessed_name,
                            new_value: Box::new(self.parse_next_expr(&None)?),
                        })
                    }
                    _ => Ok(Node::FieldAccess {
                        var_name: name,
                        field_name: accessed_name,
                    }),
                };
                if self.peek() == Some(&Dot) {
                    self.next()?;
                    let next_name = self.next_if_name()?;
                    let node = self.parse_name(next_name)?;
                    Ok(Node::CallChain {
                        item: Box::new(next?),
                        other: Box::new(node),
                    })
                } else {
                    next
                }
            }
            _ => Ok(Node::VarRef(name)),
        }
    }

    fn parse_extend(&mut self) -> Result<Node, AstError> {
        self.next()?;
        match self.peek() {
            Some(Group) => self.parse_extend_group(),
            _ => Err(AstError::unexpeced_token(
                "group",
                self.next()?,
                self.line,
                self.current_char,
            )),
        }
    }

    pub fn build(mut self) -> Result<Ast, AstError> {
        while let Some(token) = self.peek() {
            let node = match token {
                Class => self.parse_class(),

                // Let => self.parse_var_declare(false),
                Fn => self.parse_function(false),
                Group => self.parse_group(),
                Extend => self.parse_extend(),
                EOF => break,
                If => self.parse_if_statement(),

                _ => self.parse_next_expr(&SemiColon),
            };
            if let Ok(node) = node {
                self.tree.push(node);
            } else {
                error!("Some error occured");

                return Err(node.expect_err("checked if Ok"));
            }

            debug!("tokens: {:?}", self.tokens);
            debug!("ast: {:?}", self.tree);
        }

        Ok(Ast {
            nodes: self.tree,
            metadata: self.metadata,
        })
    }
}
#[derive(Debug, PartialEq)]
pub enum AstError {
    InvalidExprEnd {
        line: u32,
        char: u32,
    },
    UnexpectedToken {
        expected: String,
        found: Token,
        line: u32,
        char: u32,
    },
    NoNextToken,
    SyntaxError {
        _kind: SyntaxError,
        line: u32,
        char: u32,
    },
}
impl AstError {
    fn unexpeced_token(expected: &str, found: Token, line: u32, char: u32) -> Self {
        Self::UnexpectedToken {
            expected: expected.to_string(),
            found,
            line,
            char,
        }
    }
}
///A type in the ast stage
///ty:None means has none and should be Any implictly
///the type being Any also means its Any but explictly declared as such
#[derive(Debug, PartialEq, Clone, Default)]
pub struct AstType {
    pub ty: Option<String>,
    pub nullable: bool,
}

#[derive(Debug, PartialEq)]
pub enum SyntaxError {
    // NoName,
    InvalidFloat,
}
#[allow(unused)]
pub struct AstMetadata {
    line: u32,
    char: u32,
}
#[allow(unused)]
pub struct Ast {
    pub nodes: Vec<Node>,
    metadata: Vec<AstMetadata>,
}

#[derive(Debug, Clone)]
#[cfg_attr(test, derive(PartialEq))]
pub enum Node {
    ClassDeclare {
        name: String,
        body: Vec<Node>,
    },
    VarDeclare {
        attributes: VariableAttributes,
        name: String,
        var_type: AstType,
        value: Box<Node>,
    },
    StringLiteral(String),
    NumberLiteral(i64),
    BoolLiteral(bool),
    ArrayLiteral(Vec<Node>),
    ///name of var
    VarRef(String),
    FnCall {
        name: String,
        arguments: Vec<Node>,
    },
    CallChain {
        item: Box<Node>,
        other: Box<Node>,
    },
    VarReasign {
        name: String,
        new_value: Box<Node>,
    },

    FnDeclare {
        header: FunctionHeader,
        body: Vec<Node>,
    },
    Return(Option<Box<Node>>),

    Math {
        left: Box<Node>,
        op: MathSign,
        right: Box<Node>,
    },
    MethodCall {
        var_name: String,
        method_name: String,
        args: Vec<Node>,
    },
    FieldAccess {
        var_name: String,
        field_name: String,
    },
    FieldReasign {
        var_name: String,
        field_name: String,
        new_value: Box<Node>,
    },
    Import(String),
    If {
        condition: Box<Node>,
        body: Vec<Node>,
    },
    IsEqual {
        left: Box<Node>,
        right: Box<Node>,
    },
    NotEqual {
        left: Box<Node>,
        right: Box<Node>,
    },
    FloatLiteral(f64),
    Null,
    NewLine,
    FunctionHeader(FunctionHeader),
    CreateGroup {
        name: String,
        body: Vec<Node>,
    },
    ExtendGroup {
        name: String,
        body: Vec<Node>,
    },
    BoolOp {
        left: Box<Node>,
        op: BoolOp,
        right: Box<Node>,
    },
    CompOp {
        left: Box<Node>,
        op: CompareOp,
        right: Box<Node>,
    },
    Not(Box<Node>),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
///DO NOT CHANGE VALUES
pub struct VariableAttributes {
    pub(crate) is_static: bool,
    // pub(crate) is_nullable: bool,
}
impl VariableAttributes {
    pub fn attr_static() -> Self {
        Self {
            is_static: true,
            ..Default::default()
        }
    }

    pub fn is_static(&self) -> bool {
        self.is_static
    }
    // pub fn is_nullable(&self) -> bool {
    //     self.is_nullable
    // }
}
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionHeader {
    pub name: String,
    ///name type
    pub parameters: Vec<(String, AstType)>,
    pub ret_type: AstType,
    pub static_func: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MathSign {
    Plus,
    Minus,
    Multiply,
    Division,
}
#[derive(Debug, Clone, PartialEq)]
pub enum BoolOp {
    And,
    Or,
}
#[derive(Debug, Clone, PartialEq)]
pub enum CompareOp {
    GreaterThan,
    GreaterThanEqual,
    LessThan,
    LessThanEqual,
}

///based on https://github.com/jdvillal/parser
mod pratt_parser {
    use log::{debug, error};

    use super::Node;
    use crate::{
        ast::{AstBuilder, AstError, BoolOp, CompareOp, MathSign},
        lexer::Token::{self},
    };

    fn infix_binding_power(op: &MathSign) -> (u8, u8) {
        match op {
            MathSign::Plus | MathSign::Minus => (1, 2),
            MathSign::Multiply | MathSign::Division => (3, 4),
        }
    }

    pub fn parse_expression(
        lexer: &mut AstBuilder,
        min_bp: u8,
        start: Token,
        end_token: Option<&Token>,
    ) -> Result<Node, AstError> {
        let mut lhs = match start {
            Token::Name(it) => lexer.parse_name(it)?,
            Token::This => lexer.parse_name("this".to_string())?,
            Token::LeftParen => {
                let next = lexer.next()?;
                let lhs = parse_expression(lexer, 0, next, end_token);
                if !lexer.consume_if(|t| t == &Token::RightParen) {
                    error!("no closing paran");
                    return Err(AstError::unexpeced_token(
                        ")",
                        lexer.next()?,
                        lexer.line,
                        lexer.current_char,
                    ));
                }
                lhs?
            }
            Token::Not => {
                let next = lexer.next()?;
                Node::Not(Box::new(parse_expression(lexer, 0, next, end_token)?))
            }
            Token::Null => Node::Null,
            Token::NumberLiteral(num) => {
                if let Some(&Token::Dot) = lexer.peek() {
                    lexer.next()?;
                    if let Some(peek) = lexer.peek()
                        && let Token::NumberLiteral(frac) = *peek
                    {
                        lexer.next()?;
                        //converts to f64
                        Node::FloatLiteral(format!("{num}.{frac}").parse::<f64>().map_err(
                            |_| AstError::SyntaxError {
                                _kind: super::SyntaxError::InvalidFloat,
                                line: lexer.line,
                                char: lexer.current_char,
                            },
                        )?)
                    } else {
                        return Err(AstError::InvalidExprEnd {
                            line: lexer.line,
                            char: lexer.current_char,
                        });
                    }
                } else {
                    Node::NumberLiteral(num)
                }
            }
            Token::BoolLiteral(b) => Node::BoolLiteral(b),
            Token::StringLiteral(str) => {
                let string = Node::StringLiteral(str);
                if lexer.peek() == Some(&Token::Dot) {
                    lexer.next()?;
                    let next = lexer.next()?;
                    if let Token::Name(name) = next {
                        let name = lexer.parse_name(name)?;

                        Node::CallChain {
                            item: Box::new(string),
                            other: Box::new(name),
                        }
                    } else {
                        return Err(AstError::unexpeced_token(
                            "Name",
                            next,
                            lexer.line,
                            lexer.current_char,
                        ));
                    }
                } else {
                    string
                }
            }
            Token::Minus => match lexer.peek() {
                Some(Token::NumberLiteral(num)) => {
                    let num = -*num;
                    lexer.next()?;
                    Node::NumberLiteral(num)
                }
                _ => {
                    return Err(AstError::unexpeced_token(
                        "-",
                        lexer.next()?,
                        lexer.line,
                        lexer.current_char,
                    ));
                }
            },

            t => {
                error!("bad token: {:?}", t);
                return Err(AstError::unexpeced_token(
                    "Name,null,Number,bool,String,-,(,this",
                    t,
                    lexer.line,
                    lexer.current_char,
                ));
            }
        };
        loop {
            let peek = lexer.peek();
            if let Some(et) = end_token
                && peek == Some(et)
            {
                debug!("hit end token");
                break;
            }

            macro_rules! rhs {
                () => {{
                    lexer.next()?;
                    let right = lexer.next()?;
                    Box::new(parse_expression(lexer, 0, right, end_token)?)
                }};
            }

            let op = match peek {
                Some(Token::RightParen)
                | None
                | Some(Token::RightBracket)
                | Some(Token::SemiColon)
                | Some(Token::Comma) => break,
                Some(Token::Plus) => MathSign::Plus,
                Some(Token::Minus) => MathSign::Minus,
                Some(Token::Asterisk) => MathSign::Multiply,
                Some(Token::Division) => MathSign::Division,
                Some(Token::IsEqual) => {
                    return Ok(Node::IsEqual {
                        left: Box::new(lhs),
                        right: rhs!(),
                    });
                }
                Some(Token::NotEqual) => {
                    return Ok(Node::NotEqual {
                        left: Box::new(lhs),
                        right: rhs!(),
                    });
                }
                Some(Token::And) => {
                    return Ok(Node::BoolOp {
                        left: Box::new(lhs),
                        op: BoolOp::And,
                        right: rhs!(),
                    });
                }
                Some(Token::Or) => {
                    return Ok(Node::BoolOp {
                        left: Box::new(lhs),
                        op: BoolOp::Or,
                        right: rhs!(),
                    });
                }
                Some(Token::LessThan) => {
                    return Ok(Node::CompOp {
                        left: Box::new(lhs),
                        op: CompareOp::LessThan,
                        right: rhs!(),
                    });
                }
                Some(Token::LessThanEqual) => {
                    return Ok(Node::CompOp {
                        left: Box::new(lhs),
                        op: CompareOp::LessThanEqual,
                        right: rhs!(),
                    });
                }
                Some(Token::GreaterThan) => {
                    return Ok(Node::CompOp {
                        left: Box::new(lhs),
                        op: CompareOp::GreaterThan,
                        right: rhs!(),
                    });
                }
                Some(Token::GreaterThanEqual) => {
                    return Ok(Node::CompOp {
                        left: Box::new(lhs),
                        op: CompareOp::GreaterThanEqual,
                        right: rhs!(),
                    });
                }
                Some(t) => {
                    error!("unexpeced operator: {:?}", t);
                    return Err(AstError::unexpeced_token(
                        "+,-,*,/,==,),},;,','",
                        lexer.next()?,
                        lexer.line,
                        lexer.current_char,
                    ));
                }
            };
            let (l_bp, r_bp) = infix_binding_power(&op);
            if l_bp < min_bp {
                break;
            }

            lexer.next()?;
            let next = lexer.next()?;
            let rhs = parse_expression(lexer, r_bp, next, end_token)?;
            lhs = super::Node::Math {
                left: Box::new(lhs),
                op,
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }
}
#[cfg(test)]
#[path = "tests/ast.rs"]
mod test;
