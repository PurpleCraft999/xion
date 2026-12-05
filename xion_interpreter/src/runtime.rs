use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt::{Debug, Display};
use std::ops::Deref;
use std::sync::Arc;

use log::{debug, error};

use crate::ast::{MathSign, Node};
use crate::ast::{Node::*, VariableAttributes};
use crate::class::{
    ClassDefinitionError, ClassId, ClassPath, RuntimeClass, RuntimeClassInstance, instantiate,
};
use crate::functions::{
    Function, FunctionHeader, FunctionReturn, NativeFunction, NonNativeFunction,
};
use crate::runtime::MathError::{InvalidTypeLeft, InvalidTypeRight};
// use crate::{ xion_std};

pub type RuntimeReturn = Result<Option<Value>, RuntimeError>;
// #[deprecated    ]
#[derive(Debug)]
pub struct Runtime {
    scope_manager: ScopeManager,
    // return_value: Option<FunctionReturn>,
}
impl Runtime {
    pub fn main() -> Self {
        let mut scope_manager = ScopeManager::new();
        {
            #[derive(Debug)]
            struct Print;
            impl NativeFunction for Print {
                fn call(&self, args: Vec<Value>) -> Result<Option<Value>, RuntimeError> {
                    print!(
                        "{}{}",
                        args[0],
                        args.get(1).get_or_insert(&Value::String("\n".to_string()))
                    );

                    Ok(None)
                }
            }

            scope_manager
                .get_current_scope_mut()
                .add_native_function("print", Arc::new(Print))
                .expect("no errors added print");
        }
        // if let Err(e) = scope.add_module("lang") {
        //     error!("error adding lang module: {e}");
        //     return Err("could not add the lang module to startup".to_string());
        // }
        // Ok(Self::with_scope_and_nodes(nodes, scope))
        Self {
            // nodes,
            scope_manager,
            // return_value: None,
        }
    }
    // pub fn with_scope_and_nodes(nodes: Vec<Node>, current_scope: Scope) -> Self {
    //     Self {
    //         nodes,
    //         current_scope,
    //         return_value: None,
    //     }
    // }

    pub fn get_current_scope_mut(&mut self) -> &mut Scope {
        self.scope_manager.get_current_scope_mut()
    }
    pub fn get_current_scope(&self) -> &Scope {
        self.scope_manager.get_current_scope()
    }
    pub fn get_scope_manager_mut(&mut self) -> &mut ScopeManager {
        &mut self.scope_manager
    }
    pub fn get_scope_manager(&self) -> &ScopeManager {
        &self.scope_manager
    }

    pub fn eval(&mut self, node: Node) -> RuntimeReturn {
        debug!("{node:?}");

        match node {
            VarDeclare {
                attributes,
                name,
                var_type,
                value,
            } => {
                let ty = self.parse_type(var_type.ty.as_deref())?;

                let value = self.eval(*value)?.ok_or(RuntimeError::RequireValue)?;

                let var = Variable::with_attributes(
                    value,
                    RuntimeType {
                        ty,
                        nullable: var_type.nullable,
                    },
                    attributes,
                )?;
                self.get_scope_manager_mut().add_var(name, var)?;

                Ok(None)
            }
            StringLiteral(str) => Ok(Some(Value::String(str))),
            VarRef(var) => self
                .scope_manager
                .get_var(&var)
                .map(|v| v.get_value().clone())
                .map(Some),
            // .with_var(&var, |v| v.get_value().clone())
            // .ok_or(RuntimeError::DoesNotExist(format!(
            //     "cannot get variable \"{var}\""
            // )))
            VarReasign { name, new_value } => {
                let new_value = self.eval(*new_value)?.ok_or(RuntimeError::RequireValue)?;
                // self.get_current_scope_mut()
                //     .with_var_mut(&name, |v| v.reassign_value(new_value))
                //     .ok_or(RuntimeError::DoesNotExist(format!(
                //         "variable {name} does not exist"
                //     )))
                //     .flatten()
                //     .map(|_| None)
                self.get_scope_manager_mut()
                    .get_var_mut(&name)?
                    .reassign_value(new_value)?;

                Ok(None)
            }
            NumberLiteral(num) => Ok(Some(Value::Int(num))),
            FloatLiteral(float) => Ok(Some(Value::Float(float))),
            Null => Ok(Some(Value::Null)),
            FnCall {
                name: func_name,
                arguments,
            } => {
                // if self.get_current_scope().name==func_name{

                // }

                //class constructor
                if let Ok(class) = self.scope_manager.get_class_with_name(&func_name) {
                    Ok(Some(Value::Object(instantiate(
                        &class.id(),
                        arguments,
                        self,
                    )?)))
                } else {
                    let arguments = self.eval_list(arguments)?;
                    let func = self
                        .get_scope_manager_mut()
                        .get_function(&func_name)?
                        .clone();
                    // .with_function(&func_name, |func| func.clone())
                    // .ok_or(DoesNotExist(format!(
                    //     "cannot call function \"{}\"",
                    //     func_name
                    // )))?;

                    //evaluates any variable names and the like

                    func.call(arguments, self)
                }
            }
            BoolLiteral(b) => Ok(Some(Value::Bool(b))),
            Node::Return(value) => {
                let value = if let Some(value) = value {
                    FunctionReturn::Value(self.eval(*value)?.ok_or(RuntimeError::RequireValue)?)
                } else {
                    FunctionReturn::NoReturnValue
                };
                self.get_scope_manager_mut().set_return_value(value);

                Ok(None)
            }
            Math { left, op, right } => {
                let left = self.eval(*left)?.ok_or(RuntimeError::RequireValue)?;
                let right = self.eval(*right)?.ok_or(RuntimeError::RequireValue)?;
                // if let Some(left) = left
                //     && let Some(right) = right
                {
                    let value = match op {
                        MathSign::Plus => left.add(&right),
                        MathSign::Minus => left.sub(&right),
                        MathSign::Multiply => left.mul(&right),
                        MathSign::Division => left.div(&right),
                    };
                    value.map(Some).map_err(RuntimeError::MathError)
                }
            }
            ArrayLiteral(vec) => Ok(Some(Value::Array(Array(self.eval_list(vec)?)))),
            MethodCall {
                var_name: _,
                method_name: _,
                args,
            } => {
                let _args = self.eval_list(args)?;
                // self.scope_manager.get_var(&var_name)

                Ok(None)
                // let method_scope = self.scope_manager.;
                // let s = self.get_current_scope_mut().with_var_mut(&var_name, |var| {
                //     var.get_value_mut()
                //         .invoke_method(&method_name, args, self)
                // });
                // match s {
                //     Some(v) => v,
                //     None => Err(RuntimeError::DoesNotExist(format!(
                //         "cannot invoke method \"{}\" on var \"{1}\" because var \"{1}\"",
                //         method_name, var_name
                //     ))),
                // }
            }
            FieldAccess {
                var_name,
                field_name,
            } => self
                .get_scope_manager()
                .get_var(&var_name)?
                .get_value()
                .get_field(&field_name, self.get_scope_manager())
                .map(Some),
            FieldReasign {
                var_name,
                field_name,
                new_value,
            } => {
                let new_value = self.eval(*new_value)?.ok_or(RuntimeError::RequireValue)?;
                self.get_scope_manager_mut()
                    .get_var_mut(&var_name)?
                    .get_value_mut()
                    .reassign_field(&field_name, new_value)?;
                // *v=new_value;
                Ok(None)
            }
            If { condition, body } => {
                let condition = self.eval(*condition)?.ok_or(RuntimeError::RequireValue)?;
                if let Some(b) = condition.to_bool() {
                    if b &&
                         let Some(return_value) = self.run(&body)?.return_value {
                            self.get_scope_manager_mut().set_return_value(return_value);
                        
                    }
                    Ok(None)
                } else {
                    Err(RuntimeError::TypeError {
                        actual_value: condition.value_type(),
                        expected_value: ValueType::Bool,
                    })
                }
            }
            IsEqual { left, right } => {
                let left = self.eval(*left)?;
                let right = self.eval(*right)?;

                Ok(Some(Value::Bool(left == right)))
            }
            NotEqual { left, right } => {
                let left = self.eval(*left)?;
                let right = self.eval(*right)?;

                Ok(Some(Value::Bool(left != right)))
            }
            CallChain { item: func, other } => {
                fn eval_other_node(
                    mut value: Value,
                    other: Node,
                    runtime: &mut Runtime,
                ) -> RuntimeReturn {
                    match other {
                        FnCall { name, arguments } => {
                            value.invoke_method(&name, runtime.eval_list(arguments)?, runtime)
                        }
                        CallChain { item: func, other } => {
                            // let value = runtime.eval(*func)?.ok_or(RuntimeError::RequireValue)?;

                            let value = eval_other_node(value, *func, runtime)?
                                .ok_or(RuntimeError::RequireValue)?;
                            eval_other_node(value, *other, runtime)
                        }
                        VarRef(field_name) => value
                            .get_field(&field_name, &runtime.scope_manager)
                            .map(Some),
                        VarReasign { name, new_value } => value
                            .reassign_field(
                                &name,
                                runtime
                                    .eval(*new_value)?
                                    .ok_or(RuntimeError::RequireValue)?,
                            )
                            .map(|_| None),
                        MethodCall {
                            var_name,
                            method_name,
                            args,
                        } => {
                            let mut field =
                                value.get_field(&var_name, runtime.get_scope_manager())?;
                            field.invoke_method(&method_name, runtime.eval_list(args)?, runtime)
                        }
                        _ => runtime.eval(other),
                    }
                }

                let value = self.eval(*func)?.ok_or(RuntimeError::RequireValue)?;

                eval_other_node(value, *other, self)
            }
            NewLine => Ok(None),
            FunctionHeader(_) => Ok(None),
            //these are early eval
            ClassDeclare { .. }
            | FnDeclare { .. }
            | Import(_)
            | Node::CreateGroup { .. }
            | ExtendGroup { .. } => Ok(None),
        }
    }
    fn early_eval(&mut self, node: Node) -> Result<(), RuntimeError> {
        match node {
            ClassDeclare {
                name: class_name,
                body,
            } => {
                // let scope = self.child_scoped_no_var();
                // scope.name=class_name.clone();

                // let (static_fields, body) = &body.into_iter().partition(
                //     |t| matches!(t,Node::VarDeclare { attributes,.. } if attributes.is_static()),
                // );
                let (static_fields, body):(Vec<Node>,Vec<Node>) = body.iter().cloned().partition(|t| matches!(t,Node::VarDeclare { attributes,.. } if attributes.is_static()));
                // warn!("here");
                let class_body = self.run_function(&body)?;
                // class_body.run()?;
                let path = ClassPath::new("".to_string(), class_name.clone());

                let _runtime_class = RuntimeClass::new(
                    path,
                    class_body.variables,
                    class_body.functions,
                    class_body.static_variables,
                )
                .map_err(RuntimeError::ClassDefinitionError)?;
                // self.get_scope_manager_mut().
                // self.get_current_scope_mut()
                //     .make_class(runtime_class, static_fields)?;
                self.define_class(_runtime_class, static_fields)?;
                // self.get_current_scope_mut().add_constructor(name)?;
                Ok(())
            }
            FnDeclare { header, body } => {
                // let parameters = params.into_iter().map_while(|(n,ty)|Some((n,self.parse_type(ty.ty.as_deref()).ok()?)))
                let header = self.convert_from_ast_header_to_runtime_header(header)?;
                self.get_scope_manager_mut()
                    .add_func(NonNativeFunction::new(header, body))?;
                Ok(())
            }
            Node::CreateGroup { name, body } => {
                let mut function_names = HashSet::new();
                let mut types: HashMap<String, VariableType> = HashMap::new();
                for item in body {
                    match item {
                        FunctionHeader(func) => {
                            let header = self.convert_from_ast_header_to_runtime_header(func)?;

                            for (ty, v) in &types {
                                if !v.has_method(&header, self.get_scope_manager()) {
                                    return Err(RuntimeError::DoesNotExist(format!(
                                        "method {:?} on type {ty}",
                                        header
                                    )));
                                }
                            }

                            function_names.insert(header.name);
                        }
                        VarRef(ty) => {
                            let var_ty: VariableType = self.parse_type(Some(&ty))?;

                            types.insert(ty, var_ty);
                        }
                        NewLine => (),
                        n => panic!("temp group making panic:{n:?}"),
                    }
                }

                self.get_scope_manager_mut().add_group(Group {
                    name,
                    function_names,
                    types,
                })?;

                Ok(())
            }
            ExtendGroup { .. } => {
                // self.get_current_scope().g
                println!("extend group");

                Ok(())
            }
            Import(_)=>panic!("not implented"),
            // Import(name) => self
            //     .get_current_scope_mut()
            //     .add_module(&name)
            //     .map_err(|e| Other(format!("import error: {e}"))),
            _ => Ok(()),
        }
    }
    pub fn define_class(
        &mut self,
        class: RuntimeClass,
        static_fields: Vec<Node>,
    ) -> Result<(), RuntimeError> {
        if self.get_scope_manager().has_identifier(class.name()) {
            return Err(RuntimeError::AlreadyExists(format!(
                "class {}",
                class.name()
            )));
        }
        // warn!("{:?}",class.fields);
        let name = class.name().to_owned();
        let id = class.id();
        self.get_current_scope_mut()
            .classes
            .insert(class.name().to_string(), class);

        let scope = self.run(&static_fields)?;
        self.get_current_scope_mut()
            .classes
            .get_mut(&name)
            .expect("the class was just made")
            .static_fields = scope.static_variables;
        self.get_scope_manager_mut().add_var(
            name,
            Variable::new_unchecked(
                Value::Class(id.clone()),
                RuntimeType {
                    ty: VariableType::Class(id),
                    nullable: false,
                },
                VariableAttributes::attr_static(),
            ),
        )?;

        Ok(())
    }

    fn convert_from_ast_header_to_runtime_header(
        &self,
        header: crate::ast::FunctionHeader,
    ) -> Result<FunctionHeader, RuntimeError> {
        let crate::ast::FunctionHeader {
            ret_type,
            parameters,
            name,
        } = header;
        let ret_type = match ret_type.ty.as_deref() {
            None => Some(RuntimeType {
                ty: VariableType::Any,
                nullable: false,
            }),
            Some("void") => None,
            Some(_) => Some(RuntimeType {
                ty: self.parse_type(ret_type.ty.as_deref())?,
                nullable: ret_type.nullable,
            }),
        };
        let mut params = Vec::new();
        for (name, ty) in parameters {
            let ty = RuntimeType {
                ty: self.parse_type(ty.ty.as_deref())?,
                nullable: ty.nullable,
            };
            params.push((name, ty));
        }
        Ok(FunctionHeader {
            name,
            parameters: params,
            ret_type,
        })
    }

    pub fn parse_type(
        &self,
        ty: Option<&str>,
        // var_name: &str,
    ) -> Result<VariableType, RuntimeError> {
        let ty = if let Some(ty) = ty {
            match ty {
                "int" => VariableType::Int,
                "String" => VariableType::String,
                "float" => VariableType::Float,
                "bool" => VariableType::Bool,
                "Any" => VariableType::Any,
                "Class" => VariableType::Class(self.scope_manager.get_class_with_name(ty)?.id()),
                group
                    if let group = GroupId(group.to_string())
                        && self.scope_manager.has_group(&group) =>
                {
                    VariableType::Group(
                        Box::new(self.scope_manager
                        .get_group(&group)
                        .expect("the group was just checked to exist").clone())
                            ,
                    )
                }
                _ => VariableType::Object(self.scope_manager.get_class_with_name(ty)?.id()),
            }
        } else {
            VariableType::Any
        };
        Ok(ty)
    }
    // ///makes a child scope
    // fn child_scope(&self) -> Scope {
    //     self.get_current_scope().child()
    // }
    // fn child_scoped_no_var(&self) -> Scope {
    //     let scope = {
    //         let mut scope = self.get_current_scope().clone();
    //         while !scope.variables.is_empty() {
    //             scope.variables = HashMap::new();
    //             // if let Some(s) = scope.parent_scope {
    //             //     scope = match s {
    //             //         ParentScope::Mut(m) => m.lock().expect("panicking").clone(),
    //             //         ParentScope::Normal(n) => *n,
    //             //     }
    //             // }
    //         }

    //         scope
    //     };

    //     Scope::with_parent(scope)
    // }

    fn eval_list(&mut self, vec: Vec<Node>) -> Result<Vec<Value>, RuntimeError> {
        let mut arguments = Vec::new();

        for node in vec {
            let eval = self.eval(node)?;
            if let Some(node) = eval {
                arguments.push(node)
            } else {
                return Err(RuntimeError::RequireValue);
            }
        }
        Ok(arguments)
    }
    ///parses functions and classes
    fn parse_ahead(&mut self, nodes: &[Node]) -> RuntimeReturn {
        for node in nodes {
            self.early_eval(node.clone())
                .map_err(|e| RuntimeError::Other(format!("error during early eval: {e}")))?;
        }
        Ok(None)
    }

    // pub fn run(&mut self, nodes: &[Node]) -> Result<Scope, RuntimeError> {
    //     self.parse_ahead(nodes)?;
    //     self.scope_manager.push_scope(ScopeKind::Block);
    //     // let nodes = std::mem::take(&mut self.nodes);
    //     for node in nodes {
    //         debug!("executing node:{node:?}");
    //         self.eval(node.clone())?;
    //         // if self.return_value.is_some() {
    //         //     break;
    //         // }
    //     }
    //     debug!("{self:?}");
    //     // Ok(match &self.return_value {
    //     //     Some(FunctionReturn::Value(v)) => FunctionReturn::Value(v.clone()),
    //     //     _ => FunctionReturn::None,
    //     // })
    //     Ok(self
    //         .scope_manager
    //         .pop_scope()
    //         .expect("we push a scope at the start"))
    //     // Ok(())
    // }
    pub fn run(&mut self, nodes: &[Node]) -> Result<Scope, RuntimeError> {
        self.run_inner(nodes, ScopeKind::Block, false)
    }
    pub fn run_function(&mut self, nodes: &[Node]) -> Result<Scope, RuntimeError> {
        self.run_inner(nodes, ScopeKind::Function, false)
    }

    pub fn run_inner(
        &mut self,
        nodes: &[Node],
        scope_kind: ScopeKind,
        is_main: bool,
    ) -> Result<Scope, RuntimeError> {
        if !is_main {
            self.get_scope_manager_mut().push_scope(scope_kind);
        }
        self.parse_ahead(nodes)?;

        for node in nodes {
            self.eval(node.clone())?;
            if self.get_current_scope().return_value.is_some() {
                break;
            }
        }
        debug!("{:?}", self.scope_manager);

        if !is_main {
            self.get_scope_manager_mut()
                .pop_scope()
                .ok_or(RuntimeError::Other("popped but not pushed".to_string()))
        } else {
            Ok(self.get_scope_manager().get_global_scope().clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeType {
    pub ty: VariableType,
    pub nullable: bool,
}
impl RuntimeType {
    pub fn can_accept(&self, value: &Value) -> bool {
        self.ty.can_accept(value) || (self.nullable && value == &Value::Null)
    }
}

#[xion_interpreter_proc_macros::value_helper(f64 => Value::Int(e) {Ok(e as f64)})]
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Int(i64),
    Bool(bool),
    Array(Array),
    Object(RuntimeClassInstance),
    Float(f64),
    Class(ClassId),
    Group(GroupId, Box<Value>),
    Null,
}
impl Value {
    fn type_string(&self) -> String {
        match self {
            Self::String(_) => "String".to_string(),
            Self::Array(_) => "Array".to_string(),
            Self::Bool(_) => "bool".to_string(),
            Self::Float(_) => "float".to_string(),
            Self::Int(_) => "int".to_string(),
            Self::Null => "null".to_string(),
            Self::Class(c) => c.to_string(),
            Self::Object(o) => o.class().to_string(),
            Self::Group(g, _) => g.0.to_string(),
        }
    }

    fn add(&self, other: &Value) -> Result<Value, MathError> {
        match self {
            Value::Bool(left) => match other {
                Value::String(right) => Ok(Value::String(left.to_string() + right)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::Int(left) => match other {
                Value::Float(right) => Ok(Value::Float(*left as f64 + *right)),
                Value::Int(right) => Ok(Value::Int(*left + *right)),
                Value::String(right) => Ok(Value::String(left.to_string() + right)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::String(left) => match other {
                Value::Bool(right) => Ok(Value::String(left.to_owned() + &(right.to_string()))),
                Value::Int(right) => Ok(Value::String(left.to_owned() + &(right.to_string()))),
                Value::String(right) => Ok(Value::String(left.to_owned() + right)),
                Value::Array(right) => Ok(Value::String(left.to_owned() + &right.to_string())),
                Value::Float(right) => Ok(Value::String(left.to_owned() + &right.to_string())),
                Value::Null => Ok(Value::String(left.to_owned() + "null")),
                Value::Object(right) => Ok(Value::String(left.to_owned() + &right.to_string())),
                _ => unimplemented!(),
            },
            Value::Array(left) => match other {
                Value::String(right) => Ok(Value::String(left.to_string() + right)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::Float(left) => match other {
                Value::Float(right) => Ok(Value::Float(*left + *right)),
                Value::Int(right) => Ok(Value::Float(*left + *right as f64)),
                Value::String(right) => Ok(Value::String(left.to_string() + right)),
                e => Err(InvalidTypeRight(e.value_type())),
            },
            Value::Null => match other {
                Value::String(right) => Ok(Value::String(String::from("null") + right)),
                e => Err(InvalidTypeRight(e.value_type())),
            },
            _ => unimplemented!(),
        }
    }
    fn sub(&self, other: &Value) -> Result<Value, MathError> {
        match self {
            Value::Int(left) => match other {
                Value::Float(right) => Ok(Value::Float(*left as f64 - *right)),
                Value::Int(right) => Ok(Value::Int(*left - *right)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::Float(left) => match other {
                Value::Float(right) => Ok(Value::Float(left - right)),
                Value::Int(right) => Ok(Value::Float(left - *right as f64)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },

            Value::Object(_) => unimplemented!(),
            e => Err(MathError::InvalidTypeLeft(e.value_type())),
        }
    }
    fn mul(&self, other: &Value) -> Result<Value, MathError> {
        match self {
            Value::Int(left) => match other {
                Value::Float(right) => Ok(Value::Float(*left as f64 * *right)),
                Value::Int(right) => Ok(Value::Int(*left * *right)),
                Value::String(right) => string_mult(right, *left).map(Value::String),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::String(left) => match other {
                Value::Int(right) => string_mult(left, *right).map(Value::String),
                e => Err(InvalidTypeRight(e.value_type())),
            },
            Value::Float(left) => match other {
                Value::Float(right) => Ok(Value::Float(left * right)),
                Value::Int(right) => Ok(Value::Float(*left * *right as f64)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::Object(_) => unimplemented!(),
            e => Err(MathError::InvalidTypeLeft(e.value_type())),
        }
    }
    fn div(&self, other: &Value) -> Result<Value, MathError> {
        match (self, other) {
            (Value::Int(left), Value::Int(right)) => {
                if *right == 0 {
                    Err(MathError::DivisionByZero)
                } else {
                    Ok(Value::Int(left / right))
                }
            }
            (Value::Int(left), Value::Float(right)) => {
                if *right == 0.0 {
                    Err(MathError::DivisionByZero)
                } else {
                    Ok(Value::Float(*left as f64 / right))
                }
            }
            (Value::Float(left), Value::Int(right)) => {
                if *right == 0 {
                    Err(MathError::DivisionByZero)
                } else {
                    Ok(Value::Float(left / *right as f64))
                }
            }
            (Value::Float(left), Value::Float(right)) => {
                if *right == 0.0 {
                    Err(MathError::DivisionByZero)
                } else {
                    Ok(Value::Float(left / right))
                }
            }

            (Value::Int(_), e) => Err(InvalidTypeRight(e.value_type())),
            (e, Value::Int(_)) => Err(InvalidTypeLeft(e.value_type())),
            _ => unreachable!(
                "number ocupies both slots in previous brances therefore this cannot be reached"
            ),
        }
    }
    pub fn value_type(&self) -> ValueType {
        match self {
            Self::Array(_) => ValueType::Array,
            Self::Bool(_) => ValueType::Bool,
            Self::Int(_) => ValueType::Int,
            Self::Object(_) => ValueType::Object,
            Self::String(_) => ValueType::String,
            Self::Float(_) => ValueType::Float,
            Self::Class(_) => ValueType::Class,
            Self::Null => ValueType::Null,
            Self::Group(..) => ValueType::Group,
        }
    }
    fn to_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(bool) => Some(*bool),
            Self::Int(num) => Some(*num != 0),

            _ => None,
        }
    }
    pub fn invoke_method(
        &mut self,
        method_name: &str,
        args: Vec<Value>,
        scope: &mut Runtime,
    ) -> RuntimeReturn {
        match self {
            Value::Object(obj) => obj.invoke_method(method_name, args, scope),
            // Value::String(str) => {
            //     let args = {
            //         let mut base = vec![Value::from(str.clone())];
            //         base.extend(args);
            //         base
            //     };
            //     use xion_std::string::*;
            //     match method_name {
            //         "len" => LenFn.call(args),
            //         _ => Err(RuntimeError::DoesNotExist(format!(
            //             "method {method_name} does not exist for string"
            //         ))),
            //     }
            // }
            Value::Group(g, v) => {
                let group = scope
                    .scope_manager
                    .get_group(g)
                    .expect("the group must exist");
                if group.function_names.contains(method_name) {
                    v.invoke_method(method_name, args, scope)
                } else {
                    Err(RuntimeError::DoesNotExist(format!(
                        "method {method_name} in group {}",
                        group.name
                    )))
                }
            }
            o => Err(RuntimeError::TypeError {
                actual_value: o.value_type(),
                expected_value: ValueType::Object,
            }),
        }
    }
    pub fn get_field(&self, field_name: &str, scope: &ScopeManager) -> Result<Value, RuntimeError> {
        match self {
            Value::Object(obj) => obj
                .get_field(field_name)
                .map(|v| v.get_value().clone())
                .ok_or(RuntimeError::DoesNotExist(format!(
                    "field {field_name} in class {}",
                    obj.class()
                ))),
            //static variables
            Value::Class(class) => scope
                .get_class_with_name(&class.to_string())?
                .get_static_field(field_name)
                .map(|s| s.get_value().clone())
                .ok_or(RuntimeError::DoesNotExist(format!(
                    "static field {field_name} in class {}",
                    class
                ))),

            v => Err(RuntimeError::TypeErrorMultiplePosibleValues {
                actual_value: v.value_type(),
                expected_values: vec![ValueType::Class, ValueType::Object],
            }),
        }
    }
    pub fn reassign_field(
        &mut self,
        field_name: &str,
        new_value: Value,
    ) -> Result<(), RuntimeError> {
        match self {
            Value::Object(obj) => obj.get_field_mut(field_name)?.reassign_value(new_value),
            // Value::Group(g,v )
            e => {
                error!(
                    "tried to reassigned field \"{field_name}\" on {}",
                    e.value_type()
                );
                Err(RuntimeError::TypeError {
                    actual_value: e.value_type(),
                    expected_value: ValueType::Object,
                })
            }
        }
    }
}

impl FromValue for Value {
    fn from_value(value: Value) -> Result<Self, RuntimeError>
    where
        Self: Sized,
    {
        Ok(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Array(Vec<Value>);
impl Display for Array {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Array{}", vec_to_string(&self.0))
    }
}

pub trait FromValue {
    fn from_value(value: Value) -> Result<Self, RuntimeError>
    where
        Self: Sized;
}
pub trait ToVariable {
    fn to_variable(self) -> Variable;
}

// impl From<Arc<dyn NativeClass>> for Value {
//     fn from(value: Arc<dyn NativeClass>) -> Self {
//         Value::Class(Class::Native(value))
//     }
// }
// impl FromValue for Arc<dyn NativeClass> {
//     fn from_value(value: Value) -> Result<Self, RuntimeError>
//     where
//         Self: Sized,
//     {
//         match value {
//             Value::Class(c) => match c {
//                 Class::Native(n) => Ok(n),
//                 Class::Runtime(_) => Err(RuntimeError::Other(
//                     "expected native class found runtime class".to_string(),
//                 )),
//             },
//             e => Err(RuntimeError::TypeError {
//                 actual_value: e.value_type(),
//                 expected_value: ValueType::Class,
//             }),
//         }
//     }
// }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueType {
    Array,
    Bool,
    Int,
    Object,
    String,
    Float,
    Class,
    Null,
    Group,
}
impl Display for ValueType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Array => "array",
                Self::Bool => "bool",
                Self::Class => "class",
                Self::Int => "int",
                Self::Float => "float",
                Self::Object => "object",
                Self::String => "string",
                Self::Null => "null",
                Self::Group => "group",
            }
        )
    }
}

pub fn vec_to_string<T: ToString>(vec: &Vec<T>) -> String {
    if vec.is_empty() {
        return String::from("[]");
    }

    let mut vec_str = String::from('[');
    for item in vec {
        vec_str += &item.to_string();
        vec_str.push(',');
    }
    vec_str.pop();
    vec_str.push(']');
    vec_str
}
fn string_mult(string: &str, int: i64) -> Result<String, MathError> {
    if int < 0 {
        Err(MathError::UnexpectedNegativeInt)
    } else {
        let mut new = String::new();
        for _ in 0..int {
            new += string;
        }
        Ok(new)
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string_value = match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(n) => n.to_string(),
            Self::String(s) => s.to_owned(),
            Self::Array(v) => v.to_string(),
            Self::Object(o) => o.to_string(),
            Self::Float(f) => f.to_string(),
            Self::Class(c) => format!("{c:?}"),
            Self::Null => "null".to_string(),
            Self::Group(g, _) => format!("Group {} item", g.0),
        };
        write!(f, "{string_value}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MathError {
    InvalidTypeLeft(ValueType),
    InvalidTypeRight(ValueType),
    UnexpectedNegativeInt,
    DivisionByZero,
}
// #[derive(Debug, Clone)]
// pub enum ParentScope {
//     Normal(Box<Scope>),
//     Mut(Arc<Mutex<Scope>>),
// }
// impl ParentScope {
//     fn with_var_mut<T>(&mut self, name: &str, c: impl FnOnce(&mut Variable) -> T) -> Option<T> {
//         match self {
//             ParentScope::Mut(p) => p.lock().ok()?.with_var_mut(name, c),
//             ParentScope::Normal(p) => p.with_var_mut(name, c),
//         }
//     }
//     fn with_var<T>(&self, name: &str, c: impl FnOnce(&Variable) -> T) -> Option<T> {
//         match self {
//             ParentScope::Mut(p) => p.lock().ok()?.with_var(name, c),
//             ParentScope::Normal(p) => p.with_var(name, c),
//         }
//     }
//     fn with_function<T>(&self, name: &str, c: impl FnOnce(&Function) -> T) -> Option<T> {
//         match self {
//             ParentScope::Mut(p) => p.lock().ok()?.with_function(name, c),
//             ParentScope::Normal(p) => p.with_function(name, c),
//         }
//     }
//     fn get_class(&self, name: &str) -> Option<Class> {
//         match self {
//             ParentScope::Mut(m) => m.lock().ok()?.get_class(name),
//             ParentScope::Normal(p) => p.get_class(name),
//         }
//     }
//     fn get_group(&self, name: &GroupId) -> Option<&Group> {
//         match self {
//             ParentScope::Mut(m) => m.lock().ok()?.get_group(name),
//             ParentScope::Normal(p) => p.get_group(name),
//         }
//     }
// }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    Global,
    Block,
    Function,
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub(crate) return_value: Option<FunctionReturn>,
    pub(crate) kind: ScopeKind,
    pub(crate) variables: HashMap<String, Variable>,
    pub(crate) static_variables: HashMap<String, Variable>,
    pub(crate) functions: HashMap<String, Function>,
    pub(crate) classes: HashMap<String, RuntimeClass>,
    pub(crate) groups: HashMap<GroupId, Group>,
}
impl Scope {
    pub fn new(kind: ScopeKind) -> Self {
        Self {
            return_value: None,
            kind,
            variables: HashMap::new(),
            functions: HashMap::new(),
            classes: HashMap::new(),
            static_variables: HashMap::new(),
            groups: HashMap::new(),
        }
    }
    pub fn into_return_value(self) -> Option<FunctionReturn> {
        self.return_value
    }
    // pub fn child(&self) -> Self {
    //     Self::with_parent(self.clone())
    // }
    pub fn is_global_name(&self, name: &str) -> bool {
        self.classes.contains_key(name)
            || self.functions.contains_key(name)
            || self.groups.contains_key(&GroupId(name.to_string()))
    }
    //this is kept temperarly
    pub fn add_native_function(
        &mut self,
        name: &str,
        func: Arc<dyn NativeFunction>,
    ) -> Result<(), RuntimeError> {
        if self.is_global_name(name) {
            Err(RuntimeError::AlreadyExists(format!(
                "cannot add native function \"{name}\""
            )))
        } else {
            self.functions
                .insert(name.to_owned(), Function::Native(func));
            Ok(())
        }
    }
}

#[derive(Debug,Default)]
pub struct ScopeManager {
    scopes: Vec<Scope>,
}
impl<'a> ScopeManager {
    pub fn new() -> Self {
        Self {
            scopes: vec![Scope::new(ScopeKind::Global)],
        }
    }
    pub fn get_current_scope(&self) -> &Scope {
        self.scopes.last().expect("always has a global scope")
    }
    pub fn get_current_scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("always has a global scope")
    }
    pub fn push_scope(&mut self, kind: ScopeKind) {
        self.scopes.push(Scope::new(kind));
    }
    pub fn get_global_scope(&self) -> &Scope {
        &self.scopes[0]
    }

    pub fn set_return_value(&mut self, value: FunctionReturn) {
        self.get_current_scope_mut().return_value = Some(value);
        // self.traverse_scopes_mut(|s|{s.return_value=Some(value.clone());Some(())}, String::new()).unwrap();
    }

    pub fn pop_scope(&mut self) -> Option<Scope> {
        if self.scopes.len() > 1 {
            // self.scopes.pop()
            let scope = self.scopes.pop()?;
            // self.get_current_scope_mut().return_value=scope.return_value.clone();

            Some(scope)
        } else {
            //only global scope left
            None
        }
    }
    fn traverse_scope_inner<I, R, F, T>(
        scope_iter: I,
        mut f: F,
        does_not_exist_msg: String,
    ) -> Result<T, RuntimeError>
    where
        I: DoubleEndedIterator<Item = R>,
        R: Deref<Target = Scope>,
        F: FnMut(R) -> Option<T>,
    {
        //this is broken functions add a extra scope to work
        let mut value = None;
        for scope in scope_iter.rev() {
            let can_access_variables = scope.kind != ScopeKind::Function;
            match scope.kind {
                ScopeKind::Block | ScopeKind::Function => {
                    if can_access_variables && let Some(x) = f(scope) {
                        value = Some(x);
                        break;
                    }
                }

                ScopeKind::Global => {
                    if let Some(x) = f(scope) {
                        value = Some(x);
                        break;
                    }
                }
            }
        }
        value.ok_or(RuntimeError::DoesNotExist(does_not_exist_msg))
    }

    fn traverse_scopes_mut<T, F: FnMut(&'a mut Scope) -> Option<T>>(
        &'a mut self,
        f: F,
        does_not_exist_msg: String,
    ) -> Result<T, RuntimeError> {
        Self::traverse_scope_inner(self.scopes.iter_mut(), f, does_not_exist_msg)
    }
    fn traverse_scopes<T, F: Fn(&'a Scope) -> Option<T>>(
        &'a self,
        f: F,
        does_not_exist_msg: String,
    ) -> Result<T, RuntimeError> {
        // Self::traverse_scope_inner(self.scopes.iter(), f, does_not_exist_msg)
        Self::traverse_scope_inner(self.scopes.iter(), f, does_not_exist_msg)
    }
    fn traverse_scopes_check<F: Fn(&'a Scope) -> bool>(&'a self, f: F) -> bool {
        self.traverse_scopes(|s| Some(f(s)), String::new())
            .unwrap_or(false)
    }

    pub fn has_identifier(&self, name: &str) -> bool {
        self.traverse_scopes_check(|s| {
            s.groups.contains_key(&GroupId::new(name))
                || s.classes.contains_key(name)
                || s.functions.contains_key(name)
        })
    }

    pub fn add_var(&mut self, name: String, var: Variable) -> Result<(), RuntimeError> {
        if self.traverse_scopes_check(|s| {
            s.static_variables.contains_key(&name) || s.variables.contains_key(&name)
        }) {
            // warn!("{:?}",self.scopes);
            return Err(RuntimeError::AlreadyExists(format!("variable {name}")));
        }

        if var.attributes.is_static() {
            self.get_current_scope_mut().static_variables.insert(name, var);
        } else {
            self.get_current_scope_mut().variables.insert(name, var);
        }
        Ok(())
    }

    pub fn get_var(&'a self, var_name: &str) -> Result<&'a Variable, RuntimeError> {
        self.traverse_scopes(
            |s| {
                s.variables
                    .get(var_name)
                    .or(s.static_variables.get(var_name))
            },
            format!("variable {var_name}"),
        )
    }
    pub fn get_group(&'a self, id: &GroupId) -> Result<&'a Group, RuntimeError> {
        self.traverse_scopes(|scope| scope.groups.get(id), format!("group id {id:?}"))
    }
    pub fn has_group(&self, id: &GroupId) -> bool {
        self.get_group(id).is_ok()
    }
    pub fn get_var_mut(&'a mut self, var_name: &str) -> Result<&'a mut Variable, RuntimeError> {
        self.traverse_scopes_mut(
            |s| s.variables.get_mut(var_name),
            format!("variable {var_name}"),
        )
    }
    pub fn get_function(&'a self, func_name: &str) -> Result<&'a Function, RuntimeError> {
        self.traverse_scopes(
            |scope| scope.functions.get(func_name),
            format!("function {func_name}"),
        )
    }
    pub fn get_class_with_name(
        &'a self,
        class_name: &str,
    ) -> Result<&'a RuntimeClass, RuntimeError> {
        self.traverse_scopes(
            |scope| scope.classes.get(class_name),
            format!("class {class_name}"),
        )
    }
    pub fn add_group(&mut self,group:Group)->Result<(), RuntimeError>{
        if self.has_identifier(&group.name) {
            return Err(RuntimeError::AlreadyExists(format!(
                "cannot add group name taken \"{}\"",group.name
            )));
        }
        self.get_current_scope_mut().groups.insert(GroupId(group.name.clone()), group);
        Ok(())
    }
    pub fn add_func(&mut self,func:NonNativeFunction)->Result<(), RuntimeError>{
                if self.has_identifier(func.name()) {
            return Err(RuntimeError::AlreadyExists(format!(
                "funtion {}",
                func.name()
            )));
        }

        self.get_current_scope_mut().functions
            .insert(func.name().to_owned(), Function::NonNative(func));
        Ok(())
    }

    // pub fn get_class_with_id(&self,class_id:&ClassId)->Re

    #[cfg(test)]
    pub fn with_var<T>(&self, name: &str, f: impl FnOnce(&Variable) -> T) -> Option<T> {
        Some(f(self.get_var(name).ok()?))
    }
}

// macro_rules! add_method {
//     ($name:ident) => {
//         impl<'a> ScopeManager{
//             pub fn $name()->

//         }
//     };
// }
// add_method!(hi);

// pub fn make_module(name: &str) -> Result<Scope, RuntimeError> {
//     fn parse_file(path: &Path) -> Result<Scope, RuntimeError> {
//         let nodes = lex_and_build_ast(
//             &fs::read_to_string(path)
//                 .map_err(RuntimeIoError)
//                 .map_err(RuntimeError::IoError)?,
//         )
//         .map_err(|e| {
//             RuntimeError::Other(format!(
//                 "while parsing module ran into parser or ast error: {e:?}"
//             ))
//         })?
//         .nodes;
//         // let mut run =
//         //     Runtime::with_scope_and_nodes(nodes, Scope::new(path.to_string_lossy().to_string()));
//         // run.run()?;
//         Ok(run.current_scope)
//     }
//     fn parse_path(path: &Path) -> Result<Scope, RuntimeError> {
//         let mut scope = Scope::new(path.to_string_lossy().to_string());
//         if path.is_file() {
//             scope.extend(parse_file(path)?)?
//         } else if path.is_dir() {
//             let dir = std::fs::read_dir(path)
//                 .map_err(RuntimeIoError)
//                 .map_err(RuntimeError::IoError)?
//                 .flatten();
//             for file in dir {
//                 let file_type = file
//                     .file_type()
//                     .map_err(|e| RuntimeError::Other(e.to_string()))?;
//                 if file_type.is_file() {
//                     scope.extend(parse_file(&file.path())?)?;
//                 } else if file_type.is_dir() {
//                     scope.extend(parse_path(&file.path())?)?
//                 } else {
//                     error!("expected only files and dirs");
//                     return Err(RuntimeError::Other(
//                         "expected only files in module folder".to_string(),
//                     ));
//                 }
//             }
//         }
//         Ok(scope)
//     }
//     if let Some(std) = xion_std::get_std_lib(name) {
//         return Ok(std);
//     }

//     let mut path = std::path::PathBuf::from(String::from("xlibs/") + name);
//     // debug!("module path {:?}",path);
//     path = std::env::current_dir()
//         .expect("get cwd also repleace this later")
//         .join(path);
//     if !path.exists() {
//         path.set_extension("xn");
//         if !path.exists() {
//             error!("path {path:?} does not exists");
//             return Err(RuntimeError::DoesNotExist(format!(
//                 "cannot import module \"{name}\""
//             )));
//         }
//     }

//     let mut scope = Scope::new(name.to_string());
//     match scope.extend(parse_path(&path)?) {
//         Ok(()) => (),
//         Err(e) => {
//             error!("module creation error: {e}");
//             return Err(e);
//         }
//     }
//     Ok(scope)
// }

#[derive(Debug, Clone)]
pub struct Variable {
    value: Value,
    variable_type: RuntimeType,
    attributes: VariableAttributes,
}
impl Variable {
    pub fn new(value: Value, ty: RuntimeType) -> Result<Self, RuntimeError> {
        let attrs = VariableAttributes::default();
        Self::with_attributes(value, ty, attrs)
    }
    //makes a varibale without checking type
    pub fn new_unchecked(value: Value, ty: RuntimeType, attributes: VariableAttributes) -> Self {
        Self {
            value,
            variable_type: ty,
            attributes,
        }
    }

    pub fn with_attributes(
        value: Value,
        ty: RuntimeType,
        attributes: VariableAttributes,
    ) -> Result<Self, RuntimeError> {
        let value = Self::value_is_valid(&ty, value)?;
        Ok(Self::new_unchecked(value, ty, attributes))
    }
    fn value_is_valid(variable_type: &RuntimeType, value: Value) -> Result<Value, RuntimeError> {
        if !variable_type.can_accept(&value) {
            Err(RuntimeError::VariableTypeError {
                expected_value: variable_type.to_owned(),
                actual_value: value.value_type(),
            })
        } else {
            Ok(variable_type.ty.convert_value(value))
        }
    }

    pub fn get_value(&self) -> &Value {
        &self.value
    }
    pub fn to_value(self) -> Value {
        self.value
    }
    pub fn reassign_value(&mut self, new_value: Value) -> Result<(), RuntimeError> {
        let new_value = Self::value_is_valid(&self.variable_type, new_value)?;
        self.value = new_value;
        Ok(())
    }
    pub fn value_type(&self) -> ValueType {
        self.value.value_type()
    }

    ///DO NOT CHANGE VALUE USE `Variable::reassign_value` INSTEAD
    pub fn get_value_mut(&mut self) -> &mut Value {
        &mut self.value
    }
}
impl PartialEq for Variable {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    name: String,
    function_names: HashSet<String>,
    types: HashMap<String, VariableType>,
}
impl Group{
    pub fn id(&self)->GroupId{
        GroupId(self.name.clone())
    }
}



#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GroupId(String);
impl GroupId {
    pub fn new(id: &str) -> Self {
        Self(id.to_string())
    }
}
impl std::fmt::Display for GroupId{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f,"{}",self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum VariableType {
    String,
    Int,
    Float,
    Object(ClassId),
    Class(ClassId),
    //box group temp
    Group(Box<Group>),
    Bool,
    Array,
    Any,
}
impl Display for VariableType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Object(o) => write!(f, "{}", o),
            Self::Any => write!(f, "Any"),
            Self::Array => write!(f, "Array"),
            Self::Bool => write!(f, "bool"),
            Self::Class(c) => write!(f, "Class<{}>", c),
            Self::Float => write!(f, "float"),
            Self::Int => write!(f, "int"),
            Self::String => write!(f, "String"),
            Self::Group(g) => write!(f, "Item of Group {}", g.name),
        }
    }
}
impl VariableType {
    pub fn can_accept(&self, other: &Value) -> bool {
        match (self, other) {
            (Self::String, Value::String(_)) => true,
            (Self::Array, Value::Array(_)) => true,
            (Self::Bool, Value::Bool(_)) => true,
            (Self::Float, Value::Float(_)) => true,
            (Self::Int, Value::Int(_)) => true,
            (Self::Object(s), Value::Object(c)) => *s == *c.class(),
            (Self::Class(c), Value::Class(o)) => c == o,
            (Self::Group(g), other) => g.types.contains_key(&other.type_string()),
            (Self::Any, Value::Null) => false,
            (Self::Any, _) => true,
            _ => false,
        }
    }
    pub fn convert_value(&self, value: Value) -> Value {
        match (self, value) {
            (Self::Float, Value::Int(i)) => Value::Float(i as f64),
            (Self::Group(g), value) if g.types.contains_key(&value.type_string()) => {
                Value::Group(GroupId(g.name.to_string()), Box::new(value))
            }
            (_, v) => v,
        }
    }
    pub fn has_method(&self, header: &FunctionHeader, scope_manager: &ScopeManager) -> bool {
        match self {
            Self::Object(o) => match scope_manager.get_class_with_name(&o.to_string()) {
                Err(_) => false,
                Ok(v) => v.has_method(header),
            },
            _ => false,
        }
    }
    // fn value_type(&self)->ValueType{
    //     match self{

    //     }
    // }
}

// #[derive(Debug, Clone, PartialEq)]
// #[allow(dead_code)]
// pub enum VariableType {
//     NonNull(VariableTypeNonNull),
//     Nullable(VariableTypeNonNull),
// }
// impl VariableType {
//     fn can_accept(&self, other: &Value) -> bool {
//         match self {
//             Self::Nullable(n) => n.can_accept(other) || other == &Value::Null,
//             Self::NonNull(n) => n.can_accept(other),
//         }
//     }
// }

#[derive(Debug, PartialEq)]
pub enum RuntimeError {
    DoesNotExist(String),
    AlreadyExists(String),
    RequireValue,
    MathError(MathError),
    Other(String),
    TypeError {
        actual_value: ValueType,
        expected_value: ValueType,
    },
    VariableTypeError {
        expected_value: RuntimeType,
        actual_value: ValueType,
    },
    TypeErrorMultiplePosibleValues {
        actual_value: ValueType,
        expected_values: Vec<ValueType>,
    },
    ClassDefinitionError(ClassDefinitionError),
    FnCallArgLengthMixMatch {
        function_name: String,
        expected: usize,
        found: usize,
    },
    IoError(RuntimeIoError),
}
#[derive(Debug)]
pub struct RuntimeIoError(std::io::Error);
impl PartialEq for RuntimeIoError {
    fn eq(&self, other: &Self) -> bool {
        //this is definitly broken in someway
        self.0.source().map(|e| e.to_string()) == other.0.source().map(|e| e.to_string())
            || self.0.raw_os_error() == self.0.raw_os_error()
            || self.0.kind() == self.0.kind()
    }
}

impl Display for RuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RuntimeError::DoesNotExist(value) => write!(f, "{value} does not exist"),
            RuntimeError::AlreadyExists(value) => write!(f, "{value} already exists"),
            RuntimeError::RequireValue => write!(f, "a value was required but eval was None"),
            RuntimeError::MathError(err) => write!(
                f,
                "while conducting a math equasion this error occurred {err:?}"
            ),
            RuntimeError::Other(o) => write!(f, "{o}"),
            RuntimeError::TypeError {
                actual_value,
                expected_value,
            } => write!(
                f,
                "a value of type {:?} was expected but a value of {:?} was found instead",
                expected_value, actual_value
            ),
            RuntimeError::TypeErrorMultiplePosibleValues {
                actual_value,
                expected_values,
            } => write!(
                f,
                "a type of {actual_value} was found but types {} were expected",
                vec_to_string(expected_values)
            ),
            RuntimeError::ClassDefinitionError(e) => write!(f, "{e}"),
            RuntimeError::FnCallArgLengthMixMatch {
                function_name,
                expected,
                found,
            } => write!(
                f,
                "when calling function {function_name} found {found} number of args but expected {expected} number of args"
            ),
            RuntimeError::VariableTypeError {
                expected_value,
                actual_value,
            } => write!(
                f,
                "expected type{} {} but found type {actual_value}",
                if expected_value.nullable {
                    " nullable"
                } else {
                    ""
                },
                expected_value.ty,
            ),
            RuntimeError::IoError(e) => write!(f, "interpreter ran into an io error {e:?}"),
        }
    }
}

#[cfg(test)]
#[path = "tests/runtime.rs"]
mod test;
