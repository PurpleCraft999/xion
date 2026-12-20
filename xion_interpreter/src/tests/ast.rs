use crate::{
    LexAndAstError,
    ast::{
        AstBuilder, AstError, AstType, FunctionHeader,
        MathSign::Multiply,
        Node::{self, StringLiteral, *},
        VariableAttributes,
    },
    lexer::{
        Lexer,
        Token::{self, *},
    },
};
const TRUE: Token = Token::BoolLiteral(true);
const FALSE: Token = Token::BoolLiteral(false);

fn parse_fail(code: &str) -> Result<Vec<Node>, LexAndAstError> {
    crate::test_log::init_logger();
    let mut a = ast_fail(Lexer::new(code).lex().map_err(LexAndAstError::Lex)?)
        .map_err(LexAndAstError::Ast)?;
    a.retain(|n| !matches!(n, Node::NewLine));
    Ok(a)
}

fn ast_fail(vec: Vec<Token>) -> Result<Vec<Node>, AstError> {
    crate::test_log::init_logger();
    Ok(AstBuilder::new(vec).build()?.nodes)
}

fn ast(vec: Vec<Token>) -> Vec<Node> {
    ast_fail(vec).expect("valid ast")
}
fn parse(code: &str) -> Vec<Node> {
    parse_fail(code).expect("valid code")
}

#[allow(non_snake_case)]
fn Name(name: &str) -> Token {
    Token::Name(name.to_string())
}

#[test]
fn var_declaration() {
    let ast = ast(vec![
        Let,
        Name("var_name"),
        Equals,
        Token::NumberLiteral(50),
        SemiColon,
    ]);
    assert_eq!(
        vec![VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType {
                ty: None,
                nullable: false
            },
            name: "var_name".to_string(),
            value: Box::new(Node::NumberLiteral(50))
        }],
        ast
    )
}
#[test]
fn number_literal() {
    let ast = ast(vec![Token::NumberLiteral(50), SemiColon]);
    assert_eq!(vec![Node::NumberLiteral(50)], ast);
}

#[test]
fn string_literal() {
    let ast = ast(vec![Token::StringLiteral("hello".to_string()), SemiColon]);
    assert_eq!(vec![Node::StringLiteral("hello".to_string())], ast);
}

#[test]
fn boolean_literal() {
    let ast = ast(vec![TRUE, SemiColon]);
    assert_eq!(vec![Node::BoolLiteral(true)], ast);
}

#[test]
fn array_literal() {
    let ast = ast(vec![
        LeftBracket,
        Token::NumberLiteral(1),
        Comma,
        Token::NumberLiteral(2),
        RightBracket,
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::ArrayLiteral(vec![
            Node::NumberLiteral(1),
            Node::NumberLiteral(2)
        ])],
        ast
    );
}

#[test]
fn var_reassignment() {
    let ast = ast(vec![Name("x"), Equals, Token::NumberLiteral(10), SemiColon]);
    assert_eq!(
        vec![Node::VarReasign {
            name: "x".to_string(),
            new_value: Box::new(Node::NumberLiteral(10)),
        }],
        ast
    );
}

#[test]
fn fn_call() {
    let ast = ast(vec![
        Name("foo"),
        LeftParen,
        Token::NumberLiteral(5),
        RightParen,
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::FnCall {
            name: "foo".to_string(),
            arguments: vec![Node::NumberLiteral(5)],
        }],
        ast
    );
}

#[test]
fn fn_declaration() {
    let ast = ast(vec![
        Fn,
        Name("add"),
        LeftParen,
        Name("a"),
        Comma,
        Name("b"),
        RightParen,
        LeftBrace,
        Token::Return,
        Token::NumberLiteral(42),
        SemiColon,
        RightBrace,
    ]);
    assert_eq!(
        vec![Node::FnDeclare {
            header: FunctionHeader {
                name: "add".to_string(),
                parameters: vec![
                    (
                        "a".to_string(),
                        AstType {
                            ty: None,
                            nullable: false
                        }
                    ),
                    (
                        "b".to_string(),
                        AstType {
                            ty: None,
                            nullable: false
                        }
                    )
                ],

                ret_type: AstType {
                    ty: None,
                    nullable: false
                },
                static_func: false
            },
            body: vec![Node::Return(Some(Box::new(Node::NumberLiteral(42))))],
        }],
        ast
    );
}

#[test]
fn class_declaration() {
    let ast = ast(vec![Class, Name("MyClass"), LeftBrace, RightBrace]);
    assert_eq!(
        vec![Node::ClassDeclare {
            name: "MyClass".to_string(),
            body: vec![],
        }],
        ast
    );
}

#[test]
fn class_delcaration_with_variable() {
    let ast = ast(vec![
        Class,
        Name("MyClass"),
        LeftBrace,
        Let,
        Name("field"),
        Equals,
        Token::StringLiteral("hello world".to_string()),
        SemiColon,
        RightBrace,
    ]);
    assert_eq!(
        vec![Node::ClassDeclare {
            name: "MyClass".to_string(),
            body: vec![VarDeclare {
                attributes: VariableAttributes::default(),
                var_type: AstType {
                    ty: None,
                    nullable: false
                },
                name: "field".to_string(),
                value: Box::new(StringLiteral("hello world".to_string()))
            }]
        }],
        ast
    );
}
//just an empty function call without value
#[test]
fn class_constructor_with_value() {
    let ast = ast(vec![
        Name("Class"),
        LeftParen,
        Name("x"),
        Colon,
        Token::NumberLiteral(50),
        RightParen,
        SemiColon,
    ]);
    assert_eq!(
        vec![FnCall {
            name: "Class".to_string(),
            arguments: vec![VarReasign {
                name: "x".to_string(),
                new_value: Box::new(Node::NumberLiteral(50))
            }]
        }],
        ast
    );
}
#[test]
fn class_field_access() {
    let ast = ast(vec![Name("point"), Dot, Name("x"), SemiColon]);
    assert_eq!(
        vec![FieldAccess {
            var_name: "point".to_string(),
            field_name: "x".to_string()
        }],
        ast
    )
}

#[test]
fn class_method_call() {
    let ast = ast(vec![
        Name("point"),
        Dot,
        Name("moveX"),
        LeftParen,
        Token::NumberLiteral(50),
        RightParen,
        SemiColon,
    ]);
    assert_eq!(
        vec![MethodCall {
            var_name: "point".to_string(),
            method_name: "moveX".to_string(),
            args: vec![Node::NumberLiteral(50)]
        }],
        ast
    )
}

#[test]
fn make_number_negative() {
    let ast = ast(vec![Minus, Token::NumberLiteral(5), SemiColon]);
    assert_eq!(vec![Node::NumberLiteral(-5)], ast)
}

#[test]
fn make_number_negative_during_math_equasion() {
    let ast = ast(vec![
        Token::NumberLiteral(23),
        Asterisk,
        Minus,
        Token::NumberLiteral(1),
        SemiColon,
    ]);
    assert_eq!(
        vec![Math {
            left: Box::new(Node::NumberLiteral(23)),
            op: Multiply,
            right: Box::new(Node::NumberLiteral(-1))
        }],
        ast
    )
}

#[test]
fn if_statment() {
    let ast = ast(vec![
        If,
        TRUE,
        LeftBrace,
        Let,
        Name("x"),
        Equals,
        FALSE,
        SemiColon,
        RightBrace,
    ]);
    assert_eq!(
        vec![Node::If {
            condition: Box::new(Node::BoolLiteral(true)),
            body: vec![Node::VarDeclare {
                attributes: VariableAttributes::default(),
                var_type: AstType {
                    ty: None,
                    nullable: false
                },
                name: "x".to_string(),
                value: Box::new(Node::BoolLiteral(false))
            }]
        }],
        ast
    );
}

#[test]
fn is_equal() {
    let ast = ast(vec![
        Token::NumberLiteral(5),
        IsEqual,
        Token::NumberLiteral(5),
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::IsEqual {
            left: Box::new(Node::NumberLiteral(5)),
            right: Box::new(Node::NumberLiteral(5))
        }],
        ast
    )
}

#[test]
fn more_math() {
    let ast = ast(vec![
        Token::NumberLiteral(5),
        Plus,
        Token::NumberLiteral(3),
        Asterisk,
        Token::NumberLiteral(3),
        SemiColon,
    ]);
    assert_eq!(
        vec![Math {
            left: Box::new(Node::NumberLiteral(5)),
            op: crate::ast::MathSign::Plus,
            right: Box::new(Math {
                left: Box::new(Node::NumberLiteral(3)),
                op: Multiply,
                right: Box::new(Node::NumberLiteral(3))
            })
        }],
        ast
    )
}

#[test]
fn parse_import() {
    let ast = ast(vec![Token::Import, Name("module"), SemiColon]);
    assert_eq!(vec![Node::Import("module".to_string())], ast);
}

#[test]
fn parse_floating_point() {
    let ast = ast(vec![
        Token::NumberLiteral(37),
        Dot,
        Token::NumberLiteral(432),
        SemiColon,
    ]);
    assert_eq!(vec![Node::FloatLiteral(37.432)], ast);
}

#[test]
fn parse_static_var() {
    let ast = ast(vec![
        Let,
        Static,
        Name("var"),
        Equals,
        Token::NumberLiteral(2),
        SemiColon,
    ]);
    assert_eq!(
        vec![VarDeclare {
            attributes: VariableAttributes {
                is_static: true,
                ..Default::default()
            },
            var_type: AstType {
                ty: None,
                nullable: false
            },
            name: "var".to_string(),
            value: Box::new(Node::NumberLiteral(2))
        }],
        ast
    );
}

#[test]
fn func_call_into_call() {
    let ast = ast(vec![
        Name("test_fn"),
        LeftParen,
        RightParen,
        Dot,
        Name("func2"),
        LeftParen,
        RightParen,
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::CallChain {
            item: Box::new(Node::FnCall {
                name: "test_fn".to_string(),
                arguments: vec![]
            }),
            other: Box::new(Node::FnCall {
                name: "func2".to_string(),
                arguments: vec![]
            })
        }],
        ast
    );
}
#[test]
fn func_call_into_field_access() {
    let ast = ast(vec![
        Name("test_fn"),
        LeftParen,
        RightParen,
        Dot,
        Name("field"),
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::CallChain {
            item: Box::new(Node::FnCall {
                name: "test_fn".to_string(),
                arguments: vec![]
            }),
            other: Box::new(Node::VarRef("field".to_string()))
        }],
        ast
    );
}

#[test]
fn calling_str_func() {
    let ast = ast(vec![
        Token::StringLiteral("hello".to_string()),
        Dot,
        Name("len"),
        LeftParen,
        RightParen,
        SemiColon,
    ]);
    assert_eq!(
        vec![Node::CallChain {
            item: Box::new(StringLiteral("hello".to_string())),
            other: Box::new(Node::FnCall {
                name: "len".to_string(),
                arguments: vec![]
            })
        }],
        ast
    )
}

#[test]
fn typed_variables() {
    let ast = parse("let x:int = 5;");
    assert_eq!(
        vec![Node::VarDeclare {
            attributes: VariableAttributes::default(),
            name: "x".to_string(),
            var_type: AstType {
                ty: Some("int".to_string()),
                nullable: false
            },
            value: Box::new(Node::NumberLiteral(5))
        }],
        ast
    );
}

#[test]
fn typed_variables_nullable() {
    let ast = parse("let x:int? = 5;");
    assert_eq!(
        vec![Node::VarDeclare {
            attributes: VariableAttributes {
                // is_nullable: true,
                ..Default::default()
            },
            name: "x".to_string(),
            var_type: AstType {
                ty: Some("int".to_string()),
                nullable: true
            },
            value: Box::new(Node::NumberLiteral(5))
        }],
        ast
    );
}

#[test]
fn typed_var_nullable_any() {
    let ast = parse("let x:? =true;");
    assert_eq!(
        vec![Node::VarDeclare {
            attributes: VariableAttributes {
                // is_nullable: true,
                ..Default::default()
            },
            name: "x".to_string(),
            var_type: AstType {
                ty: None,
                nullable: true
            },
            value: Box::new(Node::BoolLiteral(true))
        }],
        ast
    );
}

#[test]
fn not_equal() {
    let ast = parse("1!= 2;");
    assert_eq!(
        vec![Node::NotEqual {
            left: Box::new(Node::NumberLiteral(1)),
            right: Box::new(Node::NumberLiteral(2))
        }],
        ast
    );
}
#[test]
fn floats() {
    let ast = parse("1.3;");
    assert_eq!(vec![Node::FloatLiteral(1.3)], ast);
}
#[test]
fn null() {
    let ast = parse("null;");
    assert_eq!(vec![Node::Null], ast);
}

#[test]
fn function_header() {
    let ast = parse("fn hey(one:Any?)");
    assert_eq!(
        vec![Node::FunctionHeader(FunctionHeader {
            static_func: false,
            name: "hey".to_string(),
            parameters: vec![(
                "one".to_string(),
                AstType {
                    ty: Some("Any".to_string()),
                    nullable: true
                }
            )],
            ret_type: AstType::default()
        })],
        ast
    )
}
#[test]
fn group() {
    let ast = parse("group hey {int;fn hey()->String;}");
    assert_eq!(
        vec![Node::CreateGroup {
            name: "hey".to_string(),
            body: vec![
                Node::VarRef("int".to_string()),
                Node::FunctionHeader(FunctionHeader {
                    static_func: false,
                    name: "hey".to_string(),
                    parameters: vec![],
                    ret_type: AstType {
                        ty: Some("String".to_string()),
                        nullable: false
                    }
                })
            ]
        }],
        ast
    );
}

#[test]
fn static_var() {
    let ast = parse("static a = 1;");
    assert_eq!(
        vec![Node::VarDeclare {
            attributes: VariableAttributes::attr_static(),
            name: "a".to_string(),
            var_type: AstType::default(),
            value: Box::new(Node::NumberLiteral(1))
        }],
        ast
    );
}

#[test]
fn ignore_newline() {
    let ast = parse(
        "fn s()
        {
            return 0;
        }
        ",
    );
    assert_eq!(
        vec![Node::FnDeclare {
            header: FunctionHeader {
                name: "s".to_string(),
                parameters: vec![],
                ret_type: AstType::default(),
                static_func: false
            },
            body: vec![
                Node::NewLine,
                Node::Return(Some(Box::new(Node::NumberLiteral(0)))),
                Node::NewLine
            ]
        }],
        ast
    )
}
#[test]
fn parse_this_normal() {
    let ast = parse("this;");
    assert_eq!(vec![VarRef("this".to_string())], ast)
}
#[test]
fn parse_this_as_var_name() {
    let ast = parse_fail("let this = 4;").unwrap_err();
    assert_eq!(
        LexAndAstError::Ast(AstError::UnexpectedToken {
            expected: "Name".to_string(),
            found: This,
            line: 1,
            char: 7
        }),
        ast
    );
}
