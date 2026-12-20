use std::io::{Seek, Write};

use crate::{
    ast::{AstType, VariableAttributes},
    xion_std,
};

use super::*;

fn run_inner(nodes: Vec<Node>) -> (RuntimeReturn, Runtime) {
    crate::test_log::init_logger();
    let mut run = Runtime::main().unwrap();
    let err = run.run_inner(&nodes, ScopeKind::Block, true);

    (err.map(|s| s.return_value.and_then(|s| s.as_value())), run)
}
use crate::lex_and_build_ast;
macro_rules! run {
    (nodes:$nodes:expr) => {
        run_inner($nodes).0
    };
    (nodes:$nodes:expr ; Runtime) => {
        run_inner($nodes).1
    };
    ($p:tt) => {
        run_inner(lex_and_build_ast($p).unwrap().nodes).0
    };

    ($p:tt;Runtime) => {
        run_inner(lex_and_build_ast($p).unwrap().nodes).1
    };
}

#[test]
fn test_number_and_string_literals() {
    let nodes = vec![
        Node::NumberLiteral(42),
        Node::StringLiteral("hello xion".to_string()),
    ];

    let result: Result<Option<Value>, RuntimeError> = run!(nodes:nodes);
    assert_eq!(result, Ok(None));
}

#[test]
fn test_variable_declaration_and_reference() {
    let nodes = vec![
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType {
                ty: None,
                nullable: false,
            },
            name: "x".to_string(),
            value: Box::new(Node::NumberLiteral(100)),
        },
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType {
                ty: None,
                nullable: false,
            },
            name: "y".to_string(),
            value: Box::new(Node::VarRef("x".to_string())),
        },
    ];

    let runtime = run!(nodes:nodes;Runtime);

    let scope = runtime.get_scope_manager();
    assert!(scope.get_var("y").is_ok());
}

#[test]
fn test_variable_reassignment() {
    let nodes = vec![
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType {
                ty: None,
                nullable: false,
            },
            name: "x".to_string(),
            value: Box::new(Node::NumberLiteral(10)),
        },
        Node::VarReasign {
            name: "x".to_string(),
            new_value: Box::new(Node::NumberLiteral(20)),
        },
    ];

    let runtime = run!(nodes:nodes;Runtime);

    let scope = runtime.get_scope_manager();
    assert!(scope.get_var("x").is_ok())
}

#[test]
fn test_math_operations() {
    let nodes = vec![Node::VarDeclare {
        attributes: VariableAttributes::default(),
        var_type: AstType {
            ty: None,
            nullable: false,
        },
        name: "result".to_string(),
        value: Box::new(Node::Math {
            left: Box::new(Node::Math {
                left: Box::new(Node::Math {
                    left: Box::new(Node::NumberLiteral(10)),
                    op: MathSign::Plus,
                    right: Box::new(Node::NumberLiteral(5)),
                }),
                op: MathSign::Multiply,
                right: Box::new(Node::NumberLiteral(2)),
            }),
            op: MathSign::Minus,
            right: Box::new(Node::Math {
                left: Box::new(Node::NumberLiteral(4)),
                op: MathSign::Division,
                right: Box::new(Node::NumberLiteral(2)),
            }),
        }),
    }];

    let runtime = run!(nodes:nodes;Runtime);

    let scope = runtime.get_scope_manager();
    assert_eq!(
        scope.get_var("result").unwrap().get_value(),
        &Value::Int(28)
    )
}

#[test]
fn test_return_statement() {
    let nodes = vec![
        Node::Return(Some(Box::new(Node::NumberLiteral(99)))),
        Node::Return(Some(Box::new(Node::NumberLiteral(100)))),
    ];

    let return_val = run!(nodes:nodes);

    assert_eq!(return_val, Ok(Some(Value::Int(99))));
}

#[test]
fn test_array_literal_evaluation() {
    let runtime = run!("let arr = [1,\"test\",true];";Runtime);

    let scope = runtime.get_scope_manager();
    assert!(
        *scope.get_var("arr").unwrap().get_value()
            == Value::Array(Array(vec![
                Value::Int(1),
                Value::String("test".to_string()),
                Value::Bool(true)
            ]))
    )
}

#[test]
fn test_function_declare() {
    let nodes = vec![Node::FnDeclare {
        header: crate::ast::FunctionHeader {
            static_func: false,
            name: "my_func".to_string(),
            parameters: vec![(
                "a".to_string(),
                AstType {
                    ty: None,
                    nullable: false,
                },
            )],
            ret_type: AstType::default(),
        },
        body: vec![],
    }];

    let runtime = run!(nodes:nodes; Runtime);
    let scope = runtime.get_scope_manager();

    assert!(scope.get_function("my_func").is_ok());
}

#[test]
fn function_call_no_params() {
    let runtime =
        run!("fn string_test(){return \"I am string\";} let res= string_test(); return res; ");
    assert_eq!(Ok(Some(Value::String("I am string".to_string()))), runtime);
}
#[test]
fn function_call_no_params_but_should_have_params() {
    let runtime = run!("fn has_param(value:int){}  has_param();");
    assert_eq!(
        Err(RuntimeError::FnCallArgLengthMixMatch {
            function_name: "has_param".to_string(),
            expected: 1,
            found: 0
        }),
        runtime
    );
}
#[test]
fn function_call_too_many_args() {
    let r = run!("fn p(value:int){}  p(1,2);");
    assert_eq!(
        Err(RuntimeError::FnCallArgLengthMixMatch {
            function_name: "p".to_string(),
            expected: 1,
            found: 2
        }),
        r
    );
}

#[test]
fn test_function_call_with_parameters() {
    let runtime = run!("fn add_one(i:int){return i+1;} let res=add_one(0);  "; Runtime);
    let scope = runtime.get_scope_manager();

    // assert!(
    //     scope
    //         .with_var("res", |var| {
    //             assert_eq!(*var.get_value(), Value::Int(1));
    //         })
    //         .is_some(),
    //     "variable res should equal 1"
    // );
    assert_eq!(scope.get_var("res").unwrap().get_value(), &Value::Int(1))
}

#[test]
fn test_class_declare() {
    let nodes = vec![Node::ClassDeclare {
        name: "Point".to_string(),
        body: vec![Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType::default(),
            name: "x".to_string(),
            value: Box::new(Node::NumberLiteral(5)),
        }],
    }];

    let runtime = run!(nodes:nodes; Runtime);
    let scope = runtime.get_scope_manager();

    assert!(
        scope.get_class_with_name("Point").is_ok(),
        "Class Point should be declared"
    );
}

#[test]
fn test_constructor_var_assigned_to_field() {
    let nodes = vec![
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType::default(),
            name: "initial_val".to_string(),
            value: Box::new(Node::NumberLiteral(77)),
        },
        Node::ClassDeclare {
            name: "BoxObj".to_string(),
            body: vec![Node::VarDeclare {
                attributes: VariableAttributes::default(),
                var_type: AstType::default(),
                name: "val".to_string(),
                value: Box::new(Node::NumberLiteral(0)),
            }],
        },
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType::default(),
            name: "obj".to_string(),
            value: Box::new(Node::FnCall {
                name: "BoxObj".to_string(),
                arguments: vec![Node::VarReasign {
                    name: "val".to_string(),
                    new_value: Box::new(Node::VarRef("initial_val".to_string())),
                }],
            }),
        },
    ];

    let runtime = run!(nodes:nodes; Runtime);
    let scope = runtime.get_scope_manager();

    // assert!(
    //     scope
    //         .with_var("obj", |var| {
    //             if let Value::Object(obj) = var.get_value() {
    //                 let field = obj.get_field("val").expect("field val should exist");
    //                 assert_eq!(*field.get_value(), Value::Int(77));
    //             } else {
    //                 panic!("Expected Value::Object");
    //             }
    //         })
    //         .is_some(),
    //     "instance obj should have field val set to 77"
    // );
    assert_eq!(
        scope
            .get_var("obj")
            .unwrap()
            .get_value()
            .get_field("val", scope)
            .unwrap(),
        Value::Int(77)
    )
}

#[test]
fn test_constructor_var_assigned_to_field_shared_name() {
    let runtime = run!("class X {let x = 0;} let x = 5; let y = X(x:x);print(\"y:\"+y); ";Runtime);
    assert!(
        runtime
            .get_scope_manager()
            .get_var("y")
            .unwrap()
            .get_value()
            .get_field("x", runtime.get_scope_manager())
            .unwrap()
            == Value::Int(5)
    )
}

#[test]
fn test_field_access() {
    let x = run!("class Hi{let x = 4;} let hi = Hi(); return hi.x;");
    assert_eq!(x, Ok(Some(Value::Int(4))));
}

#[test]
fn test_field_reassignment() {
    let nodes = vec![
        Node::ClassDeclare {
            name: "Account".to_string(),
            body: vec![Node::VarDeclare {
                attributes: VariableAttributes::default(),
                var_type: AstType::default(),
                name: "balance".to_string(),
                value: Box::new(Node::NumberLiteral(50)),
            }],
        },
        Node::VarDeclare {
            attributes: VariableAttributes::default(),
            var_type: AstType::default(),
            name: "acc".to_string(),
            value: Box::new(Node::FnCall {
                name: "Account".to_string(),
                arguments: vec![],
            }),
        },
        Node::FieldReasign {
            var_name: "acc".to_string(),
            field_name: "balance".to_string(),
            new_value: Box::new(Node::NumberLiteral(150)),
        },
    ];

    let runtime = run!(nodes:nodes; Runtime);
    let scope = runtime.get_scope_manager();

    // assert!(
    //     scope
    //         .with_var("acc", |var| {
    //             if let Value::Object(obj) = var.get_value() {
    //                 let balance_field = obj
    //                     .get_field("balance")
    //                     .expect("balance field should exist");
    //                 assert_eq!(*balance_field.get_value(), Value::Int(150));
    //             } else {
    //                 panic!("Expected Value::Object");
    //             }
    //         })
    //         .is_some(),
    //     "acc balance should be updated to 150 via field reassignment"
    // );
    assert_eq!(
        scope
            .get_var("acc")
            .unwrap()
            .get_value()
            .get_field("balance", scope)
            .unwrap(),
        Value::Int(150)
    )
}

#[test]
fn test_method_call() {
    let r = run!("class T{fn hello(){return 1;}} let x = T();  return x.hello(); ");

    assert_eq!(Ok(Some(Value::Int(1))), r);
}
#[test]
fn print() {
    let runtime = run!(r#"print("hello world");"#;Runtime);
    assert_eq!(runtime.api().out, "hello world\n".as_bytes())
}
#[test]
fn input() {
    let mut api = Api::default();
    api.input.write_all("hello_world\n".as_bytes()).unwrap();
    api.input.flush().unwrap();
    api.input.rewind().unwrap();
    let input = xion_std::io::input(&mut api).unwrap();

    assert_eq!(input, "hello_world");
}

#[test]
fn print_end_line_replaced() {
    let runtime = run!(r#"print("hello world","!");"#;Runtime);
    assert_eq!(runtime.api().out, "hello world!".as_bytes())
}

#[test]
fn floating_point_math() {
    let s = r#"
let a =(5.0*1.1);
let b =(5.0/1.1);
let c =(5.0+1.1);
let d =(5.0-1.1);
let e =(5.0*2);
let f =(5.0/2);
let g =(5.0+2);
let h =(5.0-2);
let i =(5*2.0);
let j =(5/2.0);
let k =(5+2.0);
let l =(5-2.0);
let m =(5.0+"");
let n =(""+5.0);"#;
    let run = run!(s;Runtime);

    let expected = HashMap::from([
        ("a", 5.5),
        ("b", 4.545454545454545),
        ("c", 6.1),
        ("d", 3.9),
        ("e", 10.),
        ("f", 2.5),
        ("g", 7.0),
        ("h", 3.0),
        ("i", 10.),
        ("j", 2.5),
        ("k", 7.0),
        ("l", 3.0),
    ]);
    let mut expected: HashMap<String, Variable> = expected
        .into_iter()
        .map(|(k, v)| {
            (
                k.to_string(),
                Variable::new(
                    Value::Float(v),
                    RuntimeType {
                        ty: VariableType::Float,
                        nullable: false,
                    },
                )
                .unwrap(),
            )
        })
        .collect();
    expected.insert(
        String::from("m"),
        Variable::new(
            Value::String("5".to_string()),
            RuntimeType {
                ty: VariableType::String,
                nullable: false,
            },
        )
        .unwrap(),
    );
    expected.insert(
        String::from("n"),
        Variable::new(
            Value::String("5".to_string()),
            RuntimeType {
                ty: VariableType::String,
                nullable: false,
            },
        )
        .unwrap(),
    );

    assert!(
        run.get_current_scope()
            .variables
            .iter()
            .all(|(k, v)| expected.get(k).unwrap() == v)
    );
}

#[test]
fn test_nested_return() {
    let r = run!("if true {return true;} return false;");
    assert_eq!(Ok(Some(Value::Bool(true))), r);
}

#[test]
fn function_returns_from_nested_if() {
    let result = run!(
        "fn answer() -> int { if true { if true { return 7; }; }; return 9; } return answer();"
    );

    assert_eq!(Ok(Some(Value::Int(7))), result);
}

#[test]
fn test_class_static_var_access() {
    let r = run!("class TestTest{let static test = 3;} return TestTest.test;");
    assert_eq!(Ok(Some(Value::Int(3))), r);
}

#[test]
fn use_constructor_in_class_body() {
    use crate::class::ClassId;
    let mut run =
        run!("class TestTest{ let static test = TestTest();}  let s = TestTest.test; ";Runtime);
    let obj = crate::class::instantiate(&ClassId::new("TestTest"), Vec::new(), &mut run).unwrap();
    assert!(*run.get_scope_manager().get_var("s").unwrap().get_value() == Value::Object(obj));
}

#[test]
fn func_call_into_call() {
    // let ast = ast(vec![Name("test_fn"),LeftParen,RightParen,Dot,Name("func2"),LeftParen,RightParen,SemiColon]);

    let run = run!("class Not{ fn yet(x){return x+3;} } return Not().yet(2);");

    assert_eq!(Ok(Some(Value::Int(5))), run)
}
#[test]
fn func_call_into_field_access() {
    let run = run!("class Not{let yet = 0.4;} return Not().yet;");
    assert_eq!(Ok(Some(Value::Float(0.4))), run)
}
#[test]
fn field_access_into_func_call() {
    let run =
        run!("class Yet{fn c(){return 0;}}   class Not{let yet = Yet();} return Not().yet.c();");
    assert_eq!(Ok(Some(Value::Int(0))), run)
}

#[ignore]
#[test]
fn call_string_method() {
    let run = run!(r#"return "hello".len();"#);
    assert_eq!(Ok(Some(Value::Int(5))), run)
}

#[test]
fn var_declare_typed() {
    let run = run!("let n:int = 5;return n;");
    assert_eq!(Ok(Some(Value::Int(5))), run);
}
#[test]
fn var_type_reassign() {
    let run = run!("let n:int = 5; n=20;  return n;");
    assert_eq!(Ok(Some(Value::Int(20))), run);
}
#[test]
fn var_type_assign_null() {
    let run = run!("let n:int? = 5; n=null;  return n;");
    assert_eq!(Ok(Some(Value::Null)), run);
}

#[test]
fn var_typed_reassign_incorect_type() {
    let run = run!(r#"let n:String = "hi"; n=4; "#);
    assert!(matches!(
        run,
        Err(RuntimeError::VariableTypeError {
            expected_value: RuntimeType {
                ty: VariableType::String,
                nullable: false
            },
            actual_value: ValueType::Int
        })
    ))
}

#[test]
fn less_than_less_than() {
    let run = run!("return 1 < 2;");
    assert_eq!(Ok(Some(Value::Bool(true))), run)
}

#[test]
fn less_than_greater_than() {
    let run = run!("return 2 < 1;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn less_than_equal() {
    let run = run!("return 2 < 2;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn less_than_equal_less_than() {
    let run = run!("return 1 <= 2;");
    assert_eq!(Ok(Some(Value::Bool(true))), run);
}

#[test]
fn less_than_equal_equal() {
    let run = run!("return 2 <= 2;");
    assert_eq!(Ok(Some(Value::Bool(true))), run);
}

#[test]
fn less_than_equal_greater_than() {
    let run = run!("return 3 <= 2;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn greater_than_greater_than() {
    let run = run!("return 2 > 1;");
    assert_eq!(Ok(Some(Value::Bool(true))), run);
}

#[test]
fn greater_than_less_than() {
    let run = run!("return 1 > 2;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn greater_than_equal() {
    let run = run!("return 2> 2;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn greater_than_equal_greater() {
    let run = run!("return 2 >= 1;");
    assert_eq!(Ok(Some(Value::Bool(true))), run);
}

#[test]
fn greater_than_equal_equal() {
    let run = run!("return 2 >= 2;");
    assert_eq!(Ok(Some(Value::Bool(true))), run);
}

#[test]
fn greater_than_equal_less_than() {
    let run = run!("return 1 >= 2;");
    assert_eq!(Ok(Some(Value::Bool(false))), run);
}

#[test]
fn return_empty() {
    let run = run!("return; return 1;");
    assert_eq!(run, Ok(None))
}
#[test]
fn func_typed_params() {
    let run = run!(
        r#"
        fn greet(name:String){
            return name+"!";
        }
        return greet("john");
    "#
    );
    assert_eq!(Ok(Some(Value::String("john!".to_string()))), run)
}
#[test]
fn test_convert_to_int_function() {
    let run = run!("return int(1.2);");
    assert_eq!(Ok(Some(Value::Int(1))), run);
}

#[test]
fn optinal_function_var() {
    let run = run!(
        r#"
    fn greet(name:String,home_town:String?){
        if home_town==null {


            return "hi "+name;
        }
        return ("hi "+name+" from "+home_town);
    }
    let mary = greet("mary");
    return mary+" and "+greet("john","kansas city");
"#
    );
    assert_eq!(
        Ok(Some(Value::String(
            "hi mary and hi john from kansas city".to_string()
        ))),
        run
    )
}
#[test]
fn test_group_var_assign() {
    let r = run!("group X{int;String;} let a:X = 0; a=\"hello\"; ");
    assert!(r.is_ok())
}

#[test]
fn test_group_extend() {
    let r = run!("group X{int;String;} extend group X{bool;}  let a:X = 0; a=\"hello\"; a=true;");
    assert!(r.is_ok())
}
#[test]
fn test_group_var_assign_type_not_in_group() {
    let r = run!("group X{int;String;} let a:X = true;");
    assert!(r.is_err())
}

#[test]
fn string_multiply() {
    let r = run!(r#" return "n"*2;  "#);
    assert_eq!(Ok(Some(Value::String("nn".to_string()))), r);
}

#[test]
fn test_and_op_both_true() {
    let r = run!("return true&&true;");
    assert_eq!(Ok(Some(Value::Bool(true))), r);
}
#[test]
fn test_and_op_one_false() {
    let r = run!("return false&&true;");
    assert_eq!(Ok(Some(Value::Bool(false))), r);
}
#[test]
fn test_or_op_both_true() {
    let r = run!("return true||true;");
    assert_eq!(Ok(Some(Value::Bool(true))), r);
}
#[test]
fn test_or_op_one_true() {
    let r = run!("return true||false;");
    assert_eq!(Ok(Some(Value::Bool(true))), r);
}
#[test]
fn test_or_op_both_false() {
    let r = run!("return false&&false;");
    assert_eq!(Ok(Some(Value::Bool(false))), r);
}
#[test]
fn multiple_and_ops() {
    let r = run!("return true&&true&&false;");
    assert_eq!(Ok(Some(Value::Bool(false))), r)
}
#[test]
fn not_op_true() {
    let r = run!("return !true;");
    assert_eq!(Ok(Some(Value::Bool(false))), r)
}
#[test]
fn not_op_false() {
    let r = run!("return !false;");
    assert_eq!(Ok(Some(Value::Bool(true))), r)
}

#[test]
fn not_equal_does_equal() {
    let run = run!("return 1 != 1;");
    assert_eq!(Ok(Some(Value::Bool(false))), run)
}
#[test]
fn this_var_access() {
    let run = run!(
        "class Counter{let i = 0;fn up(i:int) -> void{this.i = this.i+i;}}let counter = Counter();counter.up(1);counter.up(1);return counter.i;"
    );
    assert_eq!(Ok(Some(Value::Int(2))), run);
}

#[test]
fn not_equal_does_not_equal() {
    let run = run!("return 1 != 2;");
    assert_eq!(Ok(Some(Value::Bool(true))), run)
}
#[test]
fn static_function() {
    let run = run!(
        "
        class A{ 
            static fn t()->int{
                    return 44;
                }
            } 
        return A.t();
        "
    );
    assert_eq!(Ok(Some(Value::Int(44))), run);
}
#[test]
fn function_access_global_item() {
    let run = run!("fn h()->void{print(2);} h();";Runtime);
    //0x32 is 2 in hex
    assert!(run.api().out.contains(&0x32))
}

///ai
#[test]
fn typed_function_return_accepts_matching_value() {
    assert_eq!(
        Ok(Some(Value::Int(42))),
        run!("fn answer() -> int { return 42; } return answer();")
    );
}
///ai
#[test]
fn typed_function_return_rejects_mismatched_value() {
    assert_eq!(
        Err(RuntimeError::VariableTypeError {
            actual_value: ValueType::String,
            expected_value: RuntimeType {
                ty: VariableType::Int,
                nullable: false,
            },
        }),
        run!(r#"fn answer() -> int { return "42"; } return answer();"#)
    );
}
///ai
#[test]
fn typed_function_return_requires_a_value() {
    assert_eq!(
        Err(RuntimeError::Other(
            "expects a return value but found none".into()
        )),
        run!("fn answer() -> int {} answer();")
    );
}
///ai
#[test]
fn nullable_function_return_accepts_null() {
    assert_eq!(
        Ok(Some(Value::Null)),
        run!("fn maybe() -> int? { return null; } return maybe();")
    );
}
///ai
#[test]
fn void_function_rejects_a_value() {
    assert_eq!(
        Err(RuntimeError::Other(
            "expected no return value but one was found".into()
        )),
        run!("fn answer() -> void { return 42; } answer();")
    );
}
///ai
#[test]
fn void_function_accepts_no_value() {
    assert_eq!(
        Ok(Some(Value::Int(42))),
        run!("fn answer() -> void {} answer(); return 42;")
    );
}
///ai
#[test]
fn untyped_function_can_return_a_value() {
    assert_eq!(
        Ok(Some(Value::Int(42))),
        run!("fn answer() { return 42; } return answer();")
    );
}
