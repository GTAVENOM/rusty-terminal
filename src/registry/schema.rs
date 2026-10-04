use super::parameter::ParameterType;
use super::spec::CommandSpec;
use serde_json::{json, Map, Value};

/// Generates a strict action-discriminated JSON Schema (using oneOf) derived
/// directly from the registered CommandSpecs and special outcomes (unsupported, clarify).
pub fn generate_command_json_schema(specs: &[&dyn CommandSpec]) -> Value {
    let mut variants = Vec::new();

    for spec in specs {
        let cmd_name = spec.command().as_str();

        let mut param_properties = Map::new();
        let mut required_params = Vec::new();

        for param in spec.parameters() {
            let mut prop = Map::new();

            match &param.param_type {
                ParameterType::String | ParameterType::Path => {
                    prop.insert("type".to_string(), Value::String("string".to_string()));
                }
                ParameterType::Boolean => {
                    prop.insert("type".to_string(), Value::String("boolean".to_string()));
                }
                ParameterType::Integer => {
                    prop.insert("type".to_string(), Value::String("integer".to_string()));
                }
                ParameterType::Enum(values) => {
                    prop.insert("type".to_string(), Value::String("string".to_string()));
                    let enum_vals: Vec<Value> = values.iter().map(|v| Value::String(v.clone())).collect();
                    prop.insert("enum".to_string(), Value::Array(enum_vals));
                }
            }

            prop.insert(
                "description".to_string(),
                Value::String(param.description.to_string()),
            );

            param_properties.insert(param.name.to_string(), Value::Object(prop));

            if param.required || param.param_type == ParameterType::Boolean {
                required_params.push(Value::String(param.name.to_string()));
            }
        }

        let variant = json!({
            "type": "object",
            "properties": {
                "action": {
                    "type": "string",
                    "enum": [cmd_name]
                },
                "parameters": {
                    "type": "object",
                    "properties": Value::Object(param_properties),
                    "required": required_params,
                    "additionalProperties": false
                }
            },
            "required": ["action", "parameters"],
            "additionalProperties": false
        });

        variants.push(variant);
    }

    // First-class outcome: unsupported
    variants.push(json!({
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "enum": ["unsupported"]
            },
            "reason": {
                "type": "string",
                "description": "Explanation of why the user's request is not supported. Use this whenever the operation cannot be represented by registered capabilities (e.g. software installation, web browsing, network downloading, system reboot, playing media). Never approximate unsupported actions with other commands."
            }
        },
        "required": ["action", "reason"],
        "additionalProperties": false
    }));

    // First-class outcome: clarify
    variants.push(json!({
        "type": "object",
        "properties": {
            "action": {
                "type": "string",
                "enum": ["clarify"]
            },
            "question": {
                "type": "string",
                "description": "A clarifying question to ask the user when critical parameters or intent are missing/ambiguous and cannot be defaulted (e.g. 'copy this somewhere safe', 'move it there'). Do NOT use clarify if obvious defaults apply."
            }
        },
        "required": ["action", "question"],
        "additionalProperties": false
    }));

    json!({
        "anyOf": variants
    })
}
