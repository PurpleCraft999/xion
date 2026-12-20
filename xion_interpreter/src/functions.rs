use std::rc::Rc;

use crate::{
    Value,
    ast::{Node, VariableAttributes},
    class::RuntimeClassInstance,
    runtime::{Api, Runtime, RuntimeError, RuntimeType},
    scope::ScopeKind,
    variable::Variable,
};

#[derive(Debug, Clone)]
pub enum Function {
    NonNative(Rc<NonNativeFunction>),
    Native(Rc<dyn NativeFunction>),
}
impl Function {
    fn call_inner(
        &self,
        args: Vec<Value>,
        runtime: &mut Runtime,
        reciver: Option<&mut RuntimeClassInstance>,
    ) -> crate::runtime::RuntimeReturn {
        match self {
            Self::NonNative(f) => f.call(args, runtime, reciver),
            Self::Native(f) => f.call(args, runtime.api_mut()),
        }
    }
    pub fn call(&self, args: Vec<Value>, runtime: &mut Runtime) -> crate::runtime::RuntimeReturn {
        self.call_inner(args, runtime, None)
    }
    pub fn call_method(
        &self,
        args: Vec<Value>,
        runtime: &mut Runtime,
        reciver: &mut RuntimeClassInstance,
    ) -> crate::runtime::RuntimeReturn {
        self.call_inner(args, runtime, Some(reciver))
    }
    pub fn has_header(&self, header: &FunctionHeader) -> bool {
        //toDo
        match self {
            Self::NonNative(f) => &f.header == header,
            Self::Native(f) => &f.get_header() == header,
        }
    }
    pub fn is_static(&self) -> bool {
        match self {
            Self::NonNative(f) => f.header.is_static,
            Self::Native(f) => f.get_header().is_static,
        }
    }
}

pub trait NativeFunction: std::fmt::Debug + Send + Sync {
    fn call(&self, args: Vec<Value>, api: &mut Api) -> Result<Option<Value>, RuntimeError>;
    fn get_header(&self) -> FunctionHeader {
        FunctionHeader {
            name: String::new(),
            parameters: vec![],
            ret_type: None,
            is_static: false,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionHeader {
    pub name: String,
    pub parameters: Vec<(String, RuntimeType)>,
    pub ret_type: Option<RuntimeType>,
    pub is_static: bool,
}
// impl Display for FunctionHeader{
//     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
//         write!(f,"fn {}({})",self.name,crate::runtime::vec_to_string(&self.parameters))
//     }
// }

#[derive(Debug, Clone)]
pub struct NonNativeFunction {
    header: FunctionHeader,
    body: Vec<Node>,
}
impl NonNativeFunction {
    pub fn new(header: FunctionHeader, body: Vec<Node>) -> Self {
        Self { header, body }
    }
    pub fn name(&self) -> &str {
        &self.header.name
    }

    fn call(
        &self,
        args: Vec<Value>,
        runtime: &mut Runtime,
        reciver: Option<&mut RuntimeClassInstance>,
    ) -> crate::runtime::RuntimeReturn {
        if args.len() > self.header.parameters.len() {
            return Err(RuntimeError::FnCallArgLengthMixMatch {
                function_name: self.name().to_string(),
                expected: self.header.parameters.len(),
                found: args.len(),
            });
        }

        runtime
            .get_scope_manager_mut()
            .push_scope(ScopeKind::Function);
        if let Some(ref this) = reciver {
            let id = this.class().clone();
            //safe because this is a keyword
            runtime.get_scope_manager_mut().add_var(
                "this".to_string(),
                Variable::new_unchecked(
                    Value::Object((*this).clone()),
                    RuntimeType {
                        ty: crate::variable::VariableType::Object(id),
                        nullable: false,
                    },
                    VariableAttributes::default(),
                ),
            )?;
        }
        for (i, (name, ty)) in self.header.parameters.iter().enumerate() {
            let name = name.to_owned();
            let nullable = ty.nullable;
            let ty = ty.ty.to_owned();
            // warn!("{name}");
            // let ty = runtime.parse_type(ty)?;
            let attr = VariableAttributes::default();

            let value = if i < args.len() {
                args[i].clone()
            } else {
                if !nullable {
                    return Err(RuntimeError::FnCallArgLengthMixMatch {
                        function_name: self.name().to_string(),
                        expected: self.header.parameters.len(),
                        found: args.len(),
                    });
                }
                Value::Null
            };
            let var = Variable::with_attributes(value, RuntimeType { ty, nullable }, attr)?;
            runtime
                .get_scope_manager_mut()
                .add_var(name, var)
                .expect("this is safe because these are the first vars made");
        }
        let scope = runtime.run(&self.body, ScopeKind::Block)?;
        if let Some(this) = reciver {
            let var = runtime.get_scope_manager_mut().take_var("this")?;
            match var.to_value() {
                Value::Object(r) => *this = r,
                v => {
                    return Err(RuntimeError::Other(format!(
                        "value of varible this was somehow change to type {v} in method {} in class {}",
                        self.header.name,
                        this.class()
                    )));
                }
            }
        }

        runtime.get_scope_manager_mut().pop_scope();
        // runtime.get_scope_manager_mut().pop_scope();

        // runtime.get_current_scope_mut().return_value=_scope.return_value;
        let log_target = &("function call: ".to_string() + &self.header.name);
        // let ret_value = runtime.run(&[]).map(|v| v.as_value())?;
        //toDO fix
        match (&self.header.ret_type, scope.return_value) {
            (None, None) => Ok(None),
            (None, Some(FunctionReturn::NoReturnValue)) => Ok(None),
            (None, Some(FunctionReturn::Value(_))) => {
                log::error!(target:log_target,"expected no return value but found one");
                Err(RuntimeError::Other(
                    "expected no return value but one was found".into(),
                ))
            }
            //todo fix
            (Some(ret_type), Some(FunctionReturn::Value(ret))) if ret_type.can_accept(&ret) => {
                Ok(Some(ret_type.convert_value(ret)))
            }
            (Some(ret_type), Some(FunctionReturn::Value(ret))) => {
                log::error!(target:log_target,"return type does not match delcared type");
                Err(RuntimeError::VariableTypeError {
                    actual_value: ret.value_type(),
                    expected_value: ret_type.clone(),
                })
            }
            (Some(_), Some(FunctionReturn::NoReturnValue) | None) => {
                log::error!(target:log_target,"expects a return value but found none");
                Err(RuntimeError::Other(
                    "expects a return value but found none".into(),
                ))
            }
        }
    }
}
#[derive(Debug, Clone)]
pub enum FunctionReturn {
    Value(Value),
    NoReturnValue,
}
impl FunctionReturn {
    pub fn as_value(self) -> Option<Value> {
        match self {
            Self::Value(v) => Some(v),
            Self::NoReturnValue => None,
        }
    }
}
