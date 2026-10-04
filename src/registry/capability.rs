use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub enum Capability {
    FileSystemRead,
    FileSystemWrite,
    FileSystemDelete,
    EnvironmentStateChange,
    ProcessExecution,
    NetworkAccess,
    PrivilegedExecution,
}

impl Capability {
    pub fn name(&self) -> &'static str {
        match self {
            Self::FileSystemRead => "file_system_read",
            Self::FileSystemWrite => "file_system_write",
            Self::FileSystemDelete => "file_system_delete",
            Self::EnvironmentStateChange => "environment_state_change",
            Self::ProcessExecution => "process_execution",
            Self::NetworkAccess => "network_access",
            Self::PrivilegedExecution => "privileged_execution",
        }
    }

    /// Whether this capability is destructive (e.g. file deletion or privileged commands).
    pub fn is_destructive(&self) -> bool {
        matches!(self, Self::FileSystemDelete | Self::PrivilegedExecution)
    }

    /// Whether this capability changes external or environment state by default.
    pub fn is_mutating(&self) -> bool {
        matches!(
            self,
            Self::FileSystemWrite
                | Self::FileSystemDelete
                | Self::EnvironmentStateChange
                | Self::PrivilegedExecution
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CapabilitySet {
    capabilities: HashSet<Capability>,
}

impl CapabilitySet {
    pub fn new() -> Self {
        Self {
            capabilities: HashSet::new(),
        }
    }

    pub fn from_iter<I: IntoIterator<Item = Capability>>(iter: I) -> Self {
        let mut set = Self::new();
        for cap in iter {
            set.insert(cap);
        }
        set
    }

    pub fn insert(&mut self, cap: Capability) {
        self.capabilities.insert(cap);
    }

    #[allow(dead_code)]
    pub fn contains(&self, cap: Capability) -> bool {
        self.capabilities.contains(&cap)
    }

    pub fn requires_confirmation(&self) -> bool {
        self.capabilities.iter().any(|c| c.is_mutating())
    }

    pub fn iter(&self) -> impl Iterator<Item = &Capability> {
        self.capabilities.iter()
    }
}
