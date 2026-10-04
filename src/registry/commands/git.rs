use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use crate::registry::command_enum::SupportedCommand;
use crate::registry::parameter::{ParameterSpec, ParameterType};
use crate::registry::spec::{BuildError, CommandBuilder, CommandSpec, ExecutionTarget};
use std::collections::HashMap;

pub struct GitSpec {
    parameters: Vec<ParameterSpec>,
}

impl GitSpec {
    pub fn new() -> Self {
        Self {
            parameters: vec![
                ParameterSpec::required(
                    "subcommand",
                    ParameterType::Enum(vec![
                        "status".to_string(),
                        "diff".to_string(),
                        "log".to_string(),
                        "branch".to_string(),
                        "add".to_string(),
                        "commit".to_string(),
                        "checkout".to_string(),
                        "switch".to_string(),
                        "pull".to_string(),
                        "push".to_string(),
                    ]),
                    "Git subcommand to execute: 'status', 'diff', 'log', 'branch', 'add', 'commit', 'checkout', 'switch', 'pull', or 'push'.",
                ),
                ParameterSpec::optional(
                    "target",
                    ParameterType::String,
                    None,
                    "Target argument for the git subcommand: commit message for 'commit', file/folder path for 'add' or 'diff', branch name for 'checkout' or 'switch'.",
                ),
                ParameterSpec::optional(
                    "all",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to operate on all items (e.g. 'git add -A', 'git branch -a'). Set all = true when user mentions all changes or all branches. Otherwise set all = false.",
                ),
                ParameterSpec::optional(
                    "staged",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to inspect staged changes (git diff --staged). Set staged = true when user mentions staged changes or cached diff. Otherwise set staged = false.",
                ),
                ParameterSpec::optional(
                    "limit",
                    ParameterType::Integer,
                    None,
                    "Number of commits to display (git log -n N). Example: 'show last 5 commits' -> limit = 5.",
                ),
                ParameterSpec::optional(
                    "oneline",
                    ParameterType::Boolean,
                    Some(SemanticValue::Boolean(false)),
                    "Whether to display compact one-line log entries (git log --oneline). Set oneline = true if user mentions 'oneline', 'compact', or 'brief log'. Otherwise set oneline = false.",
                ),
            ],
        }
    }
}

pub struct GitBuilder;

impl CommandBuilder for GitBuilder {
    fn build_execution_target(
        &self,
        params: &HashMap<String, SemanticValue>,
    ) -> Result<ExecutionTarget, BuildError> {
        let subcommand = params
            .get("subcommand")
            .and_then(|v| v.as_str())
            .ok_or_else(|| BuildError::MissingParameter("subcommand".to_string()))?;

        let target = params.get("target").and_then(|v| v.as_str());
        let all = params.get("all").and_then(|v| v.as_bool()).unwrap_or(false);
        let staged = params.get("staged").and_then(|v| v.as_bool()).unwrap_or(false);
        let limit = params.get("limit").and_then(|v| v.as_i64());
        let oneline = params.get("oneline").and_then(|v| v.as_bool()).unwrap_or(false);

        let mut argv = Vec::new();
        argv.push(subcommand.to_string());

        match subcommand {
            "status" => {
                if all {
                    argv.push("-s".to_string());
                }
            }
            "diff" => {
                if staged {
                    argv.push("--staged".to_string());
                }
                if let Some(t) = target {
                    argv.push(t.to_string());
                }
            }
            "log" => {
                if oneline {
                    argv.push("--oneline".to_string());
                }
                if let Some(n) = limit {
                    argv.push("-n".to_string());
                    argv.push(n.to_string());
                }
            }
            "branch" => {
                if all {
                    argv.push("-a".to_string());
                }
            }
            "add" => {
                if all {
                    argv.push("-A".to_string());
                } else if let Some(t) = target {
                    argv.push(t.to_string());
                } else {
                    argv.push(".".to_string());
                }
            }
            "commit" => {
                argv.push("-m".to_string());
                if let Some(msg) = target {
                    argv.push(msg.to_string());
                } else {
                    argv.push("Update".to_string());
                }
            }
            "checkout" | "switch" => {
                if let Some(branch) = target {
                    argv.push(branch.to_string());
                }
            }
            "pull" | "push" => {
                if let Some(remote_or_branch) = target {
                    argv.push(remote_or_branch.to_string());
                }
            }
            _ => {
                if let Some(t) = target {
                    argv.push(t.to_string());
                }
            }
        }

        Ok(ExecutionTarget::Process {
            executable: "git".to_string(),
            argv,
        })
    }
}

impl CommandSpec for GitSpec {
    fn command(&self) -> SupportedCommand {
        SupportedCommand::Git
    }

    fn description(&self) -> &'static str {
        "Manages Git version control operations: status, diff, log, branch, add, commit, checkout/switch, pull, and push."
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::from_iter([
            Capability::ProcessExecution,
            Capability::FileSystemRead,
        ])
    }

    fn dynamic_capabilities(&self, params: &HashMap<String, SemanticValue>) -> CapabilitySet {
        let subcmd = params.get("subcommand").and_then(|v| v.as_str()).unwrap_or("status");
        match subcmd {
            "status" | "diff" | "log" | "branch" => {
                CapabilitySet::from_iter([Capability::ProcessExecution, Capability::FileSystemRead])
            }
            _ => {
                CapabilitySet::from_iter([
                    Capability::ProcessExecution,
                    Capability::FileSystemRead,
                    Capability::FileSystemWrite,
                ])
            }
        }
    }

    fn parameters(&self) -> &[ParameterSpec] {
        &self.parameters
    }

    fn builder(&self) -> Box<dyn CommandBuilder> {
        Box::new(GitBuilder)
    }

    fn examples(&self) -> &'static [&'static str] {
        &[
            "\"check git status\" -> subcommand = \"status\"",
            "\"show git diff\" -> subcommand = \"diff\"",
            "\"show staged changes\" -> subcommand = \"diff\", staged = true",
            "\"show last 5 git commits\" -> subcommand = \"log\", limit = 5",
            "\"stage all changes\" -> subcommand = \"add\", all = true",
            "\"commit changes with message 'fix bug'\" -> subcommand = \"commit\", target = \"fix bug\"",
            "\"switch to branch main\" -> subcommand = \"switch\", target = \"main\"",
            "\"pull latest changes from git\" -> subcommand = \"pull\"",
            "\"push git commits\" -> subcommand = \"push\"",
        ]
    }
}
