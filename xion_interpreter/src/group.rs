use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::{functions::FunctionHeader, variable::VariableType};

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    name: String,
    pub(crate) functions: HashMap<String, FunctionHeader>,
    pub(crate) types: GroupTypeHolder,
}
impl Group {
    pub fn new(
        types: HashMap<String, VariableType>,
        functions: HashMap<String, FunctionHeader>,
        name: String,
    ) -> Self {
        Self {
            functions,
            types: GroupTypeHolder::new(types, &GroupId::new(&name)),
            name,
        }
    }
    pub fn id(&self) -> GroupId {
        GroupId::new(&self.name)
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn add_type(&self, name: String, ty: VariableType) {
        self.types.types.borrow_mut().insert(name, ty);
    }
}
#[derive(Debug, PartialEq, Clone)]
pub struct GroupTypeHolder {
    id: GroupId,
    types: Rc<RefCell<HashMap<String, VariableType>>>,
}
impl GroupTypeHolder {
    pub fn new(types: HashMap<String, VariableType>, id: &GroupId) -> Self {
        Self {
            types: Rc::new(RefCell::new(types)),
            id: id.clone(),
        }
    }
    pub fn id(&self) -> &GroupId {
        &self.id
    }
}
// impl Hash for GroupTypeHolder {
//     fn hash<H: Hasher>(&self, state: &mut H) {
//         self.id.hash(state);
//     }
// }

impl GroupTypeHolder {
    pub fn has_type(&self, ty: &str) -> bool {
        self.types.borrow().contains_key(ty)
    }
}
///a cheap clonable type to identify a group
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GroupId(Rc<str>);
impl GroupId {
    pub fn new(id: &str) -> Self {
        Self(id.into())
    }
    // pub fn id(&self) -> &str {
    //     &self.0
    // }
}
impl std::fmt::Display for GroupId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
