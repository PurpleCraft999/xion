use std::fmt::Display;

use log::error;

use crate::{
    class::{ClassId, RuntimeClassInstance},
    group::GroupId,
    runtime::{Runtime, RuntimeError, RuntimeReturn},
    scope::ScopeManager,
};

use crate::ast::VariableAttributes;
use crate::runtime::RuntimeType;
use crate::variable::{ToVariable, Variable, VariableType};

macro_rules! compare_ops_function_gen {
    ($name:ident $($op:tt)+) => {
        pub fn $name(&self,other:&Self)->bool{
            match (self,other){
                (Self::Int(l),Self::Int(r))=> l $($op)+ r,
                (Self::Float(l),Self::Float(r)) => l $($op)+ r,
                (Self::Int(l),Self::Float(r)) => *l $($op)+ *r as i64,
                //< causes issues with generics
                (Self::Float(l),Self::Int(r)) => (*l as i64) $($op)+ *r,
                _ => false
            }
        }
    };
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
    pub fn type_string(&self) -> String {
        match self {
            Self::String(_) => "String".to_string(),
            Self::Array(_) => "Array".to_string(),
            Self::Bool(_) => "bool".to_string(),
            Self::Float(_) => "float".to_string(),
            Self::Int(_) => "int".to_string(),
            Self::Null => "null".to_string(),
            Self::Class(c) => c.to_string(),
            Self::Object(o) => o.class().to_string(),
            Self::Group(g, _) => g.to_string(),
        }
    }

    pub fn add(&self, other: &Value) -> Result<Value, MathError> {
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
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::Null => match other {
                Value::String(right) => Ok(Value::String(String::from("null") + right)),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            _ => unimplemented!(),
        }
    }
    pub fn sub(&self, other: &Value) -> Result<Value, MathError> {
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
    pub fn mul(&self, other: &Value) -> Result<Value, MathError> {
        match self {
            Value::Int(left) => match other {
                Value::Float(right) => Ok(Value::Float(*left as f64 * *right)),
                Value::Int(right) => Ok(Value::Int(*left * *right)),
                Value::String(right) => string_mult(right, *left).map(Value::String),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
            },
            Value::String(left) => match other {
                Value::Int(right) => string_mult(left, *right).map(Value::String),
                e => Err(MathError::InvalidTypeRight(e.value_type())),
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
    pub fn div(&self, other: &Value) -> Result<Value, MathError> {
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

            (Value::Int(_), e) => Err(MathError::InvalidTypeRight(e.value_type())),
            (e, Value::Int(_)) => Err(MathError::InvalidTypeLeft(e.value_type())),
            _ => unreachable!(
                "number ocupies both slots in previous brances therefore this cannot be reached"
            ),
        }
    }
    compare_ops_function_gen!(less_than_equal <=);
    compare_ops_function_gen!(less_than <);
    compare_ops_function_gen!(greater_than >);
    compare_ops_function_gen!(greater_than_equal >=);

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
    pub fn to_bool(&self) -> Option<bool> {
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
        runtime: &mut Runtime,
    ) -> RuntimeReturn {
        match self {
            Value::Object(obj) => obj.invoke_method(method_name, args, runtime),
            Value::Class(c) => {
                let func = runtime
                    .get_scope_manager()
                    .get_class_with_name(&*c)?
                    .static_methods
                    .get(method_name)
                    .ok_or(RuntimeError::DoesNotExist(format!(
                        "method {method_name} in class {c}"
                    )))?
                    .clone();
                // // let class = scope.get_class_with_name(&c)?;
                func.call(args, runtime)
                // Ok(None)
            }
            Value::Group(g, v) => {
                let group = runtime
                    .get_scope_manager()
                    .get_group(g)
                    .expect("the group must exist");
                if group.functions.contains_key(method_name) {
                    v.invoke_method(method_name, args, runtime)
                } else {
                    Err(RuntimeError::DoesNotExist(format!(
                        "method {method_name} in group {}",
                        group.name()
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
                .get_class_with_name(class)?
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
            Self::Group(_, v) => format!("{v}"),
        };
        write!(f, "{string_value}")
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Array(pub Vec<Value>);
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
#[derive(Debug, Clone, PartialEq)]
pub enum MathError {
    InvalidTypeLeft(ValueType),
    InvalidTypeRight(ValueType),
    UnexpectedNegativeInt,
    DivisionByZero,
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
