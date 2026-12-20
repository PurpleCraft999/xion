use std::{collections::HashMap, ops::Deref, rc::Rc};

use crate::{
    class::RuntimeClass,
    functions::{Function, FunctionReturn, NativeFunction, NonNativeFunction},
    group::{Group, GroupId},
    runtime::RuntimeError,
    variable::Variable,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    Global,
    Block,
    Function,
    ClassBody,
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub(crate) return_value: Option<FunctionReturn>,
    kind: ScopeKind,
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
    pub fn kind(&self) -> &ScopeKind {
        &self.kind
    }
    // pub fn child(&self) -> Self {
    //     Self::with_parent(self.clone())
    // }
    pub fn is_global_name(&self, name: &str) -> bool {
        self.classes.contains_key(name)
            || self.functions.contains_key(name)
            || self.groups.contains_key(&GroupId::new(name))
    }
    //this is kept temperarly
    pub fn add_native_function(
        &mut self,
        name: &str,
        func: Rc<dyn NativeFunction>,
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

#[derive(Debug, Default)]
pub struct ScopeManager {
    scopes: Vec<Scope>,
}
impl<'scope> ScopeManager {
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
    pub fn get_global_scope_mut(&mut self) -> &mut Scope {
        &mut self.scopes[0]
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
        let mut value = None;
        let mut end = false;
        for scope in scope_iter.rev() {
            // let can_access_variables = scope.kind != ScopeKind::Function;

            if end && scope.kind() != &ScopeKind::Global {
                continue;
            }
            end = ScopeKind::Function == *scope.kind();
            match scope.kind {
                ScopeKind::Block | ScopeKind::Function | ScopeKind::ClassBody => {
                    if let Some(x) = f(scope) {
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

    fn traverse_scopes_mut<T, F: FnMut(&'scope mut Scope) -> Option<T>>(
        &'scope mut self,
        f: F,
        does_not_exist_msg: String,
    ) -> Result<T, RuntimeError> {
        Self::traverse_scope_inner(self.scopes.iter_mut(), f, does_not_exist_msg)
    }
    fn traverse_scopes<T, F: Fn(&'scope Scope) -> Option<T>>(
        &'scope self,
        f: F,
        does_not_exist_msg: String,
    ) -> Result<T, RuntimeError> {
        // Self::traverse_scope_inner(self.scopes.iter(), f, does_not_exist_msg)
        Self::traverse_scope_inner(self.scopes.iter(), f, does_not_exist_msg)
    }
    fn traverse_scopes_check<F: Fn(&'scope Scope) -> bool>(&'scope self, f: F) -> bool {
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

        if var.attributes().is_static() {
            self.get_current_scope_mut()
                .static_variables
                .insert(name, var);
        } else {
            self.get_current_scope_mut().variables.insert(name, var);
        }
        Ok(())
    }

    pub fn get_var(&'scope self, var_name: &str) -> Result<&'scope Variable, RuntimeError> {
        // warn!("getting var {var_name}");
        let s = self.traverse_scopes(
            |s| {
                s.variables
                    .get(var_name)
                    .or(s.static_variables.get(var_name))
            },
            format!("variable {var_name}"),
        );
        // warn!("var {var_name} is {s:?}");
        s
    }
    pub fn take_var(&mut self, var_name: &str) -> Result<Variable, RuntimeError> {
        self.traverse_scopes_mut(
            |s| {
                s.variables
                    .remove(var_name)
                    .or(s.static_variables.remove(var_name))
            },
            format!("cannot remove variable {var_name}"),
        )
    }
    pub fn get_group(&'scope self, id: &GroupId) -> Result<&'scope Group, RuntimeError> {
        self.traverse_scopes(|scope| scope.groups.get(id), format!("group id {id:?}"))
    }
    pub fn get_group_mut(
        &'scope mut self,
        id: &GroupId,
    ) -> Result<&'scope mut Group, RuntimeError> {
        self.traverse_scopes_mut(|scope| scope.groups.get_mut(id), format!("group id {id:?}"))
    }
    pub fn has_group(&self, id: &GroupId) -> bool {
        self.get_group(id).is_ok()
    }
    pub fn get_var_mut(
        &'scope mut self,
        var_name: &str,
    ) -> Result<&'scope mut Variable, RuntimeError> {
        self.traverse_scopes_mut(
            |s| s.variables.get_mut(var_name),
            format!("non-static variable {var_name}"),
        )
    }
    pub fn get_function(&'scope self, func_name: &str) -> Result<&'scope Function, RuntimeError> {
        self.traverse_scopes(
            |scope| scope.functions.get(func_name),
            format!("function {func_name}"),
        )
    }
    pub fn get_class_with_name<S: AsRef<str>>(
        &'scope self,
        class_name: S,
    ) -> Result<&'scope RuntimeClass, RuntimeError> {
        let class_name = class_name.as_ref();
        self.traverse_scopes(
            |scope| scope.classes.get(class_name),
            format!("class {class_name}"),
        )
    }
    pub fn add_group(&mut self, group: Group) -> Result<(), RuntimeError> {
        if self.has_identifier(group.name()) {
            return Err(RuntimeError::AlreadyExists(format!(
                "cannot add group name taken \"{}\"",
                group.name()
            )));
        }
        self.get_current_scope_mut()
            .groups
            .insert(GroupId::new(group.name()), group);
        Ok(())
    }
    pub fn add_func(&mut self, func: NonNativeFunction) -> Result<(), RuntimeError> {
        if self.has_identifier(func.name()) {
            return Err(RuntimeError::AlreadyExists(format!(
                "funtion {}",
                func.name()
            )));
        }

        self.get_current_scope_mut()
            .functions
            .insert(func.name().to_owned(), Function::NonNative(Rc::new(func)));
        Ok(())
    }
    pub fn add_library(&mut self, name: &str) -> Result<(), RuntimeError> {
        if crate::xion_std::is_std_lib(name) {
            return self.add_std_lib(name);
        }

        Ok(())
    }
    fn add_std_lib(&mut self, name: &str) -> Result<(), RuntimeError> {
        crate::xion_std::add_std_lib(self, name)
    }
}
