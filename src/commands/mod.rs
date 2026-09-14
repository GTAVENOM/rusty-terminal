pub mod validator;

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GenericCommand {
    // Read / Inspection commands
    Ls,
    Find,
    Cat,
    Grep,
    Head,
    Tail,
    Wc,
    Pwd,
    Which,
    Echo,

    // Write / Mutation commands
    Mkdir,
    Touch,
    Cp,
    Mv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandType {
    Read,
    Write,
}

impl GenericCommand {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ls => "ls",
            Self::Find => "find",
            Self::Cat => "cat",
            Self::Grep => "grep",
            Self::Head => "head",
            Self::Tail => "tail",
            Self::Wc => "wc",
            Self::Pwd => "pwd",
            Self::Which => "which",
            Self::Echo => "echo",
            Self::Mkdir => "mkdir",
            Self::Touch => "touch",
            Self::Cp => "cp",
            Self::Mv => "mv",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "ls" => Some(Self::Ls),
            "find" => Some(Self::Find),
            "cat" => Some(Self::Cat),
            "grep" => Some(Self::Grep),
            "head" => Some(Self::Head),
            "tail" => Some(Self::Tail),
            "wc" => Some(Self::Wc),
            "pwd" => Some(Self::Pwd),
            "which" => Some(Self::Which),
            "echo" => Some(Self::Echo),
            "mkdir" => Some(Self::Mkdir),
            "touch" => Some(Self::Touch),
            "cp" => Some(Self::Cp),
            "mv" => Some(Self::Mv),
            _ => None,
        }
    }

    pub fn command_type(&self) -> CommandType {
        match self {
            Self::Ls
            | Self::Find
            | Self::Cat
            | Self::Grep
            | Self::Head
            | Self::Tail
            | Self::Wc
            | Self::Pwd
            | Self::Which
            | Self::Echo => CommandType::Read,

            Self::Mkdir | Self::Touch | Self::Cp | Self::Mv => CommandType::Write,
        }
    }

    pub fn all_names() -> Vec<&'static str> {
        vec![
            "ls", "find", "cat", "grep", "head", "tail", "wc", "pwd", "which", "echo",
            "mkdir", "touch", "cp", "mv",
        ]
    }
}

impl fmt::Display for GenericCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
