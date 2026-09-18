use crate::registry::capability::CapabilitySet;

pub struct PolicyEngine;

impl PolicyEngine {
    /// Determines whether the given capability set requires explicit user confirmation.
    pub fn requires_confirmation(capabilities: &CapabilitySet, force_execute: bool) -> bool {
        if force_execute {
            return false;
        }
        capabilities.requires_confirmation()
    }
}
