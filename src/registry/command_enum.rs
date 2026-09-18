use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportedCommand {
    List,
    Find,
    Copy,
    Move,
    Mkdir,
    ChangeDirectory,
    Grep,
}

impl SupportedCommand {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::List => "list",
            Self::Find => "find",
            Self::Copy => "copy",
            Self::Move => "move",
            Self::Mkdir => "mkdir",
            Self::ChangeDirectory => "change_directory",
            Self::Grep => "grep",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "list" => Some(Self::List),
            "find" => Some(Self::Find),
            "copy" => Some(Self::Copy),
            "move" => Some(Self::Move),
            "mkdir" => Some(Self::Mkdir),
            "change_directory" => Some(Self::ChangeDirectory),
            "grep" => Some(Self::Grep),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn all() -> &'static [SupportedCommand] {
        &[
            Self::List,
            Self::Find,
            Self::Copy,
            Self::Move,
            Self::Mkdir,
            Self::ChangeDirectory,
            Self::Grep,
        ]
    }
}

impl fmt::Display for SupportedCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
