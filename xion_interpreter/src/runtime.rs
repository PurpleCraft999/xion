#[path = "runtime_api.rs"]
mod runtime_api;
use crate::group::{Group, GroupId};
use crate::scope::{Scope, ScopeKind, ScopeManager};
use crate::variable::{Variable, VariableType};
use log::debug;
pub use runtime_api::Api;
use std::collections::HashMap;
use std::error::Error;
use std::fmt::{Debug, Display};

use crate::Value;
use crate::ast::{BoolOp, CompareOp, MathSign, Node};
use crate::ast::{Node::*, VariableAttributes};
use crate::class::{ClassDefinitionError, ClassPath, RuntimeClass, instantiate};
use crate::functions::{FunctionHeader, FunctionReturn, NonNativeFunction};
use crate::value::{Array, ValueType, vec_to_string};
pub type RuntimeReturn = Result<Option<Value>, RuntimeError>;

pub struct Runtime {
    scope_manager: ScopeManager,
    api: Api,
}
impl Runtime {
    pub fn main() -> Result<Self, RuntimeError> {
        let mut scope_manager = ScopeManager::new();
        scope_manager.add_library("lang")?;

        let api = Api::default();

        Ok(Self { scope_manager, api })
    }

    pub fn get_current_scope_mut(&mut self) -> &mut Scope {
        self.get_scope_manager_mut().get_current_scope_mut()
    }
    pub fn get_current_scope(&self) -> &Scope {
        self.get_scope_manager().get_current_scope()
    }
    pub fn get_scope_manager_mut(&mut self) -> &mut ScopeManager {
        &mut self.scope_manager
    }
    pub fn get_scope_manager(&self) -> &ScopeManager {
        &self.scope_manager
    }

    pub fn api_mut(&mut self) -> &mut Api {
        &mut self.api
    }
    pub fn api(&self) -> &Api {
        &self.api
    }

    pub fn eval(&mut self, node: Node) -> Result<Option<Value>, RuntimeError> {
        debug!("{node:?}");

        match node {
            VarDeclare {
                attributes,
                name,
                var_type,
                value,
            } => {
                let ty = self.parse_type(var_type.ty.as_deref())?;

                let value = self.eval_expect_value(*value)?;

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
                .get_scope_manager()
                .get_var(&var)
                .map(|v| v.get_value().clone())
                .map(Some),
            // .with_var(&var, |v| v.get_value().clone())
            // .ok_or(RuntimeError::DoesNotExist(format!(
            //     "cannot get variable \"{var}\""
            // )))
            VarReasign { name, new_value } => {
                let new_value = self.eval_expect_value(*new_value)?;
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
                if let Ok(class) = self.get_scope_manager().get_class_with_name(&*func_name) {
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
                    FunctionReturn::Value(self.eval_expect_value(*value)?)
                } else {
                    FunctionReturn::NoReturnValue
                };
                self.get_scope_manager_mut().set_return_value(value);

                Ok(None)
            }
            Math { left, op, right } => {
                let left = self.eval_expect_value(*left)?;
                let right = self.eval_expect_value(*right)?;

                let value = match op {
                    MathSign::Plus => left.add(&right),
                    MathSign::Minus => left.sub(&right),
                    MathSign::Multiply => left.mul(&right),
                    MathSign::Division => left.div(&right),
                };
                value.map(Some).map_err(RuntimeError::MathError)
            }
            ArrayLiteral(vec) => Ok(Some(Value::Array(Array(self.eval_list(vec)?)))),
            MethodCall {
                var_name,
                method_name,
                args,
            } => {
                let args = self.eval_list(args)?;
                // self.scope_manager.get_var(&var_name)
                // println!("scope_manager:{:?}",self.get_scope_manager());
                let mut value = self
                    .get_scope_manager()
                    .get_var(&var_name)?
                    .get_value()
                    .clone();
                // warn!("this value is {value}");
                let res = value.invoke_method(&method_name, args, self);
                println!("method result is {res:?}");
                // we just took the value from here so its safe to assign it here again
                // cant asign to static variables
                if !self
                    .get_scope_manager()
                    .get_var(&var_name)?
                    .attributes()
                    .is_static()
                {
                    *self
                        .get_scope_manager_mut()
                        .get_var_mut(&var_name)
                        .expect("non static var")
                        .get_value_mut() = value;
                }

                res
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
                let new_value = self.eval_expect_value(*new_value)?;
                self.get_scope_manager_mut()
                    .get_var_mut(&var_name)?
                    .get_value_mut()
                    .reassign_field(&field_name, new_value)?;
                // *v=new_value;
                Ok(None)
            }
            If { condition, body } => {
                let condition = self.eval_expect_value(*condition)?;
                if let Some(b) = condition.to_bool() {
                    if b && let Some(return_value) = self.run(&body, ScopeKind::Block)?.return_value
                    {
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
                            // let value = runtime.eval(*func)?;

                            let value = eval_other_node(value, *func, runtime)?
                                .ok_or(RuntimeError::RequireValue)?;
                            eval_other_node(value, *other, runtime)
                        }
                        VarRef(field_name) => value
                            .get_field(&field_name, runtime.get_scope_manager())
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

                let value = self.eval_expect_value(*func)?;

                eval_other_node(value, *other, self)
            }
            Node::BoolOp { left, op, right } => {
                let mut convert = |node: Box<Node>| -> Result<bool, RuntimeError> {
                    let value = self.eval_expect_value(*node)?;
                    value
                        .to_bool()
                        .ok_or(RuntimeError::TypeErrorMultiplePosibleValues {
                            actual_value: value.value_type(),
                            expected_values: Self::BOOLABLE_TYPES.to_vec(),
                        })
                };

                let left = convert(left)?;

                Ok(Some(match op {
                    BoolOp::And => Value::Bool(left && convert(right)?),
                    BoolOp::Or => Value::Bool(left || convert(right)?),
                }))
            }
            Node::CompOp { left, op, right } => {
                // Err(RuntimeError::Unimplemented("comparisons".to_string()))
                let left = self.eval_expect_value(*left)?;
                let right = self.eval_expect_value(*right)?;
                let res = match op {
                    CompareOp::LessThan => left.less_than(&right),
                    CompareOp::LessThanEqual => left.less_than_equal(&right),
                    CompareOp::GreaterThan => left.greater_than(&right),
                    CompareOp::GreaterThanEqual => left.greater_than_equal(&right),
                };
                Ok(Some(Value::Bool(res)))
            }
            Node::Not(value) => {
                let value = self.eval_expect_value(*value)?;
                Ok(Some(Value::Bool(!value.to_bool().ok_or(
                    RuntimeError::TypeErrorMultiplePosibleValues {
                        actual_value: value.value_type(),
                        expected_values: Self::BOOLABLE_TYPES.to_vec(),
                    },
                )?)))
            }
            NewLine => Ok(None),
            FunctionHeader(_) => Ok(None),
            //these are early eval
            ClassDeclare { .. }
            | FnDeclare { .. }
            | Import(_)
            | CreateGroup { .. }
            | ExtendGroup { .. } => Ok(None),
        }
    }
    const BOOLABLE_TYPES: [ValueType; 2] = [ValueType::Bool, ValueType::Int];
    fn eval_expect_value(&mut self, node: Node) -> Result<Value, RuntimeError> {
        self.eval(node)?.ok_or(RuntimeError::RequireValue)
    }
    fn early_eval(&mut self, node: Node) -> Result<(), RuntimeError> {
        match node {
            ClassDeclare {
                name: class_name,
                body,
            } => {
                let (static_fields, body): (Vec<Node>, Vec<Node>) = body.iter().cloned().partition(
                    |t| matches!(t,Node::VarDeclare { attributes,.. } if attributes.is_static()),
                );
                let mut class_body = self.run(&body, ScopeKind::Block)?;
                let static_methods = class_body
                    .functions
                    .extract_if(|_, v| v.is_static())
                    .collect();
                let path = ClassPath::new("".to_string(), class_name.clone());

                let runtime_class = RuntimeClass::new(
                    path,
                    class_body.variables,
                    class_body.functions,
                    class_body.static_variables,
                    static_methods,
                )
                .map_err(RuntimeError::ClassDefinitionError)?;

                self.define_class(runtime_class, static_fields)?;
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
                let mut function_names = HashMap::new();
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

                            function_names.insert(header.name.clone(), header);
                        }
                        VarRef(ty) => {
                            if !function_names.is_empty() {
                                return Err(RuntimeError::GroupErrDefineTypeAfterFunctions);
                            }

                            let var_ty: VariableType = self.parse_type(Some(&ty))?;

                            types.insert(ty, var_ty);
                        }
                        NewLine => (),
                        n => {
                            return Err(RuntimeError::Other(format!(
                                "node {n:?} was found in a group"
                            )));
                        }
                    }
                }

                self.get_scope_manager_mut()
                    .add_group(Group::new(types, function_names, name))?;

                Ok(())
            }
            //the clippt solution does not work
            #[allow(clippy::iter_kv_map)]
            ExtendGroup { name, body } => {
                let mut tys = Vec::new();

                //collects all vars
                for node in body {
                    if let Node::VarRef(s) = node {
                        let ty = self.parse_type(Some(&s))?;
                        tys.push((s, ty));
                    }
                }
                let group = self
                    .get_scope_manager_mut()
                    .get_group_mut(&GroupId::new(&name))?;

                let funcs = group
                    .functions
                    .iter()
                    .map(|(_, f)| f)
                    .cloned()
                    .collect::<Vec<_>>();
                let mut valid_tys = Vec::new();
                for (s, ty) in tys {
                    if funcs
                        .iter()
                        .all(|fh| ty.has_method(fh, self.get_scope_manager()))
                    {
                        valid_tys.push((s, ty));
                    }
                }

                for (s, ty) in valid_tys {
                    self.get_scope_manager_mut()
                        .get_group_mut(&GroupId::new(&name))?
                        .add_type(s, ty);
                }

                Ok(())
            }
            Import(name) => self.get_scope_manager_mut().add_library(&name),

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

        let scope = self.run(&static_fields, ScopeKind::ClassBody)?;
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
            static_func,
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
            is_static: static_func,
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
                "Class" => {
                    VariableType::Class(self.get_scope_manager().get_class_with_name(ty)?.id())
                }
                group
                    if let group = GroupId::new(group)
                        && self.get_scope_manager().has_group(&group) =>
                {
                    VariableType::Group(
                        self.get_scope_manager()
                            .get_group(&group)
                            .expect("the group was just checked to exist")
                            .types
                            .clone(),
                    )
                }
                _ => VariableType::Object(self.get_scope_manager().get_class_with_name(ty)?.id()),
            }
        } else {
            VariableType::Any
        };
        Ok(ty)
    }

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

    pub fn run(&mut self, nodes: &[Node], scope: ScopeKind) -> Result<Scope, RuntimeError> {
        self.run_inner(nodes, scope, false)
    }
    // pub fn run_function(&mut self, nodes: &[Node]) -> Result<Scope, RuntimeError> {
    //     self.run_inner(nodes, ScopeKind::Function, false)
    // }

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
        // warn!("starting rnu");
        for node in nodes {
            // warn!("running {node:?}");
            self.eval(node.clone())?;
            if self.get_current_scope().return_value.is_some() {
                // warn!("returning value");
                break;
            }
        }
        // warn!("ending rnu");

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
    pub fn convert_value(&self, value: Value) -> Value {
        self.ty.convert_value(value)
    }
}

#[derive(Debug, PartialEq)]
pub enum RuntimeError {
    DoesNotExist(String),
    AlreadyExists(String),
    RequireValue,
    MathError(crate::value::MathError),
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
    GroupErrDefineTypeAfterFunctions,
    Unimplemented(String),
    IoError(RuntimeIoError),
}
#[derive(Debug)]
pub struct RuntimeIoError(pub std::io::Error);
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
            RuntimeError::GroupErrDefineTypeAfterFunctions => {
                write!(f, "a type was defined after a function in a group")
            }
            RuntimeError::IoError(e) => write!(f, "interpreter ran into an io error {e:?}"),
            RuntimeError::Unimplemented(msg) => {
                write!(f, "feature {msg} is not currently implemented")
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/runtime.rs"]
mod test;
