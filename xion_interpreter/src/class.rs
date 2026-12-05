use log::error;

use crate::ast::VariableAttributes;
use crate::runtime::Runtime;
use crate::{
    Value,
    functions::{Function, FunctionHeader},
    runtime::{RuntimeError, RuntimeReturn, Scope, Variable},
};
use std::collections::{HashMap, HashSet};
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct RuntimeClass {
    pub(crate) class_path: ClassPath,
    pub(crate) fields: HashMap<String, Variable>,
    pub(crate) methods: HashMap<String, Function>,
    pub(crate) static_fields: HashMap<String, Variable>,
}
impl RuntimeClass {
    pub fn new(
        class_path: ClassPath,
        fields: HashMap<String, Variable>,
        methods: HashMap<String, Function>,
        static_fields: HashMap<String, Variable>,
    ) -> Result<Self, ClassDefinitionError> {
        Self::verify_field_names(&fields.keys().collect())?;
        Self::verify_field_names(&static_fields.keys().collect())?;

        if let Some((k, _)) = fields.iter().find(|(k, _)| static_fields.contains_key(*k)) {
            return Err(ClassDefinitionError::FieldNameDuplicate(k.to_owned()));
        }

        Ok(Self {
            class_path,
            fields,
            methods,
            static_fields,
        })
    }

    pub fn name(&self) -> &str {
        self.class_path.name()
    }
    pub fn id(&self) -> ClassId {
        ClassId(self.name().to_string())
    }
    pub fn get_static_field(&self, field_name: &str) -> Option<&Variable> {
        self.static_fields.get(field_name)
    }
    pub fn has_method(&self, header: &FunctionHeader) -> bool {
        let Some(meth) = self.methods.get(&header.name) else {
            return false;
        };
        meth.has_header(header)
    }

    // pub fn instantiate(
    //     &self,
    //     arguments: Vec<crate::ast::Node>,
    //     runtime:&mut Runtime
    // ) -> Result<RuntimeClassInstance, RuntimeError> {
    //     let mut instance = RuntimeClassInstance {
    //         class:ClassId(self.name().to_string()),
    //         fields: self.fields.clone(),
    //     };
    //     log::debug!("instantiating class {self:?}");
    //     let nodes =
    //         constructer(runtime.get_scope_manager_mut(), &self.class_path, arguments, self.fields.clone());
    //     // runtime.run()?;
    //         runtime.run(&nodes)?;
    //     instance.set_fields(runtime.get_current_scope().variables.clone());
    //     Ok(instance)
    // }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassId(#[cfg(test)] pub String, #[cfg(not(test))] String);

impl std::fmt::Display for ClassId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

pub fn instantiate(
    class_id: &ClassId,
    arguments: Vec<crate::ast::Node>,
    runtime: &mut Runtime,
) -> Result<RuntimeClassInstance, RuntimeError> {
    let class = runtime
        .get_scope_manager()
        .get_class_with_name(&class_id.0)?;
    let mut instance = RuntimeClassInstance {
        class: class.id(),
        fields: class.fields.clone(),
    };

    log::debug!("instantiating class {class:?}");
    constructer(runtime, arguments, &mut instance)?;

    log::debug!("instantiated class {instance:?}");

    Ok(instance)
}

pub fn constructer(
    runtime: &mut Runtime,
    // _path: &ClassPath,
    arguments: Vec<crate::ast::Node>,
    instance: &mut RuntimeClassInstance,
) -> Result<(), RuntimeError> {
    runtime
        .get_scope_manager_mut()
        .push_scope(crate::runtime::ScopeKind::Block);
    let mut evaluated_args: Vec<(String, Value)> = Vec::with_capacity(arguments.len());

    for arg in arguments {
        match arg {
            crate::ast::Node::VarReasign { name, new_value } => {
                let val = runtime
                    .eval(*new_value)?
                    .ok_or(RuntimeError::RequireValue)?;
                evaluated_args.push((name, val));
            }
            _ => {
                error!(target:&format!("{}Constructer",instance.class()),"invalid node in argument list")
            }
        }
    }
    for (field_name, val) in evaluated_args {
        instance.get_field_mut(&field_name)?.reassign_value(val)?;
    }
    runtime.get_scope_manager_mut().pop_scope();

    Ok(())
}

impl PartialEq for RuntimeClass {
    fn eq(&self, other: &Self) -> bool {
        self.class_path == other.class_path
    }
}
impl RuntimeClass {
    fn verify_field_names(fields: &HashSet<&String>) -> Result<(), ClassDefinitionError> {
        let reserved_field_names = ["class".to_string()];
        for name in reserved_field_names {
            if fields.contains(&name) {
                return Err(ClassDefinitionError::ReservedFieldName(name.to_string()));
            }
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
pub enum ClassDefinitionError {
    ReservedFieldName(String),
    FieldNameDuplicate(String),
}
impl Display for ClassDefinitionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReservedFieldName(e) => write!(f, "reserved field name \"{e}\" used in class "),
            Self::FieldNameDuplicate(name) => write!(
                f,
                "two or more fields with the name {name} are defined in this class"
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeClassInstance {
    class: ClassId,
    fields: HashMap<String, Variable>,
}
impl RuntimeClassInstance {
    pub fn invoke_method(
        &mut self,
        name: &str,
        args: Vec<Value>,
        runtime: &mut Runtime,
    ) -> RuntimeReturn {
        let Some(method) = runtime
            .get_scope_manager_mut()
            .get_class_with_name(&self.class.0)?
            .methods
            .get(name)
            .cloned()
        else {
            return Err(RuntimeError::DoesNotExist(name.to_owned()));
        };
        // let mut scope = Scope::with_parent(scope);
        // scope.variables = std::mem::take(&mut self.fields);
        // let scope = Arc::new(Mutex::new(scope));

        // let scope = Scope::with_mutable_parent(scope);
        let result = method.call(args, runtime);
        // match scope.parent_scope {
        //     Some(p) => match p {
        //         ParentScope::Mut(m) => {
        //             self.fields = {
        //                 let loc = m.lock().expect("we are already panicing");
        //                 loc.variables.clone()
        //             }
        //         }
        //         ParentScope::Normal(_) => panic!("parent was set to mut"),
        //     },
        //     None => panic!("we set a parent"),
        // };
        result
    }
    pub fn get_field(&self, name: &str) -> Option<&Variable> {
        self.fields.get(name)
    }
    pub fn name(&self) -> &str {
        &self.class.0
    }

    pub fn get_field_mut(&mut self, name: &str) -> Result<&mut Variable, RuntimeError> {
        self.fields
            .get_mut(name)
            .ok_or(RuntimeError::DoesNotExist(format!(
                "field {name} of class {:?}",
                self.class
            )))
    }
    pub fn set_fields(&mut self, new: HashMap<String, Variable>) {
        self.fields = new;
    }
    pub fn class(&self) -> &ClassId {
        &self.class
    }
}

impl PartialEq for RuntimeClassInstance {
    fn eq(&self, other: &Self) -> bool {
        self.class == other.class && map_equal(&self.fields, &other.fields)
    }
}

impl std::fmt::Display for RuntimeClassInstance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut fields = String::new();
        for (name, var) in &self.fields {
            fields += name;
            fields.push(':');
            fields += &var.get_value().to_string();
            fields.push(',');
        }
        fields.pop();

        write!(f, "{}Instance {{ fields:[{fields}] }}", self.class.0)
    }
}

fn map_equal<K: Eq + Hash, V: PartialEq>(one: &HashMap<K, V>, two: &HashMap<K, V>) -> bool {
    one.iter()
        .all(|(k, v)| two.get(k).filter(|v2| *v2 == v).is_some())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassPath {
    path: String,
    name: String,
}

impl ClassPath {
    pub fn new(module_name: String, class_name: String) -> Self {
        Self {
            path: module_name,
            name: class_name,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}
impl std::fmt::Display for ClassPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.path.clone() + &self.name)
    }
}

#[derive(Debug)]
pub struct Static<T: Into<Value> + Debug + Clone>(T);
impl<T: Into<Value> + Debug + Clone> Static<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }
    pub fn value(&self) -> &T {
        &self.0
    }
    // pub fn to_value(&self)->Value{
    //     self.0.clone().into()
    // }
    pub fn to_variable(&self) -> Variable {
        Variable::new_unchecked(
            self.0.clone().into(),
            crate::runtime::RuntimeType {
                ty: crate::runtime::VariableType::Any,
                nullable: false,
            },
            VariableAttributes::attr_static(),
        )
    }
}

pub trait NativeClassInstance: Debug + Send + Sync {
    fn call_method(&mut self, name: &str, args: Vec<Value>) -> RuntimeReturn;
    fn get_field(&self, name: &str) -> Option<Variable>;
    fn class(&self) -> Arc<dyn NativeClass>;
    #[allow(clippy::type_complexity)]
    fn get_field_mut(
        &mut self,
        name: &str,
        f: Box<dyn FnOnce(&mut Variable) -> Result<(), RuntimeError>>,
    ) -> Result<(), RuntimeError>;
}
impl PartialEq for dyn NativeClassInstance {
    fn eq(&self, other: &Self) -> bool {
        //TODO make this check fields
        self.class() == other.class()
    }
}

pub trait NativeClass: Debug + Send + Sync {
    fn instantiate(
        &self,
        this: Arc<dyn NativeClass>,
        values: Vec<crate::ast::Node>,
        scope: Scope,
    ) -> Result<Arc<Mutex<dyn NativeClassInstance>>, RuntimeError>;
    fn name(&self) -> &str;
    fn get_static_field(&self, name: &str) -> Option<Variable>;
}
impl PartialEq for dyn NativeClass {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}
