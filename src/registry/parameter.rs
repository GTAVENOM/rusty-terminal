use crate::ir::value::SemanticValue;

#[derive(Debug, Clone, PartialEq)]
pub enum ParameterType {
    String,
    Path,
    Boolean,
    Integer,
    Enum(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSpec {
    pub name: &'static str,
    pub param_type: ParameterType,
    pub required: bool,
    pub default_value: Option<SemanticValue>,
    pub description: &'static str,
}

impl ParameterSpec {
    pub fn new(
        name: &'static str,
        param_type: ParameterType,
        required: bool,
        default_value: Option<SemanticValue>,
        description: &'static str,
    ) -> Self {
        Self {
            name,
            param_type,
            required,
            default_value,
            description,
        }
    }

    pub fn required(name: &'static str, param_type: ParameterType, description: &'static str) -> Self {
        Self::new(name, param_type, true, None, description)
    }

    pub fn optional(
        name: &'static str,
        param_type: ParameterType,
        default: Option<SemanticValue>,
        description: &'static str,
    ) -> Self {
        Self::new(name, param_type, false, default, description)
    }
}
