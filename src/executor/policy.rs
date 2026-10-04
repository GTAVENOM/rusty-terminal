use crate::ir::value::SemanticValue;
use crate::registry::capability::{Capability, CapabilitySet};
use colored::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Classification of execution risk level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLevel {
    /// Safe operations (e.g. read-only local search or listing) run directly.
    Safe,
    /// Mutating operations on standard workspace paths require standard [y/N] confirmation.
    StandardMutation,
    /// Operations targeting root '/', sensitive system directories, or destructive actions
    /// require elevated passcode verification (like sudo).
    HighRisk,
}

/// Specific security policy justification for confirmation or elevated authorization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyReason {
    MutatingCapability(Capability),
    DestructiveCapability(Capability),
    RootDirectory {
        parameter: String,
        target_path: String,
    },
    SensitiveSystemPath {
        parameter: String,
        target_path: String,
        system_prefix: String,
    },
}

/// The result of security policy evaluation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyDecision {
    pub risk_level: RiskLevel,
    pub reasons: Vec<PolicyReason>,
}

impl PolicyDecision {
    /// Whether this policy decision requires any user confirmation or authorization.
    #[allow(dead_code)]
    pub fn requires_confirmation(&self, force_execute: bool) -> bool {
        match self.risk_level {
            RiskLevel::Safe => false,
            RiskLevel::StandardMutation => !force_execute,
            RiskLevel::HighRisk => true,
        }
    }

    /// Whether this policy decision requires sudo-style passcode verification.
    #[allow(dead_code)]
    pub fn requires_passcode(&self) -> bool {
        self.risk_level == RiskLevel::HighRisk
    }

    /// Formats a security banner highlighting the specific high-risk triggers.
    pub fn format_security_banner(&self) -> Option<String> {
        if self.risk_level != RiskLevel::HighRisk || self.reasons.is_empty() {
            return None;
        }

        let mut lines = Vec::new();
        lines.push(format!("{}", "⚠️  SAFETY POLICY ALERT (High-Risk Operation)".bold().red()));
        lines.push(format!("{}", "--------------------------------------------------------".dimmed()));

        for reason in &self.reasons {
            match reason {
                PolicyReason::RootDirectory { parameter, target_path } => {
                    lines.push(format!(
                        "  • Parameter '{}' targets the system root directory ('{}').",
                        parameter.cyan(),
                        target_path.yellow().bold()
                    ));
                    lines.push("    Traversing or altering root affects the entire operating system.".dimmed().to_string());
                }
                PolicyReason::SensitiveSystemPath { parameter, target_path, system_prefix } => {
                    lines.push(format!(
                        "  • Parameter '{}' targets protected system path ('{}' under '{}').",
                        parameter.cyan(),
                        target_path.yellow().bold(),
                        system_prefix.magenta().bold()
                    ));
                    lines.push("    Accessing core system files requires elevated authorization.".dimmed().to_string());
                }
                PolicyReason::DestructiveCapability(cap) => {
                    lines.push(format!(
                        "  • Operation requires destructive capability '{}'.",
                        cap.name().red().bold()
                    ));
                    lines.push("    Permanent file deletion or privileged commands require passcode confirmation.".dimmed().to_string());
                }
                PolicyReason::MutatingCapability(cap) => {
                    lines.push(format!(
                        "  • Operation modifies system state ({}) in combination with sensitive targets.",
                        cap.name().yellow()
                    ));
                }
            }
        }
        lines.push(format!("{}", "--------------------------------------------------------".dimmed()));

        Some(lines.join("\n"))
    }
}

pub struct PolicyEngine;

impl PolicyEngine {
    /// Comprehensive security policy evaluation.
    ///
    /// Evaluates action capabilities and parameter values to categorize the risk level:
    /// - Tier 0 (Safe): Read-only commands on non-sensitive paths.
    /// - Tier 1 (Standard Mutation): Normal workspace writes requiring standard [y/N] confirmation.
    /// - Tier 2 (High Risk): Targeting root '/', sensitive system directories, or destructive commands,
    ///   requiring passcode verification (like sudo).
    pub fn evaluate(
        capabilities: &CapabilitySet,
        parameters: &HashMap<String, SemanticValue>,
        force_execute: bool,
    ) -> PolicyDecision {
        let mut reasons = Vec::new();
        let mut is_high_risk = false;
        let mut is_mutating = false;

        // 1. Inspect capability risks
        for cap in capabilities.iter() {
            if cap.is_destructive() {
                reasons.push(PolicyReason::DestructiveCapability(*cap));
                is_high_risk = true;
            } else if cap.is_mutating() {
                reasons.push(PolicyReason::MutatingCapability(*cap));
                is_mutating = true;
            }
        }

        // 2. Inspect target paths for root or protected system directory references
        for (param_name, value) in parameters {
            if let Some(path_str) = value.as_str() {
                if is_path_parameter(param_name, path_str) {
                    if let Some(sensitivity) = check_path_sensitivity(path_str) {
                        match sensitivity {
                            SensitivityKind::Root => {
                                reasons.push(PolicyReason::RootDirectory {
                                    parameter: param_name.clone(),
                                    target_path: path_str.to_string(),
                                });
                                is_high_risk = true;
                            }
                            SensitivityKind::SystemPath { prefix } => {
                                reasons.push(PolicyReason::SensitiveSystemPath {
                                    parameter: param_name.clone(),
                                    target_path: path_str.to_string(),
                                    system_prefix: prefix,
                                });
                                is_high_risk = true;
                            }
                        }
                    }
                }
            }
        }

        let risk_level = if is_high_risk {
            RiskLevel::HighRisk
        } else if is_mutating {
            RiskLevel::StandardMutation
        } else {
            RiskLevel::Safe
        };

        let _ = force_execute; // Handled by callers via decision.requires_confirmation(force_execute)

        PolicyDecision {
            risk_level,
            reasons,
        }
    }

    /// Backwards compatibility helper for existing capability checks.
    #[allow(dead_code)]
    pub fn requires_confirmation(capabilities: &CapabilitySet, force_execute: bool) -> bool {
        if force_execute {
            return false;
        }
        capabilities.requires_confirmation()
    }
}

/// Identifies whether a parameter represents a filesystem target path.
fn is_path_parameter(param_name: &str, value_str: &str) -> bool {
    matches!(
        param_name,
        "path" | "source" | "destination" | "target" | "file" | "dir" | "directory"
    ) || value_str.starts_with('/')
        || value_str == "/"
}

#[derive(Debug, PartialEq, Eq)]
enum SensitivityKind {
    Root,
    SystemPath { prefix: String },
}

/// Protected system directory prefixes across Unix/macOS/Linux.
const SENSITIVE_SYSTEM_PREFIXES: &[&str] = &[
    "/System",
    "/Library",
    "/usr",
    "/etc",
    "/bin",
    "/sbin",
    "/var",
    "/dev",
    "/boot",
    "/proc",
    "/sys",
    "/opt",
    "/root",
    "/private/etc",
    "/private/var",
];

/// Checks if a path string targets the root directory or a sensitive system directory.
fn check_path_sensitivity(path_str: &str) -> Option<SensitivityKind> {
    let trimmed = path_str.trim().trim_matches(|c: char| c == '\'' || c == '"');
    if trimmed.is_empty() {
        return None;
    }

    let path = Path::new(trimmed);

    // 1. Resolve relative paths against current working directory to catch traversal to root (e.g. "../../../")
    let resolved = if path.is_relative() {
        if let Ok(cwd) = std::env::current_dir() {
            cwd.join(path)
        } else {
            path.to_path_buf()
        }
    } else {
        path.to_path_buf()
    };

    // 2. Check canonicalized path if the path exists on disk
    if let Ok(canonical) = resolved.canonicalize() {
        if is_root_path(&canonical) {
            return Some(SensitivityKind::Root);
        }
        for &prefix in SENSITIVE_SYSTEM_PREFIXES {
            let prefix_path = Path::new(prefix);
            if canonical == prefix_path || canonical.starts_with(prefix_path) {
                return Some(SensitivityKind::SystemPath {
                    prefix: prefix.to_string(),
                });
            }
        }
        if canonical == Path::new("/private") {
            return Some(SensitivityKind::SystemPath {
                prefix: "/private".to_string(),
            });
        }
    }

    // 3. Fallback / lexical normalization (handles paths that don't exist yet on disk)
    let normalized = normalize_lexical_path(&resolved);

    if is_root_path(&normalized) {
        return Some(SensitivityKind::Root);
    }

    for &prefix in SENSITIVE_SYSTEM_PREFIXES {
        let prefix_path = Path::new(prefix);
        if normalized == prefix_path || normalized.starts_with(prefix_path) {
            return Some(SensitivityKind::SystemPath {
                prefix: prefix.to_string(),
            });
        }
    }

    if normalized == Path::new("/private") {
        return Some(SensitivityKind::SystemPath {
            prefix: "/private".to_string(),
        });
    }

    None
}

/// Checks if a path represents the system root (e.g. "/" or "C:\").
fn is_root_path(path: &Path) -> bool {
    let components: Vec<_> = path.components().collect();
    if components.is_empty() {
        return false;
    }

    let has_root = components
        .iter()
        .any(|c| matches!(c, std::path::Component::RootDir));
    let has_non_root = components.iter().any(|c| {
        matches!(
            c,
            std::path::Component::Normal(_) | std::path::Component::ParentDir
        )
    });

    has_root && !has_non_root
}

/// Lexically normalizes path components without touching the filesystem.
fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut components = Vec::new();
    let mut is_absolute = false;

    for comp in path.components() {
        match comp {
            std::path::Component::RootDir => {
                is_absolute = true;
                components.clear();
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !components.is_empty() {
                    components.pop();
                }
            }
            std::path::Component::Normal(c) => {
                components.push(c);
            }
            std::path::Component::Prefix(_) => {
                is_absolute = true;
            }
        }
    }

    if is_absolute {
        let mut result = PathBuf::from("/");
        for c in components {
            result.push(c);
        }
        result
    } else {
        let mut result = PathBuf::new();
        for c in components {
            result.push(c);
        }
        if result.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_local_dir_is_safe() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String(".".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::Safe);
        assert!(!decision.requires_confirmation(false));
        assert!(!decision.requires_passcode());
        assert!(decision.reasons.is_empty());
    }

    #[test]
    fn test_read_root_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_confirmation(false));
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::RootDirectory { .. })));

        let banner = decision.format_security_banner();
        assert!(banner.is_some());
        assert!(banner.unwrap().contains("targets the system root directory"));
    }

    #[test]
    fn test_read_multislash_root_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("///".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::RootDirectory { .. })));
    }

    #[test]
    fn test_read_dot_slash_root_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/.".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::RootDirectory { .. })));
    }

    #[test]
    fn test_read_system_dir_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/System".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::SensitiveSystemPath { system_prefix, .. } if system_prefix == "/System")));
    }

    #[test]
    fn test_read_etc_hosts_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/etc/hosts".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::SensitiveSystemPath { .. })));
    }

    #[test]
    fn test_read_root_user_dir_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/root".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::SensitiveSystemPath { system_prefix, .. } if system_prefix == "/root")));
    }

    #[test]
    fn test_relative_traversal_to_root_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemRead]);
        let mut params = HashMap::new();
        // Traverse all the way up from any current directory
        params.insert("path".to_string(), SemanticValue::String("../../../../../../../../../..".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::RootDirectory { .. })));
    }

    #[test]
    fn test_mkdir_local_is_standard_mutation() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemWrite]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("./new_dir".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::StandardMutation);
        assert!(decision.requires_confirmation(false));
        assert!(!decision.requires_passcode());
        // With force_execute:
        assert!(!decision.requires_confirmation(true));
    }

    #[test]
    fn test_mkdir_in_system_dir_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemWrite]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("/etc/new_config".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::MutatingCapability(_))));
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::SensitiveSystemPath { .. })));
    }

    #[test]
    fn test_destructive_capability_is_high_risk() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemDelete]);
        let mut params = HashMap::new();
        params.insert("path".to_string(), SemanticValue::String("./temp_file".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.requires_passcode());
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::DestructiveCapability(_))));
    }

    #[test]
    fn test_copy_from_source_to_root_destination() {
        let caps = CapabilitySet::from_iter([Capability::FileSystemWrite]);
        let mut params = HashMap::new();
        params.insert("source".to_string(), SemanticValue::String("file.txt".to_string()));
        params.insert("destination".to_string(), SemanticValue::String("/".to_string()));

        let decision = PolicyEngine::evaluate(&caps, &params, false);
        assert_eq!(decision.risk_level, RiskLevel::HighRisk);
        assert!(decision.reasons.iter().any(|r| matches!(r, PolicyReason::RootDirectory { parameter, .. } if parameter == "destination")));
    }
}
