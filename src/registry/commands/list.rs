use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct ListSpec {
    parameters: Vec<ParameterSpec>,
}

impl ListSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::optional(
                    "path",
                    ParameterType::Path,
                    Some(SemanticValue::String(".".to_string())),
                    "Directory path to inspect. Defaults to '.' (current directory).",
                ),
                ParameterSpec::optional(
                    "all",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to include hidden files (files and directories starting with a dot '.'). Set all = true ONLY when the user mentions 'hidden', 'hidden files', 'dotfiles', or explicitly asks to include hidden files (e.g. 'list all files including hidden ones', 'show hidden'). Do NOT set all = true for general searches like 'find all python files'. Default: false.",
                ),
                ParameterSpec::optional(
                    "long",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(true)),
                    "Whether to show detailed attributes (permissions, owner, size, timestamps). Defaults to true for standard listings (ls -l or ls -la). Set long = false ONLY if the user explicitly requests a brief, simple, or name-only listing (e.g. 'simple list', 'just names'). Otherwise set long = true. Example: 'simple listing' -> long = false.",
                ),
                ParameterSpec::optional(
                    "sort_by_time",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to sort files by modification time (-t, newest first). Set sort_by_time = true if user mentions 'time', 'modified', 'recent', 'date', or 'newest'. Keep reverse = false (newest first) unless user explicitly asks for oldest first.",
                ),
                ParameterSpec::optional(
                    "sort_by_size",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to sort files by file size (-S, largest first). Set sort_by_size = true if user mentions 'size', 'largest', 'file size', or 'bytes'. Keep reverse = false (largest first) unless user explicitly asks for smallest first.",
                ),
                ParameterSpec::optional(
                    "reverse",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to reverse the sort order (-r). Set reverse = true ONLY if the user explicitly asks for 'reverse' or 'oldest first'. For all other requests, reverse MUST be false.",
                ),
            ],
        }
    }
}

pub struct ListBuilder;

impl CommandBuilder for ListBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let path = params
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or(".");

        let all = params
            .get("all")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let long = params
            .get("long")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let sort_by_time = params
            .get("sort_by_time")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let sort_by_size = params
            .get("sort_by_size")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let reverse = params
            .get("reverse")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut flags = String::new();
        if long {
            flags.push('l');
        }
        if all {
            flags.push('a');
        }
        if sort_by_time {
            flags.push('t');
        } else if sort_by_size {
            flags.push('S');
        }
        if reverse {
            flags.push('r');
        }

        let mut argv = Vec::new();
        if !flags.is_empty() {
            argv.push(format!("-{}", flags));
        }
        argv.push(path.to_string());

        Ok(ExecutionTarget::Process {
            executable: "ls".to_string(),
            argv,
        })
    }
}

impl CommandSpec for ListSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::List
    }

    fn description(&self) -> &'static str {
        "Lists and displays files and folders within a directory (using 'ls'), with options for hidden items (-a), detailed metadata (-l), and sorting by modification time (-t) or size (-S). Use 'list' for general directory listings and when sorting by time/size is requested. Do NOT use 'list' when searching for specific file extensions or patterns (e.g. 'python files', '*.rs'); use 'find' for pattern searches."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([Capability::FileSystemRead])
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(ListBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"list files in src\" -> path = \"src\", all = false, long = true, sort_by_time = false, sort_by_size = false, reverse = false",
            "\"show hidden files\" -> all = true",
            "\"list all files including hidden ones sorted by time\" -> path = \".\", all = true, long = true, sort_by_time = true, sort_by_size = false, reverse = false",
            "\"list files sorted by size from smallest to largest\" -> path = \".\", all = false, long = true, sort_by_time = false, sort_by_size = true, reverse = true",
            "\"show oldest files first\" -> sort_by_time = true, reverse = true",
            "\"simple list of files\" -> path = \".\", long = false",
        ]
    }
}
