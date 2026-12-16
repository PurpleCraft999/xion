use std::fmt::Display;

use crate::{
    Value,
    ast::VariableAttributes,
    class::ClassId,
    functions::FunctionHeader,
    group::GroupTypeHolder,
    runtime::{RuntimeError, RuntimeType},
    scope::ScopeManager,
    value::ValueType,
};

pub trait ToVariable {
    fn to_variable(self) -> Variable;
}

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
            Ok(variable_type.convert_value(value))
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
    pub fn attributes(&self) -> &VariableAttributes {
        &self.attributes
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
#[allow(dead_code)]
pub enum VariableType {
    String,
    Int,
    Float,
    Object(ClassId),
    Class(ClassId),
    Group(GroupTypeHolder),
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
            Self::Group(g) => write!(f, "Item of Group {}", g.id()),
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
            (Self::Float, Value::Int(_)) => true,
            (Self::Int, Value::Bool(_)) => true,
            (Self::Object(s), Value::Object(c)) => *s == *c.class(),
            (Self::Class(c), Value::Class(o)) => c == o,
            (Self::Group(g), other) => g.has_type(&other.type_string()),
            (Self::Any, Value::Null) => false,
            (Self::Any, _) => true,
            _ => false,
        }
    }
    pub fn convert_value(&self, value: Value) -> Value {
        match (self, value) {
            (Self::Float, Value::Int(i)) => Value::Float(i as f64),
            (Self::Group(g), value) if g.has_type(&value.type_string()) => {
                Value::Group(g.id().clone(), Box::new(value))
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
