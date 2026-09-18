use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum ValidationError {
    UnknownAction(String),
    UnknownParameter {
        command: String,
        parameter: String,
    },
    MissingRequiredParameter {
        command: String,
        parameter: String,
    },
    InvalidType {
        parameter: String,
        expected: String,
        found: String,
    },
    InvalidEnumValue {
        parameter: String,
        allowed: Vec<String>,
        found: String,
    },
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAction(act) => write!(f, "Action '{}' is not registered in the system", act),
            Self::UnknownParameter { command, parameter } => write!(
                f,
                "Command '{}' received unknown parameter '{}' (additional properties are not permitted)",
                command, parameter
            ),
            Self::MissingRequiredParameter { command, parameter } => write!(
                f,
                "Command '{}' requires parameter '{}', but none was provided",
                command, parameter
            ),
            Self::InvalidType { parameter, expected, found } => write!(
                f,
                "Parameter '{}' expected type {}, but found {}",
                parameter, expected, found
            ),
            Self::InvalidEnumValue { parameter, allowed, found } => write!(
                f,
                "Parameter '{}' has invalid value '{}'. Allowed values: {}",
                parameter,
                found,
                allowed.join(", ")
            ),
        }
    }
}

impl std::error::Error for ValidationError {}
